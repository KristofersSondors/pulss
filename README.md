# Pulss

> *Pulse* — a fast, minimal terminal dashboard for live CPU/RAM and open localhost dev ports, with 1-keystroke process kill.

![Pulss Demo](assets/demo.gif)

---

## Why

Every developer knows the pain of `EADDRINUSE: address already in use :::3000` and digging through `netstat -ano | findstr :3000` + `taskkill /PID ... /F`.

**Pulss** compiles down to a single **~670 KB native Rust binary** with zero runtime dependencies, inspecting the OS socket table directly (Win32 `GetExtendedTcpTable`, macOS `libproc`, Linux `/proc/net`) with no shell spawning.

---

## Features

- **Live CPU sparkline & RAM gauge** — rolling 60-second CPU history + memory bar
- **Open localhost & dev ports** — highlights common dev/database ports (`3000`, `5173`, `5432`, `6379`, `8000`, `8080`, etc.) with exact PID, process name, CPU %, RAM, and full command line
- **Instant search (`/`)** — filter by port number, PID, process name, or bind address in real time
- **1-keystroke kill (`k`)** — clean inline confirmation modal to terminate stuck servers safely
- **Dev-only mode (`d`)** — hide OS noise and focus strictly on dev/user ports
- **One-shot CLI flags** — scriptable `--list` and instant `--kill <PORT>` without opening the TUI

---

## Quick Start

### Download Binary (Windows)
Grab `pulss.exe` from the [Latest Release](https://github.com/KristofersSondors/pulss/releases/latest) and drop it anywhere on your `PATH`.

### Build from Source (Windows / macOS / Linux)
```bash
git clone https://github.com/KristofersSondors/pulss.git
cd pulss
cargo build --release
```

---

## Usage

```bash
# Launch the interactive TUI
pulss

# Open filtered to dev ports only
pulss --dev

# Jump straight to port 3000
pulss --port 3000

# Print listening ports once and exit
pulss --list

# Immediately kill whatever is holding port 3000
pulss --kill 3000
```

### Keybindings

| Key | Action |
| --- | --- |
| `↑` / `↓` or `j` | Select port |
| `/` | Filter by port, PID, or process name |
| `k` | Kill selected process (with confirmation) |
| `d` | Toggle **Dev Ports** vs **All Ports** |
| `s` | Cycle sort (`PORT` → `CPU` → `RAM` → `PID`) |
| `r` | Force refresh |
| `Esc` / `q` | Clear filter / quit |

---

## Built With

- **Rust** + [`ratatui`](https://ratatui.rs/) + [`crossterm`](https://github.com/crossterm-rs/crossterm)
- [`netstat2`](https://github.com/ohadravid/netstat2-rs) (native OS socket tables)
- [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo) (cross-platform CPU, RAM, and process management)
- [`clap`](https://github.com/clap-rs/clap) (CLI flags)

---

## License

MIT — built by [Kristofers Sondors](https://github.com/KristofersSondors).
