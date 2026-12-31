# Panadapter, DSP demodulators and recording

## Unified Panadapter and GPU Waterfall

- **Visual tools**: segmented VFO readout, S-Meter (`S1..+40`), AF VU meter, bloom FFT, `1x-8x` zoom, dB colorbar, Peak Hold, median noise floor, band-plan ribbons, visual passband bracket and click-to-tune.
- **Colormaps & skins**: switch between Turbo, Viridis, Inferno and SDR Classic waterfall palettes, 4 radio skins, Dark/Light themes and `English` / `Deutsch` interface labels.

## Pure-Rust Multi-Mode DSP and Recording

- **Demodulators**: WFM (with de-emphasis), NFM, AM (DC-blocked), USB, LSB and CW (BFO), with Squelch, AGC and `cpal` audio output.
- **One-click recording**: capture 16-bit PCM **WAV** audio or **SigMF** (`cf32_le` `.sigmf-meta` + `.sigmf-data`) IQ snapshots, and replay SigMF IQ files back in the panadapter.
- **Memory bank & Listen page**: save frequencies with CSV export, and try the built-in Morse, RTTY and APRS practice decoders (`sdr.decode_text`). Note that RTTY/APRS on the Listen page are currently practice frames rather than live off-air audio; for FT8/PSK31/JS8, route audio to `fldigi` or `WSJT-X`.
