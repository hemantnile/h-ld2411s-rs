//! # LD2411S Presence Monitoring Example
//!
//! This example demonstrates how to use the `h_ld2411s` driver with a blocking
//! UART to read continuous presence data and configure the sensor.
//!
//! ## Target
//!
//! This example is written for ESP32-C6 using `esp-hal`, but the driver is
//! platform-agnostic — adapt the UART setup for your MCU.
//!
//! ## Wiring
//!
//! | LD2411S | ESP32-C6 |
//! |---------|----------|
//! | TX      | GPIO4 (RX) |
//! | RX      | GPIO5 (TX) |
//! | VCC     | 5V         |
//! | GND     | GND        |

// NOTE: This example uses pseudo-code for the HAL setup.
// Replace with your actual HAL initialization for your target MCU.

#[allow(unused_imports)]
use h_ld2411s::blocking::Ld2411s;
#[allow(unused_imports)]
use h_ld2411s::types::{BaudRate, ConfigParams, TargetState};

/// Example: reading presence data in a loop.
///
/// ```rust,ignore
/// // 1. Initialize your UART at 256000 baud, 8N1
/// let uart = hal::uart::Uart::new(/* ... 256000 baud, 8N1 ... */);
///
/// // 2. Create the driver
/// let mut sensor = Ld2411s::new(uart);
///
/// // 3. Read presence data continuously
/// loop {
///     match sensor.read_presence_data() {
///         Ok(data) => {
///             match data.state {
///                 TargetState::None => {
///                     println!("No target detected");
///                 }
///                 TargetState::Motion => {
///                     println!("Motion detected at {} cm", data.distance_cm);
///                 }
///                 TargetState::MicroMotion => {
///                     println!("MicroMotion detected at {} cm", data.distance_cm);
///                 }
///             }
///
///             // Alternative: use is_detected() for a simple check
///             if data.state.is_detected() {
///                 println!("Target: {} at {} cm", data.state, data.distance_cm);
///             }
///         }
///         Err(e) => {
///             eprintln!("Read error: {e}");
///         }
///     }
/// }
/// ```
pub fn example_read_presence() {}

/// Example: configuring sensor parameters.
///
/// ```rust,ignore
/// let mut sensor = Ld2411s::new(uart);
///
/// // Enter configuration mode
/// let mut sensor = sensor.enter_config_mode()?;
///
/// // Read current config
/// let current = sensor.read_params()?;
/// println!("Current max motion: {} cm", current.max_motion_cm);
///
/// // Write new config
/// let params = ConfigParams {
///     max_motion_cm: 500,       // Detect motion up to 5 meters
///     min_motion_cm: 50,        // Ignore motion closer than 50 cm
///     max_presence_cm: 300,     // Detect presence up to 3 meters
///     min_presence_cm: 30,      // Minimum presence range
///     unoccupied_time_ds: 50,   // 5 second unoccupied delay
/// };
/// sensor.set_params(&params)?;
/// println!("Configuration updated!");
///
/// // Exit configuration mode
/// let _sensor = sensor.exit_config_mode()?;
/// ```
pub fn example_configure() {}

/// Example: Bluetooth and diagnostics.
///
/// ```rust,ignore
/// let mut sensor = Ld2411s::new(uart);
///
/// // Enter configuration mode
/// let mut sensor = sensor.enter_config_mode()?;
///
/// // Read firmware version
/// let fw = sensor.read_firmware_version()?;
/// println!("Firmware: {:02X?}", fw);
///
/// // Get MAC address
/// let mac = sensor.get_mac_address()?;
/// println!("MAC: {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
///     mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]);
///
/// // Disable Bluetooth to save power
/// sensor.set_bluetooth(false)?;
///
/// // Change baud rate (remember to reconfigure UART after!)
/// sensor.set_baud_rate(BaudRate::Baud115200)?;
/// // ... reconfigure UART to 115200 here ...
///
/// // Factory reset if needed
/// sensor.factory_reset()?;
///
/// // Reboot (automatically exits config mode)
/// let _sensor = sensor.reboot()?;
/// ```
pub fn example_bluetooth_diagnostics() {}

// This file is for documentation purposes only.
// It cannot be compiled as a standalone binary without a HAL UART implementation.
fn main() {
    println!("See the doc comments above for usage examples.");
    println!("Adapt the UART setup for your specific MCU/HAL.");
}
