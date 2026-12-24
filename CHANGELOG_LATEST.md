# SDRCraft v0.3.1

Changes since v0.3.0:

- **Panadapter Visual Polish & Span Zoom**: Bloom/glow FFT trace with two-tier vertical gradient fill, synchronized `1x`/`2x`/`4x`/`8x` span zoom (FFT + GPU waterfall), vertical waterfall dB colorbar legend, analog-style S-Meter scale ticks (`S1..+40`), and a live **AF VU** audio meter with software volume & mute.
- **4 Selectable Radio Skins**: Switch between **Obsidian Cyan (Dark)**, **Amber Rig (Vintage Dark)**, **Phosphor Night (Green)**, and **Crisp Light** under `View -> Interface Theme`.
- **Persistent Frequency Memory Bank & CSV Export**: One-click `+ Bookmark` beside the VFO, amber station flags drawn directly on the FFT frequency axis, one-click tune + mode recall, and **Export CSV** (`sdr.bookmarks_list`, `sdr.bookmark_add`, `sdr.bookmark_delete`, `sdr.bookmarks_export`).
- **Live Off-Air CW Decoder**: Goertzel 10 ms sliding tone-energy Morse decoder over the live demodulated PCM tap (`sdr.decode_live`, **Decode Live CW** button).
- **SigMF Recordings Browser & Replay**: List saved WAV/SigMF captures (`sdr.list_recordings`) and one-click **Load in Panadapter** (`sdr.load_sigmf`) to inspect recorded baseband IQ offline.
- **End-to-End SDRplay RSP1B Hardware Controls**: Wired **MW/FM Notch**, **DAB Notch**, **Bias-T (4.7 V)**, and IF bandwidth (`200` to `8000` kHz) over `rsp_tcp` into `sdrcraft-rsp` (`sdr.rsp_controls`).
- **Smart Band Scanner Presets**: One-click FM, Airband, 2m Ham, and PMR446 scan presets with clickable peak tuning.
- **Craft README Stack, Onboarding & Bundled Skills**: Added `docs/PRD.md`, `llms.txt`, `INSTALL.md`, `docs/TROUBLESHOOTING.md`, a dismissible Welcome onboarding card, bundled `skills/*/SKILL.md` served via MCP `resources/list` + `resources/read` (`skill://`) + `sdr.skill_read` (55 MCP tools total), Help Center **Bundled Skills** tab, `Ctrl+J` Chat hotkey, and skill-grounded in-app Chat preprompt.
- **MCP protocol negotiation**: `initialize` answers with the client's protocol version instead of always `2026-07-28`, so older MCP clients connect.
- **Security**: `serde_json` updated to 1.0.157 (RUSTSEC-2026-0649, -0650, -0659).
- **Verification**: `craft-floor.ps1` ok, `xtask ci` green, `95/95` workspace tests passing.

## Install

Download the per-user `sdrcraft-0.3.1-setup.exe` (no admin rights, adds a
Start Menu entry and an uninstaller), the portable zip, or the plain `.exe`
files below (`sdrcraft.exe`, `sdrcraft-mcp.exe`, `sdrcraft-rsp.exe`).
`SHA256SUMS.txt` lists the checksums. The owner's manual is attached as PDF
(print, A5) and EPUB (phone, tablet, e-reader). The exes are unsigned: Windows
SmartScreen may ask, choose "More info" then "Run anyway".
