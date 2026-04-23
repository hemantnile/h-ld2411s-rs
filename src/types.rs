/// Target state reported by the LD2411S sensor.
///
/// Parsed from the state byte in a [`PresenceData`] frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
#[repr(u8)]
pub enum TargetState {
    /// No target detected.
    #[default]
    None = 0x00,
    /// Motion target detected.
    Motion = 0x01,
    /// Micro-motion (stationary presence) target detected.
    MicroMotion = 0x02,
}

impl TargetState {
    /// Try to convert a raw byte to a [`TargetState`].
    ///
    /// Returns `None` if the byte does not correspond to a known state.
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x00 => Some(Self::None),
            0x01 => Some(Self::Motion),
            0x02 => Some(Self::MicroMotion),
            _ => None,
        }
    }

    /// Returns `true` if any target is detected (motion or micro-motion).
    pub fn is_detected(self) -> bool {
        self != Self::None
    }
}

impl core::fmt::Display for TargetState {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::None => f.write_str("no target"),
            Self::Motion => f.write_str("motion"),
            Self::MicroMotion => f.write_str("micro-motion"),
        }
    }
}

/// Parsed presence data from the LD2411S sensor.
///
/// The sensor continuously outputs 7-byte frames over UART:
/// `AA AA TT DD DD 55 55`
///
/// - `TT` = target state byte
/// - `DD DD` = distance in cm (u16 LE, always present)
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresenceData {
    /// Target state (none, motion, micro-motion).
    ///
    /// See [`TargetState`] for possible values.
    pub state: TargetState,
    /// Distance to target in centimeters.
    ///
    /// Always present in the frame. Only meaningful when
    /// `state != TargetState::None`.
    pub distance_cm: u16,
}

impl core::fmt::Display for PresenceData {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.state {
            TargetState::None => f.write_str("no target"),
            _ => write!(f, "{} at {} cm", self.state, self.distance_cm),
        }
    }
}

/// Configuration parameters of the LD2411S sensor.
///
/// Returned by reading parameters (command `0x0073`).
/// Written via setting parameters (command `0x0067`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConfigParams {
    /// Maximum motion detection distance (cm). Range: 30–717.
    pub max_motion_cm: u16,
    /// Minimum motion detection distance (cm). Range: 30–717.
    pub min_motion_cm: u16,
    /// Maximum micro-motion/presence detection distance (cm). Range: 30–425.
    pub max_presence_cm: u16,
    /// Minimum micro-motion/presence detection distance (cm). Range: 30–425.
    pub min_presence_cm: u16,
    /// Unoccupied delay time (units of 100 ms).
    ///
    /// For example, `20` = 2.0 seconds, `100` = 10.0 seconds.
    pub unoccupied_time_ds: u16,
}

impl ConfigParams {
    /// Encode parameters into the 30-byte payload for the set-parameters command (`0x0067`).
    pub(crate) fn to_set_payload(self) -> [u8; 30] {
        let max_mot = self.max_motion_cm.to_le_bytes();
        let min_mot = self.min_motion_cm.to_le_bytes();
        let max_pres = self.max_presence_cm.to_le_bytes();
        let min_pres = self.min_presence_cm.to_le_bytes();
        let unocc = self.unoccupied_time_ds.to_le_bytes();

        [
            // Reserved + max_motion
            0x00,
            0x00,
            max_mot[0],
            max_mot[1],
            // Reserved + index 0x0001 + min_motion
            0x00,
            0x00,
            0x01,
            0x00,
            min_mot[0],
            min_mot[1],
            // Reserved + index 0x0002 + max_presence
            0x00,
            0x00,
            0x02,
            0x00,
            max_pres[0],
            max_pres[1],
            // Reserved + index 0x0003 + min_presence
            0x00,
            0x00,
            0x03,
            0x00,
            min_pres[0],
            min_pres[1],
            // Reserved + index 0x0004 + unoccupied_time
            0x00,
            0x00,
            0x04,
            0x00,
            unocc[0],
            unocc[1],
            // Trailing reserved
            0x00,
            0x00,
        ]
    }

    /// Check if the configuration parameters are within hardware limits.
    ///
    /// The sensor requires:
    /// - `max_motion_cm` and `min_motion_cm` to be between 30 and 717 cm.
    /// - `max_presence_cm` and `min_presence_cm` to be between 30 and 425 cm.
    pub fn is_valid(&self) -> bool {
        (30..=717).contains(&self.max_motion_cm)
            && (30..=717).contains(&self.min_motion_cm)
            && (30..=425).contains(&self.max_presence_cm)
            && (30..=425).contains(&self.min_presence_cm)
    }

    /// Parse parameters from the read parameters ACK payload (`0x0073`).
    pub(crate) fn from_payload(payload: &[u8]) -> Option<Self> {
        if payload.len() < 10 {
            return None;
        }
        Some(Self {
            max_motion_cm: u16::from_le_bytes([payload[0], payload[1]]),
            min_motion_cm: u16::from_le_bytes([payload[2], payload[3]]),
            max_presence_cm: u16::from_le_bytes([payload[4], payload[5]]),
            min_presence_cm: u16::from_le_bytes([payload[6], payload[7]]),
            unoccupied_time_ds: u16::from_le_bytes([payload[8], payload[9]]),
        })
    }
}

/// Supported UART baud rates for the LD2411S sensor.
///
/// The default is [`BaudRate::Baud256000`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
#[repr(u16)]
pub enum BaudRate {
    /// 9600 baud.
    Baud9600 = 1,
    /// 19200 baud.
    Baud19200 = 2,
    /// 38400 baud.
    Baud38400 = 3,
    /// 57600 baud.
    Baud57600 = 4,
    /// 115200 baud.
    Baud115200 = 5,
    /// 230400 baud.
    Baud230400 = 6,
    /// 256000 baud (default).
    #[default]
    Baud256000 = 7,
    /// 460800 baud.
    Baud460800 = 8,
}
