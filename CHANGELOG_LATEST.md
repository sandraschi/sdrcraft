# v0.2.0 - 2026-12-03

- **Live `rtl_tcp` Audio Relay (`cpal`)**: Added `rtl_tcp::open_sync_stream` and wired live u8 IQ streaming from `rtl_tcp` into the `cpal` FM/AM audio relay via a non-blocking producer thread + bounded PCM channel (with clean `MockIq` fallback in Demo/Auto mode).
- **Spectrum & Waterfall UX**: Added `-20` to `-100 dB` gridlines, center-frequency axis, translucent area fill, interactive hover crosshair (offset kHz + dB), `Live Sweep` (~4 Hz auto-refresh), and Quick Tune band bookmarks.
- **Interactive Practice Modem**: Added `Command::DecodeText` (`sdr.decode_text`, 44 MCP tools total) to encode and decode custom Morse, RTTY, and AX.25 APRS text from the Listen page, CLI, and MCP.
- **Hardware & Signal Guides**: Added `docs/SIGNAL_ATLAS.md`, `docs/RSP1B.md`, and Hardware & Buying Guide sections in `README.md`, `HELP.md`, and in-app Help.
- **Protocol, Security & Hygiene**: Updated MCP protocol version to `2026-07-28`, resolved `RUSTSEC-2026-0459`/`0385`/`0592`, fixed PowerShell 5.1 module loading in `scripts/craft-common.ps1`, removed unused workspace deps, and inherited workspace lints in `xtask`.
- **Verification**: `cargo xtask ci` green across all 7 steps (`fmt`, `clippy -D warnings`, `74/74` tests, `assets`, `layers`, `wasm`, `deny`).
