---
name: sdrcraft-workflow
description: Operate SDRCraft receive-only SDR workstation: tune, scan bands, configure DSP/squelch/AGC, record WAV/SigMF, manage bookmarks, and decode Morse/RTTY/APRS.
---

# SDRCraft Workflow Skill

SDRCraft is a receive-only desktop radio workstation and MCP server. It never transmits.

## Core Everyday Flows

1. **Check receiver status & hardware**:
   - Call `sdr.status` for core liveness, `sdr.list_devices` to see active backend (Demo `MOCK-0001`, `rtl_tcp`, or RSP1B), and `sdr.device_status` for current frequency and gain.
2. **Tune & inspect spectrum**:
   - Call `sdr.set_frequency` (MHz), `sdr.set_gain` (`auto` or dB), or `sdr.tune_preset` (e.g. `BBC LW`).
   - Call `sdr.spectrum` for a 2048-pt Hamming-windowed FFT and `sdr.waterfall` for history.
3. **Configure multi-mode DSP & audio**:
   - Call `sdr.dsp_config` with `mode` (`wfm`, `nfm`, `am`, `usb`, `lsb`, `cw`), `squelch_db` (`-120..0`), and `agc` (`off`, `fast`, `medium`, `slow`).
   - Call `sdr.audio_start` / `sdr.audio_stop` / `sdr.audio_status` to control the `cpal` output relay.
4. **Scan bands & manage bookmarks**:
   - Call `sdr.scan` (`start_mhz`, `end_mhz`, `step_mhz`, max 100 steps) to find active carriers.
   - Call `sdr.bookmark_add`, `sdr.bookmarks_list`, and `sdr.bookmark_delete` to manage the persistent frequency memory bank.
5. **Record & replay**:
   - Call `sdr.record_snapshot` with `kind="wav"` (16-bit PCM audio) or `kind="sigmf"` (`cf32_le` IQ + `.sigmf-meta`).
   - Call `sdr.list_recordings` and `sdr.load_sigmf` to inspect saved IQ captures offline.
6. **Decoders**:
   - Call `sdr.decode_copy` (built-in practice tapes), `sdr.decode_text` (custom Morse/RTTY/APRS round-trip), or `sdr.decode_live` (Goertzel CW decoder over the live PCM tap).

## Safety & Rules
- Never attempt to decrypt encrypted services (police TETRA, pay TV, private meshes).
- Respect receive-only policy: there is no transmit tool.
- Local Ollama (`gemma4:12b`) is the default chat model.
