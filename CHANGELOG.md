# CHANGELOG - sdrcraft

## Unreleased

- **No crash without a sound device**: on a computer without one, asking for the audio status from more than one thread could end the program.
- **Saved zoom**: with a zoom other than 100%, the first frame was laid out for a window of up to 16667 points in both directions, on whatever page was open last. In a related app this ended the program at every start. The zoom is now set once the window has a size.

## v0.3.2 - 2026-12-24 - Demo Mode, dBFS and RSP1B packaging fixes

- **Demo Mode works with port 1234 in use**: SDRCraft took any program listening on port 1234 for a radio (LM Studio uses the same port) and then showed an empty spectrum. It now checks for the `RTL0` greeting a real `rtl_tcp` server sends.
- **Demo / hardware switch**: "Use Demo Mode", "Try Hardware" and `SDR_MCP_MOCK` now apply to the spectrum, scanner and audio as well as the label.
- **Correct dBFS**: Spectrum levels read 61 dB too high, which filled the display and pinned the S-Meter. A full-scale tone now reads 0 dBFS; `sdr.spectrum` and scan results change by the same amount.
- **Narrow signals stay visible**: The trace and the waterfall draw the strongest value per pixel instead of every fourth or eighth one.
- **RSP1B helper included**: The setup and the portable zip contain `sdrcraft-rsp.exe`, and the setup asks you to close a running SDRCraft first.
- **Errors are shown**: A failed spectrum request appears in the status line instead of nothing.

## v0.3.1 - 2026-12-24 - Live CW Decode, SigMF Replay, RSP1B Hardware Controls, Bookmarks, Skins & Bundled Skills

- **Live Off-Air Morse (CW) Decoder**: Added `decode_morse_pcm` (10 ms sliding Goertzel tone-energy detector + adaptive threshold over the live PCM tap) and `sdr.decode_live`, plus a **Decode Live CW** button on the Listen page.
- **SigMF Recordings Browser & Replay**: Added `sdr.list_recordings` and `sdr.load_sigmf` with a **Recordings** browser below the Panadapter and one-click **Load in Panadapter** for `.sigmf-meta` captures.
- **RSP1B Hardware Wire Controls**: Wired `CMD_BW` (`4`), `CMD_RF_NOTCH` (`5`), `CMD_DAB_NOTCH` (`6`), and `CMD_BIAS_T` (`7`) over `rsp_tcp` port `1235` into `sdrcraft-rsp` using verified SDRplay API v3 update flags (`sdr.rsp_controls`), surfaced in the Panadapter strip when RSP1B is active.
- **Frequency Memory Bank & CSV Export**: Added persistent `bookmarks.json` (`sdr.bookmarks_list`, `sdr.bookmark_add`, `sdr.bookmark_delete`, `sdr.bookmarks_export`), spectrum frequency-axis bookmark flags, one-click tune + mode recall, and RFC-4180 CSV export.
- **Panadapter Visuals, Skins & Onboarding**: Added bloom/glow FFT trace + two-tier gradient fill, synchronized `1x`/`2x`/`4x`/`8x` span zoom, vertical waterfall dB colorbar legend, analog-style S-Meter scale ticks (`S1..+40`), live Audio **AF VU** meter + software volume/mute, Smart Band Scanner presets + clickable peaks, 4 selectable Radio Skins (**Obsidian Cyan**, **Amber Rig**, **Phosphor Night**, **Crisp Light**), and a dismissible Welcome onboarding card.
- **Craft README Stack & Bundled Skills**: Added `docs/PRD.md`, `llms.txt`, `INSTALL.md`, `docs/TROUBLESHOOTING.md`, bundled `skills/sdrcraft-workflow/SKILL.md` + `skills/sdrcraft-hardware/SKILL.md` served via MCP `resources/list` + `resources/read` (`skill://`) and `sdr.skill_read` (55 MCP tools total), Help Center **Bundled Skills** tab, `Ctrl+J` Chat hotkey, and skill-grounded Chat preprompt.
- **MCP protocol negotiation**: `initialize` answers with the client's protocol version instead of always `2026-07-28`, so older MCP clients connect.
- **Security**: `serde_json` updated to 1.0.157 (RUSTSEC-2026-0649, -0650, -0659).
- **Verification**: `scripts/craft-floor.ps1` ok, `cargo run -p xtask -- ci` green (fmt, clippy, tests, assets, layers, wasm, deny), `95/95` workspace tests passing.

## v0.3.0 - 2026-12-15 - Craft Standards Conformance, Unified Panadapter UI, and Multi-Mode DSP

- **Craft Standards & Modular Architecture (Phase A)**:
  - Split the 2,907-line `app.rs` monolith into modular sub-files (`mod`, `theme`, `jobs`, `menu`, `help_center`, `panadapter`, `pages_rf`, `pages_library`, `pages_aux`), all under 800 lines.
  - Wired the full 8-menu Craft Bookend bar (`File`, `Edit`, `View`, `Tuner`, `Demod`, `Commands`, `Window`, `Help`), 10-item Help Suite + tabbed Help Center modal parsed from embedded `HELP.md`, fuzzy Command Palette (`Ctrl+Shift+P`), filterable Keyboard Shortcuts (`F1`), and collapsible sidebar (`Ctrl+B`).
  - Migrated UI chrome to pinned upstream `craft-i18n` (`en`, `de`, `en-XA`, `ar-XB` catalogs + `docs/i18n.md`).
  - Added `sdrcraft-mcp commands --json/--markdown`, `docs/commands.md`, `craft-gates.toml`, and `just gates` (6/6 Craft quality gates green).
- **Unified RF Panadapter UI (Phase B)**:
  - Combined live FFT spectrum (with Peak Hold, median noise floor, Band-Plan ribbons, visual passband filter bracket, hover crosshair, click-to-tune, and scroll-wheel step tuning) with a GPU-textured 256x200 waterfall (`Turbo`, `Viridis`, `Inferno`, `SDR Classic` colormaps, live min/max dB range + Auto dB).
  - Added a 10-digit interactive segmented VFO readout and a 20-segment live S-Meter (`S1..S9+40`, dBFS, SNR).
- **Multi-Mode DSP & Recording (Phase C)**:
  - Added `sdrcraft-core/src/dsp.rs`: pure-Rust **WFM** (50/75 us de-emphasis), **NFM**, **AM** (DC-blocked), **USB**, **LSB**, and **CW** (700 Hz BFO) demodulators, block RMS squelch, envelope-tracking AGC (`off`/`fast`/`medium`/`slow`), and a bounded live PCM tap.
  - Added `sdrcraft-core/src/recorder.rs`: 16-bit PCM WAV and SigMF (`cf32_le` `.sigmf-data` + `.sigmf-meta`) snapshot recording.
  - Added `sdr.dsp_config` and `sdr.record_snapshot` (46 MCP tools total) and wired Mode/SQL/AGC/Rec WAV/Rec SigMF controls into the Panadapter bar.
- **Verification**: `cargo clippy --workspace --all-targets -- -D warnings` clean, `90/90` workspace tests passing (`sdrcraft-core`: 70, `sdrcraft-mcp`: 7, `sdrcraft-app`: 12, `sdrcraft-rsp`: 1), `craft-gates.py` 6/6 passing.

## 0.2.1 - 2026-12-08

Changes since v0.2.0 (commit subjects, newest first):

- Maintenance release: rebuilt from current main with refreshed screenshots and the owner's manual (PDF + EPUB). No functional changes since v0.2.0.

## v0.2.0 - 2026-12-03 - Live rtl_tcp audio relay, spectrum UX, DecodeText, and RSP1B/Signal Atlas docs

- **Live `rtl_tcp` Audio Relay**: Added `rtl_tcp::open_sync_stream` and wired live `rtl_tcp` IQ streaming into `audio.rs` (`cpal` FM/AM demodulator + bounded PCM queue) with `MockIq` fallback.
- **Spectrum & UI**: Added dB gridlines, area fill, interactive hover crosshair, `Live Sweep`, Quick Tune band buttons, auto-boot Demo Mode + top-bar controls, and 2-column Tools grid.
- **Decoders & MCP**: Added `Command::DecodeText` / `sdr.decode_text` (44 MCP tools total) and updated MCP protocol version to `2026-07-28`.
- **Docs**: Added `docs/SIGNAL_ATLAS.md`, `docs/RSP1B.md`, and Hardware & Buying Guide across `README.md`, `HELP.md`, and in-app Help.
- **Security & Build**: Resolved `RUSTSEC-2026-0459`/`0385`/`0592`, cleaned unused workspace deps (`image`, `rusqlite`, `uuid`), added `[lints] workspace = true` to `xtask`, and fixed PS 5.1 module loading in `scripts/craft-common.ps1`.
- **Verification**: `cargo xtask ci` green (all 7 steps, `74/74` workspace tests).

## v0.1.0 - 2026-11-21 - Initial SDRCraft release (Phase 3 hardware & DSP)

- **Workspace**: Vendored from `rust-sdr-mcp` as `sdrcraft-core` (L1), `sdrcraft-mcp` (L2 CLI + MCP stdio), and `sdrcraft-app` (L3 `eframe 0.37` desktop UI). Receive-only by construction (no `Tx` command).
- **Phase 3 DSP & Hardware**:
  - `rustfft` 2048-pt Hamming-windowed spectrum in `sdr.rs`.
  - `rtl_tcp` IQ-over-TCP client (`RTL0` header, big-endian tuning commands, u8 IQ decode) in `rtl_tcp.rs`, wired into `spectrum_get` and `device_scan`.
  - `tokio-tungstenite` WebSocket spectrum broadcaster in `ws.rs`.
  - `cpal` FM/AM audio relay with polar-discriminator FM and envelope AM demodulators in `audio.rs`, plus `sdr.audio_start` and `sdr.audio_stop` (43 MCP tools total).
- **Decoders & Docs**:
  - Added `decode.rs` practice-tape decoders (Morse, RTTY, AX.25 APRS, `live: false`) and `sdr.decode_copy`.
  - Lowered Blog v4 direct-sampling floor to `0.5 MHz` with Ham It Up 125 MHz shift guidance.
  - Added `docs/ANTENNAS.md`, `docs/MORSE_TEXT_AND_HANDHELDS.md`, `docs/POLICE_AND_TV.md`, `docs/TUNING_RANGE.md`, and `ATTRIBUTION.md` asset tracking.
- **Release & CI**:
  - Updated `installer/craft-installer.nsi` + `installer/installer.nsi` for `sdrcraft.exe` / `sdrcraft-mcp.exe`.
  - Configured `.cargo/config.toml` (`WGPU_BACKEND=vulkan`) so `egui_kittest` snapshots pass on Windows.
  - Gates: `cargo xtask ci` green, `73/73` workspace tests passing (`60` core, `7` mcp, `6` app).

---

### Prior vendored history (`rust-sdr-mcp`)
- 2026-10-18 Phase 0/1: `New-RustArtcraftRepo.ps1 -Domain sdr` scaffold + `Command::dispatch` + MCP stdio.
- 2026-10-18 Phase 2: `import.rs`, `stations.rs` (11 seeded stations), `online.rs` (Radio Browser + SigID Wiki), `sdr.rs` (MockIq, Waterfall, GNU Radio sidecar client).
- 2026-10-18 Phase 3 (L2): CLI + dual-aliased MCP server (`sdr.*` + legacy portmanteau aliases).
- 2026-10-18 Phase 4 (L3): 12-page `egui 0.37` desktop app + vault/registry + 3 kittest goldens.
