# SDRCraft - Product Requirements Document (PRD)

> **Disclaimer:** SDRCraft is a receive-only radio workstation for lawful monitoring of broadcast, amateur, aviation, maritime, ISM, and utility signals. It is not for piracy, DRM breaking, decrypting encrypted services (such as police TETRA, pay TV, or private encrypted meshes), or metadata from grey sources. No transmit path exists in this binary.

**Last Updated:** 2026-12-15
**Current Version:** `v0.3.0` (`main`)

---

## Part 1 - Product Overview (Human)

### What SDRCraft Is
SDRCraft is a pure-Rust, receive-only desktop Software Defined Radio (SDR) workstation and MCP server (`sdrcraft-core`, `sdrcraft-mcp`, `sdrcraft-app`, `sdrcraft-rsp`). It replaces `rust-sdr-mcp` and Python `sdr-mcp` with a single zero-unsafe, zero-panic native binary that works out of the box in Demo Mode and connects live to `rtl_tcp` (RTL-SDR) or `sdrcraft-rsp` (SDRplay RSP1B).

### Who It Is For
- Radio hobbyists and licensed amateurs who want a fast, clean desktop panadapter + multi-mode demodulator without heavy dependencies.
- Developers and AI agents controlling a receiver, scanning bands, recording WAV/SigMF captures, or decoding Morse/RTTY/APRS over CLI JSON or MCP stdio.

### Core User Value
- **Immediate Demo Mode**: Works with zero hardware connected so new users can explore the panadapter, waterfall, VFO, S-Meter, audio relay, and decoders on first launch.
- **Real Wideband Hardware**: Supports RTL-SDR (`rtl_tcp` on port 1234, 0.5-1766 MHz on Blog v4) and SDRplay RSP1B (`sdrcraft-rsp` on port 1235, 1 kHz-2 GHz, 14-bit ADC, MW/FM & DAB notches, Bias-T).
- **Modern RF Workstation UX**: Unified FFT spectrum + GPU-textured waterfall (`Turbo`/`Viridis`/`Inferno`/`SDR Classic`), 10-digit interactive VFO, S-Meter, Audio VU Meter, Band-Plan ribbons, persistent Memory Bank, and one-click WAV/SigMF recording.

---

## Part 2 - Engineering & Acceptance Specification

| Area | Status (2026-12-15) | Acceptance Criteria |
|---|---|---|
| L1 Core (`sdrcraft-core`) | Implemented | `#![forbid(unsafe_code)]`, zero-panic clippy denies, typed `DeviceError`, 73+ unit tests |
| L2 CLI + MCP (`sdrcraft-mcp`) | Implemented | JSON stdout CLI, `commands --json/--markdown`, MCP `2026-07-28` stdio, 50+ tools, `skill://` resources |
| L3 Desktop UI (`sdrcraft-app`) | Implemented | `eframe 0.37`, Craft 8-menu bar, 10/11-item Help Center, `craft-i18n` (`en`/`de`/`en-XA`/`ar-XB`), kittest snapshots |
| Panadapter & Waterfall | Implemented | Synchronized FFT + 256x200 GPU waterfall, click/wheel tune, Peak Hold, Band-Plan, VFO, S-Meter, VU Meter |
| Multi-Mode DSP & Recording | Implemented | WFM (de-emphasis), NFM, AM (DC-blocked), USB, LSB, CW (BFO), Squelch, AGC, WAV + SigMF (`cf32_le`) |
| Decoders | Partial | Practice-tape Morse/RTTY/APRS + live Goertzel CW from PCM tap; live RTTY/APRS pending |
| Craft Quality Gates | Implemented | `craft-gates.py all` 6/6 green (`text`, `assets`, `docs`, `layers`, `i18n`, `commands`) |
| Direct USB RTL-SDR (`rusb`) | Planned | Future phase without `rtl_tcp` |
