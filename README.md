# h-ld2411s-rs

A platform-agnostic, `no_std`-compatible Rust driver for the **HLK-LD2411S** 24GHz
mmWave human presence radar sensor, supporting both blocking and asynchronous
UART communication.

## Sensor Overview

The HLK-LD2411S is a 24GHz millimeter-wave human presence radar sensor that
detects motion and micro-motion (stationary presence) targets with distance
measurement. It communicates over UART using a binary framed protocol.

- Detects motion targets up to **717 cm**
- Detects micro-motion (presence) targets up to **425 cm**
- Continuous 7-byte data reports at ~10 Hz
- Configurable detection ranges and unoccupied delay
- Default UART: **256000 baud, 8N1**

## Features

| Feature | Description |
|---------|-------------|
| `async` (default) | Asynchronous API using `embedded-io-async` |
| `blocking` | Blocking API using `embedded-io` |

## Installation

Add the driver to your `Cargo.toml`:

```toml
[dependencies]
h-ld2411s-rs = "0.1.0"
```

### Blocking API

To use the blocking API instead, disable default features:

```toml
[dependencies]
h-ld2411s-rs = { version = "0.1.0", default-features = false, features = ["blocking"] }
```

## Quick Start

```rust,ignore
use h_ld2411s::asynchronous::Ld2411s;
use h_ld2411s::types::*;

// Create driver instance (UART must be pre-configured to 256000/8N1)
let mut sensor = Ld2411s::new(uart);

// Read continuous presence data
loop {
    match sensor.read_presence_data().await {
        Ok(data) => {
            if data.state.is_detected() {
                log::info!("{} at {} cm", data.state, data.distance_cm);
            }
        }
        Err(e) => log::error!("read error: {e}"),
    }
}
```

## Public API

This driver uses the **Typestate Pattern** to ensure configuration commands can only be executed when the sensor is placed into configuration mode.

### Normal Mode Methods

| Method | Description |
|--------|-------------|
| `new(uart)` | Create a new driver instance in Normal Mode |
| `free()` | Release the underlying UART |
| `read_presence_data()` | Read the next presence report from the data stream |
| `enter_config_mode()` | Transition the driver into Configuration Mode |

### Configuration Mode Methods

| Method | Description |
|--------|-------------|
| `read_params()` | Read current configuration parameters |
| `set_params(params)` | Write new configuration parameters |
| `factory_reset()` | Factory reset the sensor (returns to Normal Mode) |
| `reboot()` | Reboot the sensor module (returns to Normal Mode) |
| `set_bluetooth(enabled)` | Enable or disable Bluetooth |
| `read_firmware_version()` | Read the 8-byte firmware version |
| `set_baud_rate(baud)` | Set the UART baud rate |
| `get_mac_address()` | Read the Bluetooth MAC address |
| `exit_config_mode()` | Transition the driver back to Normal Mode |

## Documentation

- **[User Guide](docs/user_guide.md)** — Detailed usage instructions and protocol reference
- **[API Docs](https://docs.rs/h-ld2411s-rs)** — Generated API documentation
- **[Examples](examples/)** — Usage examples

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT License ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.
