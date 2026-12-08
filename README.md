# Pulss

> *Pulse* — an **812 KB native Rust desktop app** for live CPU/RAM monitoring and open localhost dev ports, with instant search and 1-click process kill.

![Pulss Demo](assets/demo.gif)

---

## Why

Every developer knows the pain of `EADDRINUSE: address already in use :::3000` and digging through `netstat -ano | findstr :3000` + `taskkill /PID ... /F`.

**Pulss** compiles down to a single **~812 KB native Rust desktop binary** (`tao` + `wry` WebView2 — zero Electron, zero Node.js, zero background server). It reads the OS socket table directly (Win32 `GetExtendedTcpTable`, macOS `libproc`, Linux `/proc/net`) with no shell spawning.

---

## Features

- **Native dark-mode desktop dashboard** — double-click `pulss.exe` to open a fast, minimal window with zero console flash
- **Live CPU sparkline & RAM gauge** — smooth 60-second SVG sparkline + memory bar updating every second
- **Open localhost & dev ports** — highlights common dev/database ports (`3000`, `5173`, `5432`, `6379`, `8000`, `8080`, etc.) with exact PID, process name, CPU %, RAM, and full command line
- **Instant search (`/`) & Dev/All toggle** — filter by port, PID, process name, or hide OS noise in one click
- **1-click Kill (with inline confirm)** — click **Kill** → **Confirm?** to terminate stuck dev servers cleanly
- **One-shot CLI flags** — still supports `--list`, `--dev`, and `--kill <PORT>` from any terminal

---

## Quick Start

### Download Binary (Windows)
Grab `pulss.exe` from the [Latest Release](https://github.com/KristofersSondors/pulss/releases/latest) and double-click it.

### Build from Source (Windows / macOS / Linux)
```bash
git clone https://github.com/KristofersSondors/pulss.git
cd pulss
cargo build --release
```

---

## CLI Usage

```bash
# Launch the native desktop app
pulss

# Print listening ports once and exit
pulss --list --dev

# Immediately kill whatever is holding port 3000
pulss --kill 3000
```

---

## Built With

- **Rust** + [`tao`](https://github.com/tauri-apps/tao) + [`wry`](https://github.com/tauri-apps/wry) (native OS window & WebView2)
- [`netstat2`](https://github.com/ohadravid/netstat2-rs) (native OS socket tables)
- [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo) (cross-platform CPU, RAM, and process management)
- [`clap`](https://github.com/clap-rs/clap) + [`serde`](https://serde.rs/)

---

## License

MIT — built by [Kristofers Sondors](https://github.com/KristofersSondors).
