# SDRCraft v0.3.0

Changes since v0.2.1:

- **Unified RF Panadapter & GPU Waterfall**: Synchronized FFT spectrum (Peak Hold, median noise floor, Band-Plan ribbons, visual passband filter bracket, click-to-tune, scroll-wheel step tuning) + GPU-textured waterfall with **Turbo**, **Viridis**, **Inferno**, and **SDR Classic** colormaps and live min/max dB controls.
- **Segmented VFO & Live S-Meter**: Interactive 10-digit monospace VFO readout (scroll/click any decade) + 20-segment S-Meter (`S1..S9+40`, dBFS, SNR).
- **Multi-Mode Pure-Rust DSP (`dsp.rs`)**: Added **WFM** (with 50/75 us de-emphasis), **NFM**, **AM** (DC-blocked), **USB**, **LSB**, and **CW** (BFO) demodulators, block RMS squelch, envelope-tracking AGC (`off`/`fast`/`medium`/`slow`), and a live PCM tap.
- **WAV & SigMF Recording (`recorder.rs`)**: One-click 16-bit PCM WAV and SigMF (`cf32_le` `.sigmf-meta` + `.sigmf-data`) snapshot capture (`sdr.record_snapshot`, `sdr.dsp_config`, 46 MCP tools total).
- **Craft App Standards Conformance**: Full 8-menu Craft bar + 10-item tabbed Help Center, global hotkeys (`Ctrl+Shift+P`, `F1`, `Ctrl+B`, `Ctrl+,`, `Ctrl+Q`), pinned upstream `craft-i18n` (`en`/`de`/`en-XA`/`ar-XB`), modular `<800`-line source layout, and **6/6 Craft Quality Gates** green (`90/90` workspace tests).

## Install

Download the per-user `sdrcraft-0.3.0-setup.exe` (no admin rights, adds a
Start Menu entry and an uninstaller), the portable zip, or the plain `.exe`
files below (`sdrcraft.exe`, `sdrcraft-mcp.exe`, `sdrcraft-rsp.exe`).
`SHA256SUMS.txt` lists the checksums. The exes are unsigned: Windows
SmartScreen may ask, choose "More info" then "Run anyway".
