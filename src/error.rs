/// Error types for LD2411S driver operations.
///
/// Generic over `E`, the underlying UART error type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error<E> {
    /// UART read error.
    Read(E),
    /// UART write error.
    Write(E),
    /// Malformed frame (bad header, footer, or length).
    InvalidFrame,
    /// Malformed presence data content.
    InvalidPresence,
    /// Malformed or failed command ACK.
    InvalidAck,
    /// Invalid configuration parameters.
    InvalidParams,
    /// Frame too large for internal buffer.
    BufferOverflow,
    /// Wrong command received.
    InvalidCmd,
}

impl<E: core::fmt::Debug> core::fmt::Display for Error<E> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Error::Read(e) => write!(f, "uart read error: {e:?}"),
            Error::Write(e) => write!(f, "uart write error: {e:?}"),
            Error::InvalidFrame => f.write_str("invalid frame"),
            Error::InvalidPresence => f.write_str("invalid presence data"),
            Error::InvalidAck => f.write_str("invalid ack"),
            Error::InvalidParams => f.write_str("invalid parameters"),
            Error::BufferOverflow => f.write_str("buffer overflow"),
            Error::InvalidCmd => f.write_str("invalid cmd"),
        }
    }
}

impl<E: core::fmt::Debug> core::error::Error for Error<E> {}
