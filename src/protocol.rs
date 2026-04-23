use zerocopy::byteorder::little_endian::U16 as LeU16;
use zerocopy::{FromBytes, Immutable, KnownLayout, Unaligned};

/// Data report frame constants (sensor → host).
pub(crate) mod frame {
    /// Report frame header: `0xAA 0xAA`.
    pub const REPORT_HEADER: [u8; 2] = [0xAA, 0xAA];
    /// Report frame footer: `0x55 0x55`.
    pub const REPORT_FOOTER: [u8; 2] = [0x55, 0x55];

    /// Command / ACK frame header: `0xFD 0xFC 0xFB 0xFA`.
    pub const CMD_HEADER: [u8; 4] = [0xFD, 0xFC, 0xFB, 0xFA];
    /// Command / ACK frame footer: `0x04 0x03 0x02 0x01`.
    pub const CMD_FOOTER: [u8; 4] = [0x04, 0x03, 0x02, 0x01];

    /// Data report frame size: always 7 bytes (header + state + distance + footer).
    /// Format: `AA AA TT DD DD 55 55`
    pub const REPORT_LEN: usize = 7;
}

/// Fixed-size 7-byte report frame from the LD2411S sensor.
///
/// Wire format: `[AA AA TT DD_lo DD_hi 55 55]`
///
/// Zero-copy parsed via [`zerocopy::FromBytes`].
#[derive(FromBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C, packed)]
pub(crate) struct PresenceDataFrame {
    /// Frame header — must be `[0xAA, 0xAA]`.
    pub header: [u8; 2],
    /// Target state byte (`0x00`, `0x01`, `0x02`).
    pub state: u8,
    /// Distance to target in cm (little-endian u16).
    pub distance_cm: LeU16,
    /// Frame footer — must be `[0x55, 0x55]`.
    pub footer: [u8; 2],
}

/// ACK frame from the LD2411S sensor (variable length).
///
/// Wire format: `[FD FC FB FA  LL LL  CC CC  SS SS  <data…>]`
///
/// The first 10 bytes are fixed fields; `data` holds the remaining
/// bytes (command-specific response payload **and** the 4-byte footer).
///
/// Zero-copy parsed via [`zerocopy::FromBytes`] (DST with trailing `[u8]`).
#[derive(FromBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C, packed)]
pub(crate) struct AckFrame {
    /// Frame header — must be `[0xFD, 0xFC, 0xFB, 0xFA]`.
    pub header: [u8; 4],
    /// Intra-frame data length (little-endian u16).
    /// Covers `ack_cmd + status + response data`.
    pub data_len: LeU16,
    /// ACK command word (little-endian u16).
    /// Equal to `original_cmd | 0x0100`.
    pub ack_cmd_id: LeU16,
    /// Status word (little-endian u16).
    /// `0x0000` = success, non-zero = failure.
    pub status: LeU16,
    /// Variable-length tail: response data bytes followed by the
    /// 4-byte footer `[0x04, 0x03, 0x02, 0x01]`.
    pub data: [u8],
}

/// A command specification bundling the pre-built frame bytes with
/// the expected ACK metadata for validation.
///
/// All fields are compile-time constants — zero runtime cost.
pub(crate) struct CmdSpec {
    /// Complete pre-built command frame (header + len + cmd + payload + footer).
    pub cmd_frame: &'static [u8],
    /// Command word (little-endian u16).
    pub cmd_id: LeU16,
    /// Expected ACK command word (little-endian u16): `cmd | 0x0100`.
    pub ack_cmd_id: LeU16,
    /// Expected ACK intra-frame data length: `ack_cmd(2) + status(2) + data(N)`.
    pub ack_payload_len: u16,
}

/// Pre-built command specs for all LD2411S commands.
///
/// These are fully evaluated at compile time — zero runtime cost.
///
/// ## Frame layout
/// ```text
/// [HEADER(4)][len(2)][cmd(2)][payload(N)][FOOTER(4)]
///  FD FC FB FA  LL LL  CC CC  PP ...       04 03 02 01
/// ```
/// - `len` = size of `cmd + payload` (i.e., `2 + N`), as u16 LE.
/// - `cmd` = command word, u16 LE.
pub(crate) mod cmd {
    use super::{CmdSpec, LeU16};

    // ════════════════════════════════════════════════════════════════
    //  Fixed-payload commands (no runtime parameters)
    // ════════════════════════════════════════════════════════════════

    /// Enter configuration mode.
    /// cmd=0x00FF, payload=`[0x01, 0x00]`, len=4.
    /// ```text
    /// FD FC FB FA  04 00  FF 00  01 00  04 03 02 01
    /// ╰─ header ─╯ ╰len╯ ╰cmd─╯ ╰pay╯  ╰─ footer ─╯
    /// ```
    pub const ENABLE_CONFIG: CmdSpec = CmdSpec {
        cmd_frame: &[
            0xFD, 0xFC, 0xFB, 0xFA, // header
            0x04, 0x00, // len = 4
            0xFF, 0x00, // cmd = 0x00FF
            0x01, 0x00, // payload: enable
            0x04, 0x03, 0x02, 0x01, // footer
        ],
        cmd_id: LeU16::new(0x00FF),
        ack_cmd_id: LeU16::new(0x01FF),
        ack_payload_len: 8,
    };

    /// Exit configuration mode.
    /// cmd=0x00FE, no payload, len=2.
    pub const END_CONFIG: CmdSpec = CmdSpec {
        cmd_frame: &[
            0xFD, 0xFC, 0xFB, 0xFA, // header
            0x02, 0x00, // len = 2
            0xFE, 0x00, // cmd = 0x00FE
            0x04, 0x03, 0x02, 0x01, // footer
        ],
        cmd_id: LeU16::new(0x00FE),
        ack_cmd_id: LeU16::new(0x01FE),
        ack_payload_len: 4,
    };

    /// Read current parameters. cmd=0x0073, no payload, len=2.
    pub const READ_PARAMS: CmdSpec = CmdSpec {
        cmd_frame: &[
            0xFD, 0xFC, 0xFB, 0xFA, // header
            0x02, 0x00, // len = 2
            0x73, 0x00, // cmd = 0x0073
            0x04, 0x03, 0x02, 0x01, // footer
        ],
        cmd_id: LeU16::new(0x0073),
        ack_cmd_id: LeU16::new(0x0173),
        ack_payload_len: 54,
    };

    /// Read firmware version. cmd=0x00A0, no payload, len=2.
    pub const READ_FIRMWARE: CmdSpec = CmdSpec {
        cmd_frame: &[
            0xFD, 0xFC, 0xFB, 0xFA, // header
            0x02, 0x00, // len = 2
            0xA0, 0x00, // cmd = 0x00A0
            0x04, 0x03, 0x02, 0x01, // footer
        ],
        cmd_id: LeU16::new(0x00A0),
        ack_cmd_id: LeU16::new(0x01A0),
        ack_payload_len: 12,
    };

    /// Factory reset. cmd=0x00A2, no payload, len=2.
    pub const FACTORY_RESET: CmdSpec = CmdSpec {
        cmd_frame: &[
            0xFD, 0xFC, 0xFB, 0xFA, // header
            0x02, 0x00, // len = 2
            0xA2, 0x00, // cmd = 0x00A2
            0x04, 0x03, 0x02, 0x01, // footer
        ],
        cmd_id: LeU16::new(0x00A2),
        ack_cmd_id: LeU16::new(0x01A2),
        ack_payload_len: 4,
    };

    /// Restart / reboot module. cmd=0x00A3, no payload, len=2.
    pub const RESTART: CmdSpec = CmdSpec {
        cmd_frame: &[
            0xFD, 0xFC, 0xFB, 0xFA, // header
            0x02, 0x00, // len = 2
            0xA3, 0x00, // cmd = 0x00A3
            0x04, 0x03, 0x02, 0x01, // footer
        ],
        cmd_id: LeU16::new(0x00A3),
        ack_cmd_id: LeU16::new(0x01A3),
        ack_payload_len: 4,
    };

    /// Get Bluetooth MAC address. cmd=0x00A5, payload=`[0x01, 0x00]`, len=4.
    pub const GET_MAC_ADDRESS: CmdSpec = CmdSpec {
        cmd_frame: &[
            0xFD, 0xFC, 0xFB, 0xFA, // header
            0x04, 0x00, // len = 4
            0xA5, 0x00, // cmd = 0x00A5
            0x01, 0x00, // payload: query
            0x04, 0x03, 0x02, 0x01, // footer
        ],
        cmd_id: LeU16::new(0x00A5),
        ack_cmd_id: LeU16::new(0x01A5),
        ack_payload_len: 10,
    };

    /// Set Bluetooth. cmd=0x00A4 (frame built at runtime via `build_command_frame`).
    pub const SET_BLUETOOTH: CmdSpec = CmdSpec {
        cmd_frame: &[],
        cmd_id: LeU16::new(0x00A4),
        ack_cmd_id: LeU16::new(0x01A4),
        ack_payload_len: 4,
    };

    /// Set parameters. cmd=0x0067 (frame built at runtime via `build_command_frame`).
    pub const SET_PARAMS: CmdSpec = CmdSpec {
        cmd_frame: &[],
        cmd_id: LeU16::new(0x0067),
        ack_cmd_id: LeU16::new(0x0167),
        ack_payload_len: 4,
    };

    /// Set baud rate. cmd=0x00A1.
    pub const SET_BAUD_RATE: CmdSpec = CmdSpec {
        cmd_frame: &[],
        cmd_id: LeU16::new(0x00A1),
        ack_cmd_id: LeU16::new(0x01A1),
        ack_payload_len: 4,
    };
}
