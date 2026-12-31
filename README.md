# SDRCraft

**Listen to the radio spectrum on your PC.** Spectrum and waterfall display, FM, AM, SSB and CW, for RTL-SDR sticks (through `rtl_tcp`) and the SDRplay RSP1B. Receive only. A demo mode works without a radio.

**[Download for Windows](https://github.com/sandraschi/sdrcraft/releases/latest)** (free, open source, no account; the `setup.exe` needs no admin rights)

![SDRCraft spectrum page at 101.5 MHz: signal meter, band buttons, spectrum with four peaks and a waterfall below](docs/screenshots/01_main.png)

*Demo mode, no radio attached.*

> **User Guide & Owner's Manual**: Start with the task-oriented [**User Guide**](docs/guide/index.md), or download the offline [**EPUB 3 e-book**](https://github.com/sandraschi/sdrcraft/releases/download/v0.3.2/sdrcraft-manual-v0.3.2.epub) (Apple Books, Kindle, Kobo, Calibre) or [**Print-Ready A5 PDF**](https://github.com/sandraschi/sdrcraft/releases/download/v0.3.2/sdrcraft-manual-v0.3.2.pdf) ([source files](docs/booklet/)).

Receive-only desktop radio workstation in pure Rust (`sdrcraft-core`, `sdrcraft-mcp`, `sdrcraft-app`). Replaces `rust-sdr-mcp` (which converted the Python `sdr-mcp` server). There is no path dependency on either source repo. The binary does not transmit.

## Feature Matrix

| Area | Status | Notes |
|---|---|---|
| Core command bus (`sdrcraft-core`) | Implemented | 49 `Command` variants, typed errors, zero panics (`#![forbid(unsafe_code)]`) |
| CLI + MCP stdio (`sdrcraft-mcp`) | Implemented | 55 MCP tools + `skill://` resources + `commands --json/--markdown` |
| Desktop UI (`sdrcraft-app`) | Implemented | Modular `eframe 0.37` app, Craft 8-menu bar, 11-item Help Center, 4 Radio Skins, `craft-i18n` (`en`/`de`) |
| Unified Panadapter + GPU Waterfall | Implemented | Segmented VFO, S-Meter (`S1..+40`), AF VU meter, bloom FFT, `1x-8x` zoom, dB colorbar, Peak Hold, Band-Plan, Memory Bank |
| Multi-Mode DSP (`dsp.rs` + `audio.rs`) | Implemented | Pure-Rust WFM (de-emphasis), NFM, AM (DC-blocked), USB, LSB, CW (BFO), Squelch, AGC, `cpal` audio relay |
| WAV & SigMF Recording (`recorder.rs`) | Implemented | 16-bit PCM WAV + SigMF (`cf32_le` `.sigmf-meta`/`.sigmf-data`) snapshots |
| `rtl_tcp` & RSP1B (`sdrcraft-rsp`) | Implemented | `RTL0` u8 IQ streaming (`:1234`) + SDRplay RSP1B 16-bit IQ helper (`:1235`, 1 kHz-2 GHz) |
| Seeded station DB + schedules | Implemented | 11 stations across LW/MW/SW/VHF/UHF |
| Radio Browser + Signal ID | Implemented | Online search + Signal Identification Wiki lookup |
| Morse / RTTY / APRS decoders | Partial | Real decoders on built-in practice tapes + custom text (`sdr.decode_text`); live PCM tap wired |
| GNU Radio demod sidecar client | Implemented | HTTP client for `/health`, `/status`, `/devices`, `/demod/start|stop` |
| `tokio-tungstenite` WebSocket stream | Implemented | Live JSON spectrum broadcast server (`ws.rs`) |
| Craft Quality Gates (`just gates`) | Implemented | `craft-gates.py` 6/6 passing (`text`, `assets`, `docs`, `layers`, `i18n`, `commands`) |
| Direct USB RTL-SDR (`rusb`) | Planned | Later phase |

## Layout

```text
sdrcraft/
├── Cargo.toml / Cargo.lock / justfile
├── docs/CONVERSION_DOSSIER.md           # 7-point forensic recon + 1:1 tool map
├── docs/CONVERSION_LOG.md               # append-only execution trail
├── docs/TRANSMIT_BOXES_AND_BEACONS.md   # larger TX boxes (docs only) + explorer PLB
├── docs/ANTENNAS.md                     # whip through rhombic, and why the first session is quiet
├── docs/POLICE_AND_TV.md                # scanner myth, TETRA, and why TV is a hump not a picture
├── docs/MORSE_TEXT_AND_HANDHELDS.md     # CW/RTTY, 1seg, PMR446, APRS and MeshCom
├── docs/SIGNAL_ATLAS.md                 # 10 kHz to 1.7 GHz field guide (modes, antennas, HW)
├── docs/TUNING_RANGE.md                 # why 0.5/24 MHz, Blog v4, Airspy HF+, SDRplay
├── docs/RSP1B.md                        # SDRplay RSP1B install, first hour, gain, notches
├── installer/installer.nsi              # current-user NSIS installer
└── crates/
    ├── sdrcraft-core/  # L1: bridge, llm (gemma4:12b), error, creds, import, decode, sdr, stations, online
    ├── sdrcraft-mcp/   # L2: clap CLI + MCP 2026-07-28 stdio loop
    └── sdrcraft-app/   # L3: eframe 0.37 window + --smoke + vault/registry
```

## Commands

```powershell
cargo run -p sdrcraft-mcp -- status          # liveness, JSON on stdout
cargo run -p sdrcraft-mcp -- commands --json # canonical 55-tool command catalog
cargo run -p sdrcraft-mcp -- mcp-stdio       # MCP server (pipe JSON-RPC)
cargo run -p sdrcraft-app -- --smoke         # headless state boot, exit 0
cargo run -p xtask -- ci                     # fmt, clippy, test, assets, layers, wasm, deny
just gates                                   # Craft quality gates (6/6)
just check; just test; just fmt-check        # dev gates
```

## Hardware & Buying Guide

Cheap USB sticks built on the **RTL2832U + R820T2** TV-tuner chip (8-bit ADC, ~2.4 MHz bandwidth) work for casual VHF/UHF (broadcast FM, airband, 1090 MHz ADS-B) but overload easily near strong local transmitters and stop at ~24 MHz. For wide coverage and real sensitivity:

| Receiver | Coverage | ADC / Bandwidth | Notes |
|---|---|---|---|
| **SDRplay RSP1B** *(Recommended)* | **1 kHz - 2 GHz** | **14-bit**, up to 10 MHz | Steel case, automatic preselection, MW/FM and DAB notches, 4.7 V Bias-T. Use RSP1B in this window starts `sdrcraft-rsp` on `127.0.0.1:1235`. SDRconnect supplies the DLL and service. Usage: [docs/RSP1B.md](docs/RSP1B.md). |
| **Airspy HF+ Discovery** | 9 kHz - 31 MHz & 60 - 260 MHz | High-DR HF + VHF | Benchmark HF (< 31 MHz) sensitivity and blocking resistance, open drivers. **No UHF** (no 70cm/446 MHz/1090 MHz ADS-B). |
| **RTL-SDR Blog v4** | 0.5 - 1766 MHz | 8-bit, ~2.4 MHz | Best budget stick: built-in HF direct sampling and Bias-T, still 8-bit dynamic range. |
| **Plain R820T2 stick** (e.g. Nooelec NESDR Nano 2 Plus) | ~25 - 1750 MHz | 8-bit, ~2.4 MHz | TV-tuner heritage: deaf below ~24 MHz without a 125 MHz upconverter (Ham It Up). |
| **HackRF One** | 1 MHz - 6 GHz | 8-bit, 20 MHz | Transceiver (TX-capable). High noise floor / poor weak-signal RX compared to RSP1B or Airspy; skip for RX-only listening. |

**Antennas & Setup**:
- **Windows RTL-SDR**: Install the WinUSB driver via Zadig and serve the stick with `rtl_tcp` on port `1234` (or use Demo Mode with no hardware connected).
- **RSP1B**: Install SDRconnect (DLL and API service), close it, then press Use RSP1B. Longwave needs a wire. Full procedure: [docs/RSP1B.md](docs/RSP1B.md).
- **Antennas**: Move any whip off the laptop onto a USB extension at a window. For VHF/UHF use a telescopic dipole or discone; for HF (< 24 MHz) use an outdoor/window long wire or a small indoor magnetic loop. See [docs/TUNING_RANGE.md](docs/TUNING_RANGE.md) and [docs/ANTENNAS.md](docs/ANTENNAS.md).

