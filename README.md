# ledcube

## Server Architecture
```
             ┌─────────────┐                                               
tpm2.net ──► │tpmnet2socket├───────────┐                                   
             └─────────────┘           ▼           ┌──────────┐     
                                  unix-socket ───► │socket2tpm├───► /dev/..
             ┌─────────────┐           ▲           └──────────┘     (tpm2 device)      
  artnet ──► │artnet2socket├───────────┘                                   
             └─────────────┘                                               
```
*(Choose between running tpmnet2socket or artnet2socket depending on the input source.)*


## Server Setup
- Clone this repository into ~/ and build the project using **cargo**.
- Adjust paths in `./startup.sh` to match the user, tpm device and GPIO pin in `./fan_controller.py`.
- Run `./startup.sh` and add it to **crontab** to run on boot.

## Visualizer Setup

### Web based visualizer (virtualcube)
The web visualizer connects directly to a **tpm2.net** udp socket. No server is needed.
Build via `cargo build --release --bin virtualcube` and then run the binary with `./target/release/virtualcube --help`.

### Python based visualizer (Linux only)
The python visualizer connects to a unix socket, so run a `..2socket` server and then run the visualizer with `python3 references/socket2visualizer.py`.

## Input Sources Setup

The cube consists of **16 * 16 * 16 = 4096 RGB LEDS**, for a total of **12288** channels.

### Art-Net
The **4096 LEDS** are split onto **25 universes**, with **170 LEDs each**, the last universe having less. The universes have the ids **0-24**.

### TPM2Net
The **4096 LEDS** are split into **16 Blocks**, with **256 LEDs (768 channels)** each.

#### Jinx Example Configuration

**DeviceType**

`tpm2.net`

**Data**
| Channels | Chan/Block | Blocks |
| -------- | ---------- | ------ |
| 12288    | 768        | 16     |