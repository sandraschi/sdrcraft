# SDRCraft Hardware Smoke Test Checklist

Use this 10-minute on-air checklist after DSP or hardware driver changes to confirm SDRCraft works on a real receiver (not just synthetic Demo IQ).

## Prerequisites
- **RTL-SDR stick**: WinUSB installed via Zadig; `rtl_tcp.exe -a 127.0.0.1 -p 1234` running; antenna on a 1-2 m USB extension near a window.
- **SDRplay RSP1B**: SDRconnect installed once (for `sdrplay_api.dll` + API service) and **closed** before clicking **Use RSP1B** in SDRCraft (`sdrcraft-rsp.exe` listens on `127.0.0.1:1235`).

## Checks

### 1. Handshake & Demo/Hardware Switch
- [ ] Start `sdrcraft.exe` with no radio running: top pill shows **Demo Mode (No Dongle)** even if LM Studio is listening on port `1234`.
- [ ] Start `rtl_tcp` (or click **Use RSP1B**), click **Try Hardware**: top pill switches to **Hardware**, spectrum updates live, noise floor sits around `-70` to `-95 dBFS` (never pinned at `0 dBFS`).

### 2. Broadcast FM (88-108 MHz, Mode `WFM`)
- [ ] Tune a strong local FM station (e.g., `99.9 MHz` OE3 Vienna or `98.0 MHz`), set **Mode** = `WFM`, **Gain** = `Auto`.
- [ ] Start audio relay: audio is clean with no distortion or clipping; **AF VU** meter moves with speech/music; **Mute** and **Vol** respond immediately.
- [ ] Click an adjacent FM peak inside the visible 2 MHz span: the red VFO cursor and passband bracket jump to the peak without moving the waterfall (software VFO offset), and audio tunes cleanly to the new station.

### 3. Airband AM (118-137 MHz, Mode `AM`, Squelch)
- [ ] Tune a local airport ATIS or approach frequency (e.g. Vienna ATIS `122.950 MHz`), set **Mode** = `AM`, **AGC** = `medium`.
- [ ] Raise **SQL** just above the noise floor (e.g. `-65 dB`): audio stays silent between transmissions and opens cleanly on voice carriers.

### 4. Narrowband & Digital Signals (VHF/UHF)
- [ ] Tune `144.800 MHz` (`NFM`, `1x` or `4x` zoom): intermittent APRS packet bursts appear clearly as sharp horizontal ticks on the waterfall.
- [ ] Tune `1090.000 MHz`: aircraft Mode-S / ADS-B spikes appear on the spectrum and peak-hold trace.

### 5. HF / SSB / CW & RSP1B Controls (RSP1B or Blog v4 with wire/loop)
- [ ] Tune `7.074 MHz` (`USB`) or `7.020 MHz` (`CW`): Weaver SSB isolates the upper sideband cleanly without opposite-sideband bleed; **CW** produces a clean `700 Hz` beat note.
- [ ] On **RSP1B**: toggle **MW/FM Notch**, **DAB Notch**, and **IF BW** (`600k` / `1536k` / `5000k`); verify `delivered_to_helper: true` in Raw JSON. Keep **Bias-T** off unless powering an active LNA/antenna.

### 6. Recording & Replay
- [ ] Click **Rec WAV** and **Rec SigMF**: both files appear in the **Recordings** list; WAV plays back cleanly in the OS player; **Load in Panadapter** reloads the `.sigmf-meta` capture offline.
