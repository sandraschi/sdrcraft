# Commands

Generated from the canonical tool catalog in `crates/sdrcraft-mcp`.
Do not edit by hand: run `cargo run -p sdrcraft-mcp -- commands --markdown > docs/commands.md`.

## `sdr.list_devices`

List RTL-SDR devices (Demo MOCK-0001 when no dongle). Legacy: sdr_device(operation="list").

No parameters.

## `sdr.init_device`

Initialize device by index.

Parameters: `index`

## `sdr.device_status`

Current center freq, gain, mock setting. Legacy: sdr_device(operation="status").

No parameters.

## `sdr.device_health`

RTL-SDR + GNU Radio sidecar reachability. Legacy: sdr_device(operation="health").

No parameters.

## `sdr.set_frequency`

Retune center frequency (0.5-1766 MHz). Under 24 MHz needs an RTL-SDR Blog v4. Longwave under 0.5 MHz is rejected.

Parameters: `mhz`

## `sdr.set_gain`

Gain 'auto' or 0-49.6 dB.

Parameters: `gain`

## `sdr.tune_preset`

Tune by callsign, name fragment, or LW preset key.

Parameters: `name`

## `sdr.scan`

Sweep start-end MHz in step MHz (max 100 steps).

Parameters: `end_mhz`, `start_mhz`, `step_mhz`

## `sdr.mock_mode`

Query (omit enabled) or force synthetic IQ on/off.

Parameters: `enabled`

## `sdr.spectrum`

2048-pt power spectrum in dB (Demo synthetic IQ). Legacy: sdr_spectrum(operation="spectrum").

No parameters.

## `sdr.waterfall`

100-line waterfall history.

No parameters.

## `sdr.ws_start`

Start the spectrum WebSocket server.

Parameters: `host`, `port`

## `sdr.ws_stop`

Stop the spectrum WebSocket server.

No parameters.

## `sdr.ws_status`

WebSocket server state.

No parameters.

## `sdr.audio_start`

Start cpal audio relay (mode=fm|am).

Parameters: `mode`

## `sdr.audio_stop`

Stop cpal audio relay.

No parameters.

## `sdr.audio_status`

FM/AM audio relay state.

No parameters.

## `sdr.stations_search`

Seeded DB search by name/callsign/description/country.

Parameters: `band`, `country`, `query`

## `sdr.stations_by_band`

All seeded stations on LW|MW|SW|VHF|UHF.

Parameters: `band`

## `sdr.stations_by_country`

All seeded stations for a country.

Parameters: `country`

## `sdr.stations_schedule`

Program schedule + current program for a callsign.

Parameters: `callsign`, `day`

## `sdr.stations_stats`

Seeded DB counts.

No parameters.

## `sdr.online_search`

radio-browser.info search (25k+ stations).

Parameters: `country`, `language`, `limit`, `query`, `tag`

## `sdr.online_signal_id`

Signal Identification Wiki lookup (e.g. FT8).

Parameters: `query`

## `sdr.gnuradio_health`

Demod sidecar reachability.

No parameters.

## `sdr.gnuradio_status`

Active demod flowgraph state.

No parameters.

## `sdr.gnuradio_start`

Start FM/AM/USB/LSB demod at mhz.

Parameters: `gain`, `host`, `mhz`, `mode`, `port`, `source`

## `sdr.gnuradio_stop`

Stop the active demod.

No parameters.

## `sdr.gnuradio_devices`

Sidecar-visible SDR devices.

Parameters: `source`

## `sdr.status`

Liveness probe (no hardware, no network).

No parameters.

## `bridge.event`

Ingest an event into aiwatcher.

Parameters: `summary`, `title`, `urgency`

## `bridge.speak`

Speak text via speech-mcp (max 1000 chars).

Parameters: `text`

## `bridge.webhook`

POST title/summary to an http(s) webhook.

Parameters: `summary`, `title`, `url`

## `llm.chat`

One chat turn (Ollama gemma4:12b default).

Parameters: `model`, `prompt`, `provider`

## `llm.models`

List models on the provider.

Parameters: `provider`

## `sdr.agentic_assist`

Deterministic runbook for a goal (host sampling executes it). Legacy: sdr_agentic_assist.

Parameters: `goal`

## `sdr.sampling_hint`

First-tool hint for a topic. Legacy: sdr_sampling_hint.

Parameters: `topic`

## `sdr.decode_copy`

Copy Morse, RTTY, and APRS practice tapes (live=false; not live air).

No parameters.

## `sdr.decode_text`

Encode and decode text via Morse, RTTY, or APRS practice modem.

Parameters: `mode`, `text`

## `sdr.dsp_config`

Query or set DSP demodulator mode (wfm|nfm|am|usb|lsb|cw), squelch_db, and agc (off|fast|medium|slow).

Parameters: `agc`, `mode`, `squelch_db`

## `sdr.record_snapshot`

Save a 16-bit WAV audio snapshot or SigMF cf32_le baseband IQ capture.

Parameters: `kind`

## `sdr.decode_live`

Decode Morse (CW) directly from the live demodulated PCM audio tap.

Parameters: `mode`, `tone_hz`

## `sdr.load_sigmf`

Load a recorded SigMF .sigmf-meta capture and compute its spectrum.

Parameters: `path`

## `sdr.rsp_controls`

Query or update SDRplay RSP1B front-end controls (rf_notch, dab_notch, bias_t, bandwidth_khz).

Parameters: `bandwidth_khz`, `bias_t`, `dab_notch`, `rf_notch`

## `sdr.list_recordings`

List saved WAV and SigMF recordings in the app recordings folder.

No parameters.

## `sdr.bookmarks_list`

List saved user frequency bookmarks.

No parameters.

## `sdr.bookmark_add`

Save a frequency bookmark (name, freq_mhz, mode, notes).

Parameters: `freq_mhz`, `mode`, `name`, `notes`

## `sdr.bookmark_delete`

Delete a user frequency bookmark by id.

Parameters: `id`

## `sdr.skill_read`

List bundled Agent Skills (omit name) or read one skill's SKILL.md body.

Parameters: `name`

## `sdr.bookmarks_export`

Export saved user frequency bookmarks to CSV.

No parameters.

## `sdr_device`

LEGACY alias: device ops via operation=list|initialize|status|health|set_frequency|set_gain|tune_preset|scan|mock_mode.

Parameters: `operation`

## `sdr_spectrum`

LEGACY alias: operation=spectrum|waterfall|start_websocket|stop_websocket|websocket_status|audio_status.

Parameters: `operation`

## `sdr_stations`

LEGACY alias: operation=search|by_band|by_country|schedule|stats.

Parameters: `operation`

## `sdr_online`

LEGACY alias: operation=search|signal_id.

Parameters: `operation`

## `sdr_gnuradio`

LEGACY alias: operation=health|status|start|stop|list_devices.

Parameters: `operation`

