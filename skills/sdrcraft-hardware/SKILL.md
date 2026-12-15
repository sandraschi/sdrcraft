---
name: sdrcraft-hardware
description: Configure RTL-SDR (rtl_tcp) and SDRplay RSP1B (sdrcraft-rsp) hardware, notches, Bias-T safety, tuning ranges, and antennas in SDRCraft.
---

# SDRCraft Hardware & Antenna Skill

## Supported Receivers

- **SDRplay RSP1B (Recommended, 1 kHz - 2 GHz, 14-bit ADC)**:
  - Requires SDRconnect installed once on Windows (supplies `sdrplay_api.dll` and API service). Close SDRconnect before connecting from SDRCraft.
  - Served locally by `sdrcraft-rsp` on `127.0.0.1:1235` (16-bit IQ at 2 MSPS).
  - Use `sdr.rsp_controls` to toggle `rf_notch` (MW/FM broadcast notch), `dab_notch`, `bias_t` (4.7 V - keep `false` unless an active antenna/LNA explicitly requires power), and `bandwidth_khz` (`200`, `300`, `600`, `1536`, `5000`, `6000`, `7000`, `8000`).
- **RTL-SDR Blog v4 (0.5 - 1766 MHz, 8-bit ADC)**:
  - Install WinUSB via Zadig and run `rtl_tcp -a 127.0.0.1 -p 1234`.
  - Built-in HF direct sampling works below 24 MHz.
- **Plain R820T2 USB stick (25 - 1750 MHz, 8-bit ADC)**:
  - Deaf below ~24 MHz without a +125 MHz upconverter (Ham It Up).
- **Demo Mode (`MOCK-0001`)**:
  - Toggle via `sdr.mock_mode` (`enabled=true|false`). Use Demo Mode when no dongle is attached.

## First-Hour Antenna Rules
- Move the stick away from the laptop on a USB extension cable near a window before blaming the hardware.
- VHF/UHF (FM, Airband, 2m, PMR446, ADS-B): telescopic dipole or outdoor discone.
- HF / MW / LW (< 30 MHz): outdoor long wire or indoor magnetic loop (stock whip will not hear longwave 198 kHz).
