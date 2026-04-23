#![no_std]
#![doc = include_str!("../README.md")]
#![allow(clippy::duplicate_mod)]

pub mod error;
pub(crate) mod protocol;
pub mod types;

#[cfg(feature = "async")]
#[path = "."]
pub mod asynchronous {
    use bisync::asynchronous::*;
    use embedded_io::ErrorType;
    use embedded_io_async::{Read, Write};

    pub mod driver;

    pub use driver::*;
}

#[cfg(feature = "blocking")]
#[path = "."]
pub mod blocking {
    use bisync::synchronous::*;
    use embedded_io::{ErrorType, Read, Write};

    pub mod driver;

    pub use driver::*;
}

#[cfg(test)]
mod tests;
