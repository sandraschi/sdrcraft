# Getting started

This chapter takes you from installing SDRCraft to tuning your first broadcast FM station - with or without a radio plugged in.

## Install SDRCraft

- **Windows installer (recommended)**: download and run the per-user `setup.exe` from GitHub Releases (no administrator rights needed).
- **From source**: launch with `.\start.ps1` (or `cargo run -p sdrcraft-app -- --smoke` for a headless boot check).

## First 5 minutes (Demo Mode or real stick)

1. **Start SDRCraft**: with no radio attached, SDRCraft opens in **Demo Mode (`MOCK-0001`)** drawing a live synthetic spectrum and waterfall so you can learn the controls immediately.
2. **Connect an RTL-SDR stick**: install the WinUSB driver via Zadig on Windows, move the stick onto a USB extension cable near a window (away from laptop electrical noise), and start `rtl_tcp` on port `1234`.
3. **Or connect an SDRplay RSP1B**: install SDRconnect (which supplies the API service and DLL), **close SDRconnect**, and press **Use RSP1B** in SDRCraft (`sdrcraft-rsp` streams 16-bit IQ on `127.0.0.1:1235`).
4. **Tune a local FM station**: set the VFO to a strong broadcast station between `88` and `108 MHz`, select `WFM`, and press **Tune**.
5. **Explore stations**: pick from the 11 seeded stations across LW/MW/SW/VHF/UHF or search internet streams via Radio Browser (`radio-browser.info`).
