# SDRCraft User Guide

Welcome to SDRCraft, a pure-Rust, receive-only desktop radio workstation. Watch live FFT spectra and GPU waterfalls, listen to FM, AM, SSB and CW with pure-Rust DSP, record WAV and SigMF IQ snapshots, and tune RTL-SDR (`rtl_tcp`) or SDRplay RSP1B hardware - or explore immediately in Demo Mode with no radio attached.

![SDRCraft spectrum and waterfall display at 101.5 MHz](../screenshots/01_main.png)

## Start here

1. [Getting started](getting-started.md): install SDRCraft, explore Demo Mode (`MOCK-0001`), plug in an RTL-SDR or RSP1B and tune your first local FM station.
2. [Panadapter, DSP demodulators and recording](panadapter-dsp-and-recording.md): VFO, S-Meter, waterfall colormaps, WFM/NFM/AM/USB/LSB/CW demodulators, squelch, AGC, WAV and SigMF IQ snapshots, and station/memory banks.

## Hardware, antennas and safety

3. [Receivers, RSP1B, below 24 MHz and antennas](hardware-and-antennas.md): RTL-SDR Blog v4, SDRplay RSP1B (`sdrcraft-rsp`), Airspy HF+, Ham It Up upconverters (+125 MHz) and practical antenna tips.
4. [Working headless, CLI, MCP, legality and shortcuts](working-headless-and-troubleshooting.md): `sdrcraft-mcp` CLI & 55-tool stdio server, receive-only legal boundaries, practice decoders and troubleshooting.

## About this guide

- Every chapter here focuses on practical listening tasks. Deep field guides stay in `docs/` (`SIGNAL_ATLAS.md`, `RSP1B.md`, `ANTENNAS.md`, `TUNING_RANGE.md`, `POLICE_AND_TV.md`, `MORSE_TEXT_AND_HANDHELDS.md`).
- The same chapters also build the offline PDF and EPUB 3 Owner's Manual in `docs/booklet/`.
