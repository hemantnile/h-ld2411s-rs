extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

use embedded_io::{ErrorType, Read, Write};

use crate::blocking::Ld2411s;
use crate::error::Error;
use crate::types::{BaudRate, ConfigParams, PresenceData, TargetState};

// ═══════════════════════════════════════════════════════════════════
//  Mock UART
// ═══════════════════════════════════════════════════════════════════

/// A simple mock UART that reads from a pre-filled buffer and captures writes.
#[derive(Debug)]
struct MockUart {
    rx_data: Vec<u8>,
    rx_pos: usize,
    tx_data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MockError;

impl core::fmt::Display for MockError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "mock error")
    }
}

impl core::error::Error for MockError {}

impl embedded_io::Error for MockError {
    fn kind(&self) -> embedded_io::ErrorKind {
        embedded_io::ErrorKind::Other
    }
}

impl MockUart {
    fn new(rx_data: Vec<u8>) -> Self {
        Self {
            rx_data,
            rx_pos: 0,
            tx_data: Vec::new(),
        }
    }
}

impl ErrorType for MockUart {
    type Error = MockError;
}

impl Read for MockUart {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
        if self.rx_pos >= self.rx_data.len() {
            return Ok(0); // EOF
        }
        let available = self.rx_data.len() - self.rx_pos;
        let to_read = buf.len().min(available);
        buf[..to_read].copy_from_slice(&self.rx_data[self.rx_pos..self.rx_pos + to_read]);
        self.rx_pos += to_read;
        Ok(to_read)
    }
}

impl Write for MockUart {
    fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        self.tx_data.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

// ═══════════════════════════════════════════════════════════════════
//  Helper: build ACK response bytes
// ═══════════════════════════════════════════════════════════════════

/// Build a mock ACK frame with the given command word, status, and payload.
fn build_ack(ack_cmd: u16, status: u16, payload: &[u8]) -> Vec<u8> {
    let intra_len = 2 + 2 + payload.len(); // cmd(2) + status(2) + payload
    let mut frame = Vec::new();
    frame.extend_from_slice(&[0xFD, 0xFC, 0xFB, 0xFA]); // header
    frame.extend_from_slice(&(intra_len as u16).to_le_bytes()); // length
    frame.extend_from_slice(&ack_cmd.to_le_bytes()); // ack cmd word
    frame.extend_from_slice(&status.to_le_bytes()); // status
    frame.extend_from_slice(payload); // payload
    frame.extend_from_slice(&[0x04, 0x03, 0x02, 0x01]); // footer
    frame
}

/// Build a success ACK with no payload.
fn success_ack(ack_cmd: u16) -> Vec<u8> {
    build_ack(ack_cmd, 0x0000, &[])
}

fn enter_config_ack() -> Vec<u8> {
    build_ack(0x01FF, 0x0000, &[0x01, 0x00, 0x40, 0x00])
}

// ═══════════════════════════════════════════════════════════════════
//  Protocol Tests — presence data parsing
// ═══════════════════════════════════════════════════════════════════

// ═══════════════════════════════════════════════════════════════════
//  Protocol Tests — config params
// ═══════════════════════════════════════════════════════════════════


#[test]
fn test_config_params_roundtrip() {
    let params = ConfigParams {
        max_motion_cm: 600,
        min_motion_cm: 30,
        max_presence_cm: 350,
        min_presence_cm: 30,
        unoccupied_time_ds: 100,
    };
    let set_payload = params.to_set_payload();
    assert_eq!(set_payload.len(), 30);

    // Verify the read payload round-trips
    let read_payload = [0x58, 0x02, 0x1E, 0x00, 0x5E, 0x01, 0x1E, 0x00, 0x64, 0x00];
    let decoded = ConfigParams::from_payload(&read_payload).unwrap();
    assert_eq!(params, decoded);
}

// ═══════════════════════════════════════════════════════════════════
//  Protocol Tests — command frame building
// ═══════════════════════════════════════════════════════════════════

// ═══════════════════════════════════════════════════════════════════
//  Type Tests
// ═══════════════════════════════════════════════════════════════════

#[test]
fn test_target_state_is_detected() {
    assert!(!TargetState::None.is_detected());
    assert!(TargetState::Motion.is_detected());
    assert!(TargetState::MicroMotion.is_detected());
}

#[test]
fn test_target_state_from_u8() {
    assert_eq!(TargetState::from_u8(0x00), Some(TargetState::None));
    assert_eq!(TargetState::from_u8(0x01), Some(TargetState::Motion));
    assert_eq!(TargetState::from_u8(0x02), Some(TargetState::MicroMotion));
    assert_eq!(TargetState::from_u8(0x03), None);
    assert_eq!(TargetState::from_u8(0xFF), None);
}

#[test]
fn test_baud_rate_default() {
    assert_eq!(BaudRate::default(), BaudRate::Baud256000);
}

#[test]
fn test_target_state_display() {
    use alloc::string::ToString;
    assert_eq!(TargetState::None.to_string(), "no target");
    assert_eq!(TargetState::Motion.to_string(), "motion");
    assert_eq!(TargetState::MicroMotion.to_string(), "micro-motion");
}

#[test]
fn test_presence_data_display() {
    use alloc::string::ToString;
    let p = PresenceData {
        state: TargetState::None,
        distance_cm: 0,
    };
    assert_eq!(p.to_string(), "no target");

    let p = PresenceData {
        state: TargetState::Motion,
        distance_cm: 300,
    };
    assert_eq!(p.to_string(), "motion at 300 cm");
}

// ═══════════════════════════════════════════════════════════════════
//  Driver Tests — presence reading
// ═══════════════════════════════════════════════════════════════════

#[test]
fn test_read_presence_data_no_target() {
    let rx = vec![0xAA, 0xAA, 0x00, 0x00, 0x00, 0x55, 0x55];
    let uart = MockUart::new(rx);
    let mut sensor = Ld2411s::new(uart);

    let report = sensor.read_presence_data().unwrap();
    assert_eq!(report.state, TargetState::None);
    assert_eq!(report.distance_cm, 0);
    assert!(!report.state.is_detected());
}

#[test]
fn test_read_presence_data_motion() {
    // Distance = 150 cm = 0x0096
    let rx = vec![0xAA, 0xAA, 0x01, 0x96, 0x00, 0x55, 0x55];
    let uart = MockUart::new(rx);
    let mut sensor = Ld2411s::new(uart);

    let report = sensor.read_presence_data().unwrap();
    assert_eq!(report.state, TargetState::Motion);
    assert_eq!(report.distance_cm, 150);
    assert!(report.state.is_detected());
}

#[test]
fn test_read_presence_data_micro_motion() {
    // Distance = 200 cm = 0x00C8
    let rx = vec![0xAA, 0xAA, 0x02, 0xC8, 0x00, 0x55, 0x55];
    let uart = MockUart::new(rx);
    let mut sensor = Ld2411s::new(uart);

    let report = sensor.read_presence_data().unwrap();
    assert_eq!(report.state, TargetState::MicroMotion);
    assert_eq!(report.distance_cm, 200);
    assert!(report.state.is_detected());
}

#[test]
fn test_read_presence_data_skips_garbage_before_header() {
    let rx = vec![
        0x12, 0x34, 0x56, // garbage
        0xAA, 0xAA, 0x01, 0x64, 0x00, 0x55, 0x55, // distance = 100
    ];
    let uart = MockUart::new(rx);
    let mut sensor = Ld2411s::new(uart);

    let report = sensor.read_presence_data().unwrap();
    assert_eq!(report.state, TargetState::Motion);
    assert_eq!(report.distance_cm, 100);
}

#[test]
fn test_multiple_presence_in_stream() {
    let rx = vec![
        // Frame 1: no target
        0xAA, 0xAA, 0x00, 0x00, 0x00, 0x55, 0x55, // Frame 2: presence at 250 cm
        0xAA, 0xAA, 0x02, 0xFA, 0x00, 0x55, 0x55,
    ];
    let uart = MockUart::new(rx);
    let mut sensor = Ld2411s::new(uart);

    let r1 = sensor.read_presence_data().unwrap();
    assert_eq!(r1.state, TargetState::None);
    assert_eq!(r1.distance_cm, 0);

    let r2 = sensor.read_presence_data().unwrap();
    assert_eq!(r2.state, TargetState::MicroMotion);
    assert_eq!(r2.distance_cm, 250);
}

// ═══════════════════════════════════════════════════════════════════
//  Driver Tests — config commands (with enter/exit config wrapping)
// ═══════════════════════════════════════════════════════════════════

#[test]
fn test_read_params() {
    let mut config_payload = vec![0x58, 0x02, 0x1E, 0x00, 0x5E, 0x01, 0x1E, 0x00, 0x2C, 0x01];
    config_payload.resize(50, 0); // Pad to 50 bytes, making total data_len = 54
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(build_ack(0x0173, 0x0000, &config_payload)); // read params ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let mut sensor = sensor.enter_config_mode().unwrap();

    let params = sensor.read_params().unwrap();
    let _sensor = sensor.exit_config_mode().unwrap();
    assert_eq!(params.max_motion_cm, 600);
    assert_eq!(params.min_motion_cm, 30);
    assert_eq!(params.max_presence_cm, 350);
    assert_eq!(params.min_presence_cm, 30);
    assert_eq!(params.unoccupied_time_ds, 300);
}

#[test]
fn test_set_params() {
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(success_ack(0x0167)); // set params ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let mut sensor = sensor.enter_config_mode().unwrap();

    let params = ConfigParams {
        max_motion_cm: 717,
        min_motion_cm: 30,
        max_presence_cm: 425,
        min_presence_cm: 30,
        unoccupied_time_ds: 20,
    };
    assert!(sensor.set_params(&params).is_ok());
    let _sensor = sensor.exit_config_mode().unwrap();
}

#[test]
fn test_factory_reset() {
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(success_ack(0x01A2)); // factory reset ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let sensor = sensor.enter_config_mode().unwrap();

    assert!(sensor.factory_reset().is_ok());
}

#[test]
fn test_reboot() {
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(success_ack(0x01A3)); // restart ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let sensor = sensor.enter_config_mode().unwrap();

    assert!(sensor.reboot().is_ok());
}

#[test]
fn test_set_bluetooth_on() {
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(success_ack(0x01A4)); // set bluetooth ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let mut sensor = sensor.enter_config_mode().unwrap();

    assert!(sensor.set_bluetooth(true).is_ok());
    let _sensor = sensor.exit_config_mode().unwrap();
}

#[test]
fn test_set_bluetooth_off() {
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(success_ack(0x01A4)); // set bluetooth ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let mut sensor = sensor.enter_config_mode().unwrap();

    assert!(sensor.set_bluetooth(false).is_ok());
    let _sensor = sensor.exit_config_mode().unwrap();
}

#[test]
fn test_read_firmware_version() {
    let fw_payload = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08];
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(build_ack(0x01A0, 0x0000, &fw_payload)); // firmware ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let mut sensor = sensor.enter_config_mode().unwrap();

    let fw = sensor.read_firmware_version().unwrap();
    let _sensor = sensor.exit_config_mode().unwrap();
    assert_eq!(fw, fw_payload);
}

#[test]
fn test_set_baud_rate() {
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(success_ack(0x01A1)); // set baud rate ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let mut sensor = sensor.enter_config_mode().unwrap();

    assert!(sensor.set_baud_rate(BaudRate::Baud115200).is_ok());
    let _sensor = sensor.exit_config_mode().unwrap();
}

#[test]
fn test_get_mac_address() {
    let mac_payload = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK
    rx.extend(build_ack(0x01A5, 0x0000, &mac_payload)); // mac address ACK
    rx.extend(success_ack(0x01FE)); // exit config ACK

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let mut sensor = sensor.enter_config_mode().unwrap();

    let mac = sensor.get_mac_address().unwrap();
    let _sensor = sensor.exit_config_mode().unwrap();
    assert_eq!(mac, mac_payload);
}

#[test]
fn test_config_command_failed_enter() {
    // enter config mode returns failure
    let rx = build_ack(0x01FF, 0x0001, &[0x00, 0x00, 0x00, 0x00]); // status = 1 (failure)
    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);

    assert!(matches!(sensor.enter_config_mode(), Err((_, Error::InvalidCmd))));
}

#[test]
fn test_config_command_failed_command() {
    let mut rx = Vec::new();
    rx.extend(enter_config_ack()); // enter config ACK (ok)
    rx.extend(build_ack(0x01A2, 0x0001, &[])); // factory reset ACK (failure)

    let uart = MockUart::new(rx);
    let sensor = Ld2411s::new(uart);
    let sensor = sensor.enter_config_mode().unwrap();

    assert!(matches!(sensor.factory_reset(), Err((_, Error::InvalidCmd))));
}

// ═══════════════════════════════════════════════════════════════════
//  Driver Tests — lifecycle
// ═══════════════════════════════════════════════════════════════════

#[test]
fn test_free_returns_uart() {
    let uart = MockUart::new(vec![]);
    let sensor = Ld2411s::new(uart);
    let uart = sensor.free();
    assert!(uart.tx_data.is_empty());
}

// ═══════════════════════════════════════════════════════════════════
//  Error Tests
// ═══════════════════════════════════════════════════════════════════

#[test]
fn test_error_display() {
    use alloc::format;
    let err: Error<&str> = Error::Read("io fail");
    assert_eq!(format!("{err}"), "uart read error: \"io fail\"");

    let err: Error<()> = Error::InvalidFrame;
    assert_eq!(format!("{err}"), "invalid frame");

    let err: Error<()> = Error::InvalidAck;
    assert_eq!(format!("{err}"), "invalid ack");

    let err: Error<()> = Error::BufferOverflow;
    assert_eq!(format!("{err}"), "buffer overflow");
}
