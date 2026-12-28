---
created: 2026-12-28T16:25:00+01:00
agent: agy
status: ready-for-review
tags: [sdrcraft, rust, dsp, hardware, handover]
pinned_head: ed7ee9b
pinned_dirty: 0
---

# Handover - sdrcraft (v0.3.2 -> DSP fixes + on-air hardware verification)

## What's happening right now
`sdrcraft` is clean on `main` (`ed7ee9b`), matching `origin/main`, with `v0.3.2` published on GitHub (`e5395aa`, 8 assets including setup.exe, portable zip, `sdrcraft-rsp.exe`, and Owner's Manual PDF/EPUB). Both `scripts/craft-floor.ps1` (`ok`) and `craft-gates.py all` (`6/6`, 0 problems, 55 tools) pass, and `95/95` workspace tests are green. No claim is held; handing off to Claude for the next engineering slice.

## Last concrete action
- Verified `git status -sb` (`## main...origin/main`, clean), `git log -n 5` (`ed7ee9b`), `idea.ps1 list -Project sdrcraft` (`none (new)`), `scripts/craft-floor.ps1` (`ok`), and `craft-gates.py all` (`6/6 passed, 0 failed, 0 skipped`) on 2026-12-26..28.
- Confirmed GitHub releases up to `v0.3.2` (`2026-12-24T10:55:30Z`), 0 open PRs, 0 open issues.

## Next step
Fix the four real-world DSP deficiencies in `crates/sdrcraft-core/src/dsp.rs`, `crates/sdrcraft-core/src/audio.rs`, and `crates/sdrcraft-app/src/app/panadapter.rs` (plus add a short `docs/HW_SMOKE_TEST.md` checklist for Sandra's RTL-SDR / RSP1B on-air test), then cut `v0.3.3` once confirmed on air:
1. **Real SSB demodulation (`dsp.rs`)**: `demod_ssb` currently only frequency-shifts IQ without rejecting the opposite sideband. Replace with a proper Weaver or Hilbert/analytic filter so USB and LSB actually isolate one sideband.
2. **Anti-aliasing FIR before decimation (`dsp.rs`)**: `decimate_mono` currently uses a boxcar average, letting strong out-of-band signals alias into audio. Add a windowed-sinc low-pass FIR before decimation.
3. **Software VFO offset inside visible span (`panadapter.rs` + `audio.rs`)**: Clicking the spectrum currently retunes the hardware center frequency instead of shifting a software LO offset inside the active span (SDR++ style), causing a brief hiccup and moving the whole waterfall.
4. **Measured audio/IQ sample rate (`audio.rs`)**: `demod_iq_block` assumes `48_000.0 * decimation` instead of passing the actual IQ sample rate (`sdr::DEFAULT_SAMPLE_RATE` / `rsp_tcp::SAMPLE_RATE_HZ`) and `cpal` output rate.

## Blockers
None for the DSP fixes and checklist. On-air verification requires Sandra's physical RTL-SDR stick (`rtl_tcp :1234`) or SDRplay RSP1B (`sdrcraft-rsp :1235`).

## Open items from earlier handovers
- `HANDOVER.md` (legacy, 2026-12-08): RSP1B / `rsp_tcp` WIP - **closed** in `v0.3.0`..`v0.3.2` (bundled `sdrcraft-rsp.exe`, notch/Bias-T/BW wire commands, setup.exe + portable zip).
- Remaining backlog items (for `TODO.md` / later slices, not blocking Next step):
  - Live off-air APRS (1200-baud AFSK on 144.800 MHz) and RTTY (45.45-baud) decoders over the PCM tap (CW is already live via Goertzel in `decode.rs`).
  - Migrate `sdrcraft-core/src/llm.rs` to `craft-ai-core` + `~/.craft/ai_config.json` + Ollama VRAM eviction telemetry (`CRAFT_LLM_PROVIDER_STANDARD.md`).
  - Persist exact 4-skin enum (`ObsidianCyan` / `AmberRig` / `PhosphorNight` / `CrispLight`) in `ui.json` instead of only `dark_mode: bool`.
  - Human review of German translations in `i18n/de.tsv` (currently marked `machine, unreviewed` in `docs/i18n.md`).
  - Direct USB RTL-SDR (`rusb`) without external `rtl_tcp`.

## Context the next agent needs
- **Windows `egui_kittest` / `wgpu` quirk**: Run `cargo test --workspace` with CWD = `D:\Dev\repos\sdrcraft` so `.cargo/config.toml` sets `WGPU_BACKEND = "vulkan"` (default DX12 fails headless kittest with `Device(Lost)`).
- **`craft-floor.ps1` gotchas**: `start.ps1` runs `scripts/craft-floor.ps1` before opening the window. Keep the literal 8 menu names (`File`, `Edit`, `View`, `Insert`, `Modify`, `Commands`, `Window`, `Help`) in `crates/sdrcraft-app/src/app/menu.rs` and keep the `"no model selected"` marker in `pages_aux.rs` (comment is enough while UI text stays in `self.tr("ui.chat.no_model")`).
- **Craft gates**: `just gates` runs `mcp-central-docs/scripts/craft-gates.py all --app-root .`. Every new MCP tool must be reflected in `docs/commands.md` (`cargo run -q -p sdrcraft-mcp -- commands --markdown`) AND have an `@id` row in `i18n/en.tsv`, `i18n/de.tsv`, `i18n/en-XA.tsv`, `i18n/ar-XB.tsv`; every new UI literal in `sdrcraft-app` must use `self.tr("...")`.
- **Receive-only & lints**: `#![forbid(unsafe_code)]` on `sdrcraft-core`, `sdrcraft-mcp`, `sdrcraft-app` (only `sdrcraft-rsp.rs` uses FFI for `sdrplay_api.dll`). Workspace clippy denies `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`. No em dashes (`U+2014`) anywhere.
- **No mocks preference**: Sandra does not want silent mock fallbacks when hardware mode is explicitly chosen; `v0.3.2` fixed `RTL0` handshake probing on `:1234` so LM Studio isn't mistaken for `rtl_tcp`.
