# Installing SDRCraft

SDRCraft runs on Windows 10/11 (x64) with zero admin rights required. You can run it immediately in **Demo Mode** without any SDR hardware, or connect an RTL-SDR dongle or SDRplay RSP1B.

## 1. Install the Application

### Option A: Per-User Windows Installer (Recommended)
1. Download `sdrcraft-<version>-setup.exe` from the [GitHub Releases](https://github.com/sandraschi/sdrcraft/releases) page.
2. Verify its SHA-256 checksum against `SHA256SUMS.txt`.
3. Run the installer (installs to `%LOCALAPPDATA%\Programs\SDRCraft` and adds a Start Menu entry; no UAC prompt).
4. If Windows SmartScreen appears (unsigned community build), click **More info** then **Run anyway**.

### Option B: Portable Zip or Plain Binaries
Download `sdrcraft-<version>-windows-x64-portable.zip` (or the individual `sdrcraft.exe`, `sdrcraft-mcp.exe`, and `sdrcraft-rsp.exe` files), extract to any folder, and run `sdrcraft.exe`.

### Verify the Install
```powershell
.\sdrcraft.exe --smoke
.\sdrcraft-mcp.exe status
```
Both commands print JSON with `"success": true`.

## 2. Optional: RTL-SDR USB Stick (`rtl_tcp` on port 1234)
1. Plug in your RTL-SDR stick (RTL-SDR Blog v4 recommended; plain R820T2 sticks work above ~25 MHz).
2. Install the **WinUSB** driver for `Bulk-In, Interface (Interface 0)` using [Zadig](https://zadig.akeo.ie/).
3. Start `rtl_tcp.exe -a 127.0.0.1 -p 1234` from an RTL-SDR release bundle.
4. In SDRCraft, click **Try Hardware** in the top bar (or `Tuner -> Try Hardware (rtl_tcp)`).

## 3. Optional: SDRplay RSP1B (`sdrcraft-rsp` on port 1235)
1. Install **SDRconnect** from `sdrplay.com` before plugging in the RSP1B (this installs the SDRplay API v3 service and `sdrplay_api.dll`).
2. Close SDRconnect (only one program can own the radio at a time).
3. In SDRCraft, click **Use RSP1B** (or `Tuner -> Use RSP1B (sdrcraft-rsp)`). SDRCraft launches `sdrcraft-rsp.exe` automatically on `127.0.0.1:1235`.
4. Full tuning and notch guide: [docs/RSP1B.md](docs/RSP1B.md).

## 4. Build From Source
Requires Rust 1.85+ (`rustup`):
```powershell
cargo build --release --workspace
cargo test --workspace
just gates
```
