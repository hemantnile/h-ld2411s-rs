# LD2411S Driver — User Guide

## Table of Contents

- [Overview](#overview)
- [Hardware Setup](#hardware-setup)
- [Getting Started](#getting-started)
- [Reading Presence Data](#reading-presence-data)
- [Configuration](#configuration)
- [Bluetooth Control](#bluetooth-control)
- [Firmware & Diagnostics](#firmware--diagnostics)
- [Baud Rate](#baud-rate)
- [Error Handling](#error-handling)
- [Protocol Reference](#protocol-reference)

---

## Overview

The `ld2411s` crate provides a `no_std`-compatible Rust driver for the
**HLK-LD2411S** 24GHz mmWave human presence radar sensor. It communicates over
UART using a binary framed protocol and supports both blocking and async I/O
via feature flags.

### Capabilities

| Capability | Range |
|---|---|
| Motion detection | 30–717 cm |
| Micro-motion (presence) detection | 30–425 cm |
| Unoccupied delay | 0–65535 × 100 ms |
| Data report rate | ~10 Hz |

---

## Hardware Setup

### Wiring

| LD2411S Pin | MCU Pin | Description |
|---|---|---|
| TX | UART RX | Sensor transmit → MCU receive |
| RX | UART TX | MCU transmit → Sensor receive |
| VCC | 5V | Power supply (5V recommended) |
| GND | GND | Common ground |

### UART Configuration

| Parameter | Value |
|---|---|
| Baud rate | 256000 (default) |
| Data bits | 8 |
| Parity | None |
| Stop bits | 1 |

> **Note:** The sensor's default baud rate is 256000. Configure your MCU's UART
> peripheral to match before creating the driver instance.

---

## Getting Started

### Cargo.toml

**Async (default):**
```toml
[dependencies]
ld2411s = "0.1.0"
```

**Blocking:**
```toml
[dependencies]
ld2411s = { version = "0.1.0", default-features = false, features = ["blocking"] }
```

### Creating the Driver

```rust,ignore
use ld2411s::asynchronous::Ld2411s;  // or ld2411s::blocking::Ld2411s
use ld2411s::types::*;
use ld2411s::error::Error;

let mut sensor = Ld2411s::new(uart);
```

The UART peripheral must already be configured (256000/8N1). The driver does not
manage UART initialization.

---

## Reading Presence Data

The sensor continuously outputs 7-byte data frames. Call `read_presence_data()`
in a loop to read them:

```rust,ignore
loop {
    match sensor.read_presence_data().await {
        Ok(data) => {
            match data.state {
                TargetState::None => {
                    // No target detected
                }
                TargetState::Motion => {
                    log::info!("Motion at {} cm", data.distance_cm);
                }
                TargetState::MicroMotion => {
                    log::info!("Presence at {} cm", data.distance_cm);
                }
            }
        }
        Err(e) => log::error!("Sensor error: {e}"),
    }
}
```

### `PresenceData` Fields

| Field | Type | Description |
|---|---|---|
| `state` | `TargetState` | `None`, `Motion`, or `MicroMotion` |
| `distance_cm` | `u16` | Distance in centimeters (valid when state ≠ None) |

### `TargetState` Methods

| Method | Description |
|---|---|
| `is_detected()` | `true` if any target (motion or micro-motion) |

You can also pattern-match directly on the enum variants or compare with `==`.

---

## Configuration

### Reading Current Parameters

```rust,ignore
let params = sensor.read_params().await?;
log::info!("Max motion: {} cm", params.max_motion_cm);
log::info!("Unoccupied delay: {} × 100ms", params.unoccupied_time_ds);
```

### Writing Parameters

```rust,ignore
use ld2411s::types::ConfigParams;

let params = ConfigParams {
    max_motion_cm: 600,      // 30–717
    min_motion_cm: 30,       // 30–717
    max_presence_cm: 350,    // 30–425
    min_presence_cm: 30,     // 30–425
    unoccupied_time_ds: 100, // 100 × 100ms = 10 seconds
};

sensor.set_params(&params).await?;
```

### `ConfigParams` Fields

| Field | Type | Range | Description |
|---|---|---|---|
| `max_motion_cm` | `u16` | 30–717 | Maximum motion detection distance (cm) |
| `min_motion_cm` | `u16` | 30–717 | Minimum motion detection distance (cm) |
| `max_presence_cm` | `u16` | 30–425 | Maximum presence detection distance (cm) |
| `min_presence_cm` | `u16` | 30–425 | Minimum presence detection distance (cm) |
| `unoccupied_time_ds` | `u16` | 0–65535 | Unoccupied delay in units of 100 ms |

### Factory Reset

```rust,ignore
sensor.factory_reset().await?;
```

### Reboot

```rust,ignore
sensor.reboot().await?;
```

---

## Bluetooth Control

### Enable/Disable Bluetooth

```rust,ignore
sensor.set_bluetooth(true).await?;   // Enable
sensor.set_bluetooth(false).await?;  // Disable
```

### Read Bluetooth MAC Address

```rust,ignore
let mac = sensor.get_mac_address().await?;
log::info!("MAC: {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
    mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]);
```

---

## Firmware & Diagnostics

### Read Firmware Version

```rust,ignore
let fw = sensor.read_firmware_version().await?;
log::info!("Firmware: {:?}", fw);
```

Returns a raw 8-byte array from the sensor's firmware version response.

---

## Baud Rate

### Changing the Baud Rate

```rust,ignore
use ld2411s::types::BaudRate;

sensor.set_baud_rate(BaudRate::Baud115200).await?;
// After this call, reconfigure your UART to 115200 baud!
```

### Available Baud Rates

| Variant | Baud rate (bps) |
|---|---|
| `Baud9600` | 9,600 |
| `Baud19200` | 19,200 |
| `Baud38400` | 38,400 |
| `Baud57600` | 57,600 |
| `Baud115200` | 115,200 |
| `Baud230400` | 230,400 |
| `Baud256000` | 256,000 (default) |
| `Baud460800` | 460,800 |

> **Important:** After changing the baud rate, you must reconfigure your MCU's
> UART peripheral to match the new rate. The sensor will use the new rate
> immediately after a successful ACK.

---

## Error Handling

All driver methods return `Result<T, Error<E>>` where `E` is the UART error type.

| Error Variant | Description |
|---|---|
| `Error::Read(e)` | UART read failure |
| `Error::Write(e)` | UART write failure |
| `Error::InvalidFrame` | Malformed frame (bad header, footer, or length) |
| `Error::InvalidPresence` | Unrecognized presence state byte |
| `Error::InvalidAck` | Command ACK failed or malformed |
| `Error::BufferOverflow` | Frame too large for internal buffer |

---

## Protocol Reference

### Data Report Frame (sensor → host)

The sensor continuously outputs 7-byte data report frames:

```
┌──────────┬───────┬──────────┬──────────┐
│ Header   │ State │ Distance │ Footer   │
│ AA AA    │  TT   │ DD DD    │ 55 55    │
│ (2 bytes)│(1 byte)│(2 bytes) │(2 bytes) │
└──────────┴───────┴──────────┴──────────┘
```

| Byte(s) | Value | Description |
|---|---|---|
| 0–1 | `0xAA 0xAA` | Report header |
| 2 | `0x00`/`0x01`/`0x02` | Target state (none/motion/micro-motion) |
| 3–4 | `u16 LE` | Distance in cm |
| 5–6 | `0x55 0x55` | Report footer |

### Command Frame (host → sensor / ACK)

```
┌──────────────┬────────┬──────────┬─────────┬──────────────┐
│ Header       │ Length │ Cmd Word │ Payload │ Footer       │
│ FD FC FB FA  │ LL LL  │ CC CC    │ ...     │ 04 03 02 01  │
│ (4 bytes)    │(2 bytes)│(2 bytes) │(N bytes)│ (4 bytes)    │
└──────────────┴────────┴──────────┴─────────┴──────────────┘
```

| Field | Size | Description |
|---|---|---|
| Header | 4 | `0xFD 0xFC 0xFB 0xFA` |
| Length | 2 | `u16 LE` — number of intra-frame bytes (cmd word + payload) |
| Cmd Word | 2 | `u16 LE` — command identifier |
| Payload | N | Command-specific data |
| Footer | 4 | `0x04 0x03 0x02 0x01` |

### Command Words

| Command | Word | Payload | Description |
|---|---|---|---|
| Enable Config | `0x00FF` | `01 00` | Enter configuration mode |
| End Config | `0x00FE` | _(none)_ | Exit configuration mode |
| Read Params | `0x0073` | _(none)_ | Read current parameters |
| Set Params | `0x0067` | 30 bytes | Write parameters |
| Read Firmware | `0x00A0` | _(none)_ | Read firmware version |
| Set Baud Rate | `0x00A1` | `u16 LE` index | Set UART baud rate |
| Factory Reset | `0x00A2` | _(none)_ | Factory reset |
| Restart | `0x00A3` | _(none)_ | Reboot module |
| Set Bluetooth | `0x00A4` | `01 00` / `00 00` | Enable/disable BT |
| Get MAC Address | `0x00A5` | `01 00` | Query BT MAC address |

### ACK Frame

ACK frames use the same structure as command frames. The ACK command word is
`original_cmd | 0x0100`. The first 2 bytes of the ACK payload are the status
word (`0x0000` = success), followed by any command-specific response data.

```
┌──────────────┬────────┬──────────┬────────┬──────────┬──────────────┐
│ Header       │ Length │ ACK Word │ Status │ Data     │ Footer       │
│ FD FC FB FA  │ LL LL  │ CC CC    │ SS SS  │ ...      │ 04 03 02 01  │
│ (4 bytes)    │(2 bytes)│(2 bytes) │(2 bytes)│(N bytes)│ (4 bytes)    │
└──────────────┴────────┴──────────┴────────┴──────────┴──────────────┘
```

| Field | Size | Description |
|---|---|---|
| Header | 4 | `0xFD 0xFC 0xFB 0xFA` |
| Length | 2 | `u16 LE` — number of intra-frame bytes (`ACK word + status + data`) |
| ACK Word | 2 | `u16 LE` — `original_cmd \| 0x0100` |
| Status | 2 | `u16 LE` — `0x0000` = success, non-zero = failure |
| Data | N | Command-specific response data (may be empty) |
| Footer | 4 | `0x04 0x03 0x02 0x01` |

### ACK Details Per Command

---

#### Enable Config — ACK `0x01FF`

Response data: 2 bytes protocol version + 2 bytes buffer size.

```
FD FC FB FA  08 00  FF 01  00 00  01 00  40 00  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰ver─╯ ╰buf─╯ ╰─ footer ─╯
```

| Data Byte(s) | Type | Description |
|---|---|---|
| 0–1 | `u16 LE` | Protocol version (`0x0001`) |
| 2–3 | `u16 LE` | Buffer size (`0x0040` = 64) |

---

#### End Config — ACK `0x01FE`

No response data. Status only.

```
FD FC FB FA  04 00  FE 01  00 00  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰─ footer ─╯
```

---

#### Read Params — ACK `0x0173`

Response data: configuration parameters followed by reserved bytes (intra-frame
length `0x0036` = 54 bytes).

```
FD FC FB FA  36 00  73 01  00 00  MM MM  mm mm  PP PP  pp pp  UU UU  00 00 ...  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰──── 10 bytes params ────╯ ╰─── reserved ──╯ ╰─footer─╯
```

| Data Byte(s) | Type | Description |
|---|---|---|
| 0–1 | `u16 LE` | `max_motion_cm` (30–717) |
| 2–3 | `u16 LE` | `min_motion_cm` (30–717) |
| 4–5 | `u16 LE` | `max_presence_cm` (30–425) |
| 6–7 | `u16 LE` | `min_presence_cm` (30–425) |
| 8–9 | `u16 LE` | `unoccupied_time_ds` (units of 100 ms) |
| 10+ | — | Reserved (zero-padded, unused) |

> **Note:** The driver reads only the first 10 bytes of the payload; the
> remaining reserved bytes are ignored.

---

#### Set Params — ACK `0x0167`

No response data. Status only.

```
FD FC FB FA  04 00  67 01  00 00  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰─ footer ─╯
```

---

#### Read Firmware — ACK `0x01A0`

Response data: 8 bytes of firmware version information.

```
FD FC FB FA  0C 00  A0 01  00 00  TT TT  VV VV  vv vv vv vv  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰type╯ ╰major╯ ╰── minor ──╯ ╰─footer─╯
```

| Data Byte(s) | Type | Description |
|---|---|---|
| 0–1 | `u16 LE` | Firmware type (`0x0001`) |
| 2–3 | `u16 LE` | Major version number |
| 4–7 | 4 bytes | Minor version number |

Example: `00 01 07 01 16 15 09 22` → type `0x0001`, version **V1.07.22091615**.

---

#### Set Baud Rate — ACK `0x01A1`

No response data. Status only.

```
FD FC FB FA  04 00  A1 01  00 00  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰─ footer ─╯
```

> **Note:** The configured baud rate is persisted across power cycles and takes
> effect after restarting the module. You must reconfigure your UART peripheral
> to match the new rate after the reboot.

---

#### Factory Reset — ACK `0x01A2`

No response data. Status only.

```
FD FC FB FA  04 00  A2 01  00 00  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰─ footer ─╯
```

> **Note:** Factory-reset settings take effect after rebooting the module.

---

#### Restart — ACK `0x01A3`

No response data. Status only. The module will automatically restart after
sending this ACK.

```
FD FC FB FA  04 00  A3 01  00 00  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰─ footer ─╯
```

---

#### Set Bluetooth — ACK `0x01A4`

No response data. Status only.

```
FD FC FB FA  04 00  A4 01  00 00  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰─ footer ─╯
```

> **Note:** Bluetooth is enabled by default. A reboot is required for changes
> to take effect.

---

#### Get MAC Address — ACK `0x01A5`

Response data: 6 bytes of Bluetooth MAC address.

```
FD FC FB FA  0A 00  A5 01  00 00  MM MM MM MM MM MM  04 03 02 01
╰─ header ─╯ ╰len╯ ╰─ack╯ ╰sts─╯ ╰── 6-byte MAC ──╯ ╰─ footer ─╯
```

| Data Byte(s) | Description |
|---|---|
| 0–5 | Bluetooth MAC address (6 bytes, big-endian byte order) |

Example: `8F 27 2E B8 0F 65` → MAC address `8F:27:2E:B8:0F:65`.
