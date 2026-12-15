# SDRCraft Tiered Upgrade Plan (v0.3.0)

**Created:** 2026-12-15
**Status:** Phases A, B, and C implemented and verified for `v0.3.0` (`2026-12-15`, 90/90 workspace tests, 6/6 Craft quality gates).
**Baseline:** `v0.2.1` (`c80780d`), pure Rust (`sdrcraft-core`, `sdrcraft-mcp`, `sdrcraft-app`, `xtask`), receive-only by construction (`#![forbid(unsafe_code)]`, zero panics).
**Goal:** Bring `sdrcraft` to 100% Storytold Craft App Standards conformance, transform the desktop UI into a modern RF workstation, and add real multi-mode DSP, live-air decoding, and IQ/audio recording.

---

## Phase A - Craft App Standards Conformance & Modular Architecture

**Target:** All `craft-gates.py` checks green (`fmt`, `clippy`, `lints`, `layers`, `size`, `commands`, `i18n`, `docs`, `text`, `assets`, `tests`, `version`) and full compliance with `CRAFT_MENU_BAR_STANDARD.md` and `CRAFT_I18N_STANDARD.md`.

### A1. Immediate Gate Remediation (`text`, `assets`, `commands`)
- Strip non-ASCII em dashes (`U+2014`) and en dashes (`U+2013`) from `docs/CONVERSION_DOSSIER.md`, `docs/CONVERSION_LOG.md`, `docs/UI_PARITY.md`, and UI literals in `sdrcraft-app`.
- Add `assets/MANIFEST.txt` to `ATTRIBUTION.md`.
- Add `sdrcraft-mcp commands --json` subcommand outputting the canonical command registry (`id`, `group`, `description`, `cli`, `mcp`).
- Generate `docs/commands.md` from the registry and add `craft-gates.toml` + `just gates` recipe in `justfile`.
- Align `HELP.md` headings with the exact seven Help Center tabs (`## Get Started`, `## Functions`, `## Usage (GUI, CLI & MCP)`, `## Tips & Tricks`, `## Common Pitfalls & Safety`, `## Planned Extensions`, `## Other Crafts`) while preserving every existing domain section.

### A2. Modular Split of Oversized Source Files (< 800 lines per file)
- Split `crates/sdrcraft-app/src/app.rs` (2,907 lines) into `crates/sdrcraft-app/src/app/`:
  - `mod.rs` (state struct, `eframe::App` shell, top bar, sidebar, dispatch wiring)
  - `menu.rs` (full Craft 8-menu Bookend hierarchy + hotkeys)
  - `help_center.rs` (tabbed Help Center modal parsed from embedded `HELP.md` + `Project Files & Docs`)
  - `overlays.rs` (Command Palette, Keyboard Shortcuts with filter, Licenses & Notices, About SDRCraft)
  - `pages_rf.rs` (Listen, Spectrum, Waterfall)
  - `pages_library.rs` (Stations, Tools, Status)
  - `pages_aux.rs` (App Hub, AI Command, Settings, Logs, Raw JSON)
- Split `crates/sdrcraft-mcp/src/main.rs` (1,145 lines) into `main.rs` + `mcp.rs` + `cli.rs`.
- Split `crates/sdrcraft-core/src/lib.rs` (879 lines) into `lib.rs` + `commands.rs` + `dispatch.rs` (or keep `lib.rs` < 800 lines).

### A3. Craft Menu Bar & 10-Item Help Suite
- Implement the full `CRAFT_MENU_BAR_STANDARD.md` top bar:
  - **Front Bookend**: `File` (Status, Export Snapshot, Preferences, Quit `Ctrl+Q`), `Edit` (Copy Tuned Frequency, Copy JSON Output, Preferences `Ctrl+,`), `View` (Show Sidebar `Ctrl+B`, Status Bar position `Bottom/Top/Off`, Interface Theme `Dark/Light`, Language picker, direct page jumps).
  - **Domain Middle Menus**: `Tuner` (Tune, Scan Hardware, Use RSP1B, Use Demo Mode, Quick Bands), `Demod` (Start/Stop Audio, Mode FM/AM, Live Sweep), `Commands` (Command Palette `Ctrl+Shift+P`, Refresh Status, Decode Practice Tape).
  - **Tail Bookend**: `Window` (Reset Layout, all panels/pages reachable via menu), `Help` (10 mandatory items: Command Palette, Keyboard Shortcuts `F1`, Getting Started, Usage (GUI, CLI & MCP), Tips & Tricks, Common Pitfalls & Safety, Planned Extensions, Project Files & Docs, Licenses & Notices, About SDRCraft).

### A4. Upstream `craft-i18n` Migration
- Add pinned `craft-i18n` (`rev = "249a41bd9306a1b34330ac94e596a1a8b881378a"`) to `[workspace.dependencies]` and `crates/sdrcraft-app/build.rs`.
- Create `i18n/en.tsv`, `i18n/de.tsv`, `i18n/en-XA.tsv`, `i18n/ar-XB.tsv` using stable `@id` keys (`ui.*`, `menu.*`, `dialog.*`, `help.*`, `cmd.*`) and `docs/i18n.md`.
- Replace the ad-hoc `lang_de: bool` flag with `craft-i18n` runtime lookup + `tl!`/`tlf!` helpers.
- Verify zero unextracted UI literals via `craft-gates.py i18n`.

### A5. Phase A Verification Gate
- `cargo run -p xtask -- ci` passes (fmt, clippy, workspace tests, assets, layers, wasm, deny).
- `uv run python mcp-central-docs/scripts/craft-gates.py all --app-root .` passes (`0` failures).
- Update `mcp-central-docs/projects/sdrcraft/README.md` to current state.

---

## Phase B - Beautiful RF Workstation UI (Panadapter, VFO & S-Meter)

**Target:** Transform the visual experience into a crisp, high-density SDR receiver comparable to SDR++ / SDRconnect while staying 100% pure-Rust `egui 0.37`.

### B1. Unified Panadapter View (Default Landing Page)
- Combine **Spectrum** (top ~45%) and **Waterfall** (bottom ~55%) into a single synchronized RF Panadapter view with shared frequency axis.
- Upgrade Waterfall rendering from per-row rectangles to a GPU-backed `egui::TextureHandle` (`ColorImage` ring buffer, 256+ history rows, 60 FPS smooth scrolling).
- Add scientific colormaps: **Viridis**, **Turbo**, **Inferno**, **SDR Classic (Navy-Cyan-Yellow-Red)**, plus min/max dBFS floor/ceiling sliders and auto-range button.
- Add **Peak Hold** trace (decaying max-hold envelope) and noise-floor indicator on the FFT spectrum.

### B2. Direct RF Manipulation
- **Click-to-tune** anywhere on the spectrum or waterfall.
- **Scroll-wheel fine tuning** with selectable step size (`100 Hz`, `1 kHz`, `5 kHz`, `12.5 kHz`, `25 kHz`, `100 kHz`).
- **Visual Passband Filter Overlay**: translucent shaded bandwidth bracket around the tuned carrier matching the active demodulator width (e.g., 150 kHz WFM, 12.5 kHz NFM, 10 kHz AM, 2.7 kHz SSB, 500 Hz CW), with draggable filter edges.
- **Band-Plan & Station Flags**: frequency-axis markers for Broadcast FM, Airband (118-137 MHz), 2m Ham, PMR446, 40m/20m HF, and saved stations from the station database.

### B3. Classic VFO Readout, S-Meter & Layout Polish
- Large monospace segmented **VFO frequency readout** (`099.900.000 MHz`) with per-digit scroll/click increment & decrement.
- Live **S-Meter** (`S1..S9+40 dB`, numeric dBFS, estimated SNR) and live audio output VU meter.
- Collapsible sidebar (`Ctrl+B`) so the panadapter can occupy 85%+ of the viewport.
- Refresh `docs/screenshots/01_main.png` and kittest golden snapshots.

---

## Phase C - Powerful DSP, Multi-Mode Demodulation & Hardware Features

**Target:** Move beyond basic FM/AM into full HF/VHF/UHF listening, live-air decoding, and IQ/audio recording.

### C1. Multi-Mode Demodulator Suite (`sdrcraft-core/src/audio.rs`)
- **WFM**: Broadcast FM with proper 50/75 us de-emphasis filter and 15 kHz audio LPF.
- **NFM**: Narrowband FM (12.5 kHz / 25 kHz) for Airband utility, 2m/70cm Ham, PMR446, marine VHF.
- **AM**: Envelope + synchronous-friendly DC-blocking and audio LPF for MW/SW broadcast and Airband AM.
- **USB / LSB**: Single-sideband demodulator (Weaver / Hilbert analytic filter, 2.7 kHz passband) for HF amateur & utility bands on RSP1B and Blog v4.
- **CW**: Narrow 500 Hz bandpass + configurable BFO pitch (600-800 Hz).
- **Squelch** (dBFS threshold gate with hysteresis) and **AGC** (`Fast`, `Medium`, `Slow`, `Manual`).

### C2. Live-Air Decoding (`sdrcraft-core/src/decode.rs`)
- Tap a bounded PCM audio ring buffer from `audio.rs` into the Morse (CW), RTTY, and APRS decoders so `DecodeText` can run on live off-air audio as well as built-in practice tapes (with explicit `source: "live" | "practice"` provenance).

### C3. Audio & Baseband IQ Recording (WAV + SigMF)
- One-click **Record Audio (16-bit PCM WAV)** and **Record Baseband IQ** with **SigMF** metadata (`.sigmf-meta` JSON + `.sigmf-data` raw IQ) compatible with Inspectrum, URH, and GNU Radio.
- Built-in **IQ File Playback** source so recorded SigMF captures can be replayed offline through the full panadapter, demodulators, and decoders.

### C4. Smart Band Scanner & Peak Logger
- Configurable range scanner (`start_hz`, `end_hz`, `step_hz`, `squelch_db`, `dwell_ms`) with presets (FM Broadcast, Airband 118-137 MHz, PMR446, 2m Ham).
- Logs active peaks with timestamp, frequency, and peak dBFS, with one-click bookmarking to Stations.

### C5. SDRplay RSP1B Hardware Controls
- Expose RSP1B-specific controls in the tuner strip when connected to `sdrcraft-rsp`:
  - MW/FM Broadcast Notch toggle
  - DAB Notch toggle
  - 4.7 V Bias-T toggle (with safety confirmation)
  - LNA state / IF gain reduction controls
  - RF Bandwidth selector (200 kHz to 10 MHz)
- Clean hardware status pill showing exact active backend (`rtl_tcp :1234`, `sdrcraft-rsp :1235`, or `Demo Mode`) with strict `Offline` error reporting when hardware is selected and unreachable.

---

## Release & Verification Policy
- Each phase ships as a clean series of <=10-file commits on `main` with `cargo run -p xtask -- ci` and `craft-gates.py` verified green.
- Release `v0.3.0` (NSIS installer, portable zip, plain `.exe` assets, updated Owner's Manual PDF + EPUB, SHA256SUMS) only after Sandra's confirmation.
