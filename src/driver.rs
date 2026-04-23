use super::{ErrorType, Read, Write, bisync};

use crate::error::Error;
use crate::protocol::{AckFrame, PresenceDataFrame, cmd, frame};
use crate::types::{BaudRate, ConfigParams, PresenceData, TargetState};
use core::marker::PhantomData;
use zerocopy::FromBytes;
use zerocopy::byteorder::little_endian::U16 as LeU16;

/// Internal buffer size for the driver.
/// Sufficient for the largest possible command/ACK frames.
const BUF_SIZE: usize = 128;

/// Marker type for the sensor in normal mode.
#[derive(Debug)]
pub struct NormalMode;

/// Marker type for the sensor in configuration mode.
#[derive(Debug)]
pub struct ConfigMode;

/// LD2411S driver for UART communication.
///
/// Generic over the UART peripheral and the current state. Supports both blocking and async I/O
/// depending on the module context (determined by the `bisync` crate).
///
/// # Default UART settings
/// - Baud rate: **256000**
/// - Data bits: 8
/// - Parity: None
/// - Stop bits: 1
#[derive(Debug)]
#[bisync]
pub struct Ld2411s<UART, State = NormalMode> {
    uart: UART,
    buf: [u8; BUF_SIZE],
    _state: PhantomData<State>,
}

#[bisync]
impl<UART> Ld2411s<UART, NormalMode> {
    /// Create a new LD2411S driver.
    ///
    /// The UART should already be configured to 256000 baud, 8N1.
    pub fn new(uart: UART) -> Self {
        Self {
            uart,
            buf: [0u8; BUF_SIZE],
            _state: PhantomData,
        }
    }
}

#[bisync]
impl<UART, State> Ld2411s<UART, State> {
    /// Release the underlying UART peripheral.
    pub fn free(self) -> UART {
        self.uart
    }
}

#[bisync]
impl<UART> Ld2411s<UART, NormalMode>
where
    UART: Read + Write + ErrorType,
{
    /// Read the next data report from the sensor's continuous stream.
    ///
    /// Blocks (or awaits) until a complete 7-byte report frame
    /// (`AA AA TT DD DD 55 55`) is received and parsed.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] on UART read failure,
    /// [`Error::InvalidFrame`] if the frame header/footer is malformed,
    /// or [`Error::InvalidPresence`] if the state byte is unrecognized.
    pub async fn read_presence_data(&mut self) -> Result<PresenceData, Error<UART::Error>> {
        // Sync to header: AA AA
        let mut header_bytes = 0;
        while header_bytes < 2 {
            self.uart
                .read_exact(&mut self.buf[0..1])
                .await
                .map_err(|e| match e {
                    embedded_io::ReadExactError::UnexpectedEof => Error::InvalidFrame,
                    embedded_io::ReadExactError::Other(e) => Error::Read(e),
                })?;
            if self.buf[0] == frame::REPORT_HEADER[0] {
                header_bytes += 1;
            } else {
                header_bytes = 0;
            }
        }

        // We have the header. Now read the remaining 5 bytes.
        self.uart
            .read_exact(&mut self.buf[2..frame::REPORT_LEN])
            .await
            .map_err(|e| match e {
                embedded_io::ReadExactError::UnexpectedEof => Error::InvalidFrame,
                embedded_io::ReadExactError::Other(e) => Error::Read(e),
            })?;

        let frame = PresenceDataFrame::ref_from_bytes(&self.buf[0..frame::REPORT_LEN])
            .map_err(|_| Error::InvalidPresence)?;

        // Validate footer
        if frame.footer != frame::REPORT_FOOTER {
            return Err(Error::InvalidFrame);
        }

        let state = TargetState::from_u8(frame.state).ok_or(Error::InvalidPresence)?;
        let distance_cm = frame.distance_cm.get();

        Ok(PresenceData { state, distance_cm })
    }

    /// Enter configuration mode.
    ///
    /// This consumes the driver in `NormalMode` and returns it in `ConfigMode`.
    /// Internally, it transitions the state before reading the ACK because `read_ack`
    /// is strictly a `ConfigMode` operation.
    pub async fn enter_config_mode(
        mut self,
    ) -> Result<Ld2411s<UART, ConfigMode>, (Self, Error<UART::Error>)> {
        match self.uart.write_all(cmd::ENABLE_CONFIG.cmd_frame).await {
            Ok(_) => {}
            Err(e) => return Err((self, Error::Write(e))),
        }

        let mut config_sensor = Ld2411s {
            uart: self.uart,
            buf: self.buf,
            _state: PhantomData,
        };

        match config_sensor.read_ack(&cmd::ENABLE_CONFIG).await {
            Ok(_) => Ok(config_sensor),
            Err(e) => {
                let normal_sensor = Ld2411s {
                    uart: config_sensor.uart,
                    buf: config_sensor.buf,
                    _state: PhantomData,
                };
                Err((normal_sensor, e))
            }
        }
    }
}

#[bisync]
impl<UART> Ld2411s<UART, ConfigMode>
where
    UART: Read + Write + ErrorType,
{
    /// Read and parse a command ACK frame from the sensor.
    async fn read_ack(
        &mut self,
        in_cmd: &crate::protocol::CmdSpec,
    ) -> Result<&[u8], Error<UART::Error>> {
        let total_len = in_cmd.ack_payload_len as usize + 10;
        if total_len > BUF_SIZE {
            return Err(Error::BufferOverflow);
        }
        match self.uart.read_exact(&mut self.buf[0..total_len]).await {
            Ok(()) => {
                let frame =
                    AckFrame::ref_from_bytes(&self.buf[0..10]).map_err(|_| Error::InvalidAck)?;
                // Validate header
                if frame.header != frame::CMD_HEADER {
                    return Err(Error::InvalidFrame);
                }

                // Validate cmd
                if frame.ack_cmd_id != in_cmd.ack_cmd_id {
                    return Err(Error::InvalidCmd);
                }

                // Validate ack data length
                if frame.data_len.get() != in_cmd.ack_payload_len {
                    return Err(Error::InvalidAck);
                }

                // Validate status
                if frame.status.get() != 0x0000 {
                    return Err(Error::InvalidCmd);
                }

                // Validate footer (last 4 bytes of the trailing data slice)
                if (total_len < 14) || (&self.buf[total_len - 4..total_len] != &frame::CMD_FOOTER) {
                    return Err(Error::InvalidFrame);
                }

                Ok(&self.buf[10..total_len - 4])
            }
            Err(embedded_io::ReadExactError::UnexpectedEof) => Err(Error::InvalidFrame),
            Err(embedded_io::ReadExactError::Other(e)) => Err(Error::Read(e)),
        }
    }

    /// Build a complete command frame into the provided buffer.
    ///
    /// Returns the number of bytes written into `buf`.
    ///
    /// Frame layout: `[CMD_HEADER(4)][len(2)][cmd_word(2)][payload(N)][CMD_FOOTER(4)]`
    /// Total = 4 + 2 + 2 + N + 4 = 12 + N
    fn build_command_frame(buf: &mut [u8], cmd_word: LeU16, payload: &[u8]) -> Option<usize> {
        let intra_len = 2 + payload.len(); // cmd_word + payload
        let total = 12 + payload.len();

        // `get_mut` acts as an idiomatic bounds check.
        // If the buffer is too small, it returns `None`.
        let out = buf.get_mut(..total)?;

        out[0..4].copy_from_slice(&frame::CMD_HEADER);
        out[4..6].copy_from_slice(&(intra_len as u16).to_le_bytes());
        out[6..8].copy_from_slice(&cmd_word.get().to_le_bytes());

        let payload_end = 8 + payload.len();
        out[8..payload_end].copy_from_slice(payload);
        out[payload_end..].copy_from_slice(&frame::CMD_FOOTER);

        Some(total)
    }

    /// Read the current configuration parameters from the sensor.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] or [`Error::Write`] on UART I/O failure,
    /// or [`Error::InvalidAck`] if the response is malformed.
    pub async fn read_params(&mut self) -> Result<ConfigParams, Error<UART::Error>> {
        self.uart
            .write_all(cmd::READ_PARAMS.cmd_frame)
            .await
            .map_err(Error::Write)?;
        let payload = self.read_ack(&cmd::READ_PARAMS).await?;
        let params = ConfigParams::from_payload(payload).ok_or(Error::InvalidAck)?;
        Ok(params)
    }

    /// Write new configuration parameters to the sensor.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] or [`Error::Write`] on UART I/O failure,
    /// or [`Error::InvalidAck`] if the sensor rejects the parameters.
    pub async fn set_params(&mut self, params: &ConfigParams) -> Result<(), Error<UART::Error>> {
        if !params.is_valid() {
            return Err(Error::InvalidParams);
        }
        let payload = params.to_set_payload();
        let len = Self::build_command_frame(&mut self.buf, cmd::SET_PARAMS.cmd_id, &payload)
            .ok_or(Error::BufferOverflow)?;
        self.uart
            .write_all(&self.buf[..len])
            .await
            .map_err(Error::Write)?;
        let _ack = self.read_ack(&cmd::SET_PARAMS).await?;
        Ok(())
    }

    /// Factory reset the sensor to default settings.
    ///
    /// This causes the sensor to restart and naturally exit config mode.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] or [`Error::Write`] on UART I/O failure,
    /// or [`Error::InvalidAck`] if the sensor rejects the command.
    pub async fn factory_reset(
        mut self,
    ) -> Result<Ld2411s<UART, NormalMode>, (Self, Error<UART::Error>)> {
        match self.uart.write_all(cmd::FACTORY_RESET.cmd_frame).await {
            Ok(_) => {}
            Err(e) => return Err((self, Error::Write(e))),
        }
        match self.read_ack(&cmd::FACTORY_RESET).await {
            Ok(_) => Ok(Ld2411s {
                uart: self.uart,
                buf: self.buf,
                _state: PhantomData,
            }),
            Err(e) => Err((self, e)),
        }
    }

    /// Reboot the sensor module.
    ///
    /// This causes the sensor to restart and naturally exit config mode.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] or [`Error::Write`] on UART I/O failure,
    /// or [`Error::InvalidAck`] if the sensor rejects the command.
    pub async fn reboot(mut self) -> Result<Ld2411s<UART, NormalMode>, (Self, Error<UART::Error>)> {
        match self.uart.write_all(cmd::RESTART.cmd_frame).await {
            Ok(_) => {}
            Err(e) => return Err((self, Error::Write(e))),
        }
        match self.read_ack(&cmd::RESTART).await {
            Ok(_) => Ok(Ld2411s {
                uart: self.uart,
                buf: self.buf,
                _state: PhantomData,
            }),
            Err(e) => Err((self, e)),
        }
    }

    /// Enable or disable the Bluetooth module.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] or [`Error::Write`] on UART I/O failure,
    /// or [`Error::InvalidAck`] if the sensor rejects the command.
    pub async fn set_bluetooth(&mut self, enabled: bool) -> Result<(), Error<UART::Error>> {
        let payload = if enabled { [0x01, 0x00] } else { [0x00, 0x00] };
        let len = Self::build_command_frame(&mut self.buf, cmd::SET_BLUETOOTH.cmd_id, &payload)
            .ok_or(Error::BufferOverflow)?;
        self.uart
            .write_all(&self.buf[..len])
            .await
            .map_err(Error::Write)?;
        let _ack = self.read_ack(&cmd::SET_BLUETOOTH).await?;
        Ok(())
    }

    /// Read the firmware version from the sensor.
    ///
    /// Returns the raw 8-byte firmware version payload from the ACK.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] or [`Error::Write`] on UART I/O failure,
    /// or [`Error::InvalidAck`] if the response is malformed or too short.
    pub async fn read_firmware_version(&mut self) -> Result<[u8; 8], Error<UART::Error>> {
        self.uart
            .write_all(cmd::READ_FIRMWARE.cmd_frame)
            .await
            .map_err(Error::Write)?;
        let payload = self.read_ack(&cmd::READ_FIRMWARE).await?;
        if payload.len() < 8 {
            return Err(Error::InvalidAck);
        }
        let mut out = [0u8; 8];
        out.copy_from_slice(&payload[..8]);
        Ok(out)
    }

    /// Set the UART baud rate.
    ///
    /// After calling this, you must reconfigure your UART to the new baud rate.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] or [`Error::Write`] on UART I/O failure,
    /// or [`Error::InvalidAck`] if the sensor rejects the baud rate.
    pub async fn set_baud_rate(&mut self, baud: BaudRate) -> Result<(), Error<UART::Error>> {
        let payload = (baud as u16).to_le_bytes();
        let len = Self::build_command_frame(&mut self.buf, cmd::SET_BAUD_RATE.cmd_id, &payload)
            .ok_or(Error::BufferOverflow)?;
        self.uart
            .write_all(&self.buf[..len])
            .await
            .map_err(Error::Write)?;
        let _ack = self.read_ack(&cmd::SET_BAUD_RATE).await?;
        Ok(())
    }

    /// Read the Bluetooth MAC address from the sensor.
    ///
    /// Returns the 6-byte MAC address.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Read`] or [`Error::Write`] on UART I/O failure,
    /// or [`Error::InvalidAck`] if the response is malformed or too short.
    pub async fn get_mac_address(&mut self) -> Result<[u8; 6], Error<UART::Error>> {
        self.uart
            .write_all(cmd::GET_MAC_ADDRESS.cmd_frame)
            .await
            .map_err(Error::Write)?;
        let payload = self.read_ack(&cmd::GET_MAC_ADDRESS).await?;
        if payload.len() < 4 {
            return Err(Error::InvalidAck);
        }
        let mut mac = [0u8; 6];
        let mac_len = payload.len().min(6);
        mac[..mac_len].copy_from_slice(&payload[..mac_len]);
        Ok(mac)
    }

    /// Exit configuration mode.
    pub async fn exit_config_mode(
        mut self,
    ) -> Result<Ld2411s<UART, NormalMode>, (Self, Error<UART::Error>)> {
        match self.uart.write_all(cmd::END_CONFIG.cmd_frame).await {
            Ok(_) => {}
            Err(e) => return Err((self, Error::Write(e))),
        }
        match self.read_ack(&cmd::END_CONFIG).await {
            Ok(_) => Ok(Ld2411s {
                uart: self.uart,
                buf: self.buf,
                _state: PhantomData,
            }),
            Err(e) => Err((self, e)),
        }
    }
}
