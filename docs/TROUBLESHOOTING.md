# SDRCraft Troubleshooting

## Symptom: No signals on a real stick ("flat noise floor")
- **Cause**: The small stock whip sits in laptop RFI and is too short for HF/MW/LW.
- **Fix**: Put the dongle on a 1-2 m USB extension cable near a window, tune a strong local FM broadcast station (88-108 MHz, mode `WFM`), and set Gain to `Auto`. See [ANTENNAS.md](ANTENNAS.md).

## Symptom: Cannot tune below 24 MHz on a plain RTL-SDR stick
- **Cause**: Plain R820T2 TV-tuner sticks have a ~24 MHz lower floor.
- **Fix**: Use an RTL-SDR Blog v4 (down to 0.5 MHz), an SDRplay RSP1B (down to 1 kHz), or a +125 MHz upconverter (Ham It Up). See [TUNING_RANGE.md](TUNING_RANGE.md).

## Symptom: `Use RSP1B` says helper did not open port 1235
- **Cause**: `sdrplay_api.dll` / SDRplay API service is missing, or SDRconnect still holds the device.
- **Fix**: Close SDRconnect completely, verify `sdrcraft-rsp.exe` sits next to `sdrcraft.exe`, and ensure SDRconnect (which installs the SDRplay API service) is installed. See [RSP1B.md](RSP1B.md).

## Symptom: Audio relay starts but no sound is heard
- **Cause**: Squelch (`SQL`) is set above the carrier level, `Mute` is checked, `Vol` is `0.0`, or the OS default output device is muted.
- **Fix**: Lower `SQL` to `-120 dB`, uncheck `Mute`, set `Vol` to `1.0`, and watch the **AF VU** meter in the top Panadapter bar.

## Symptom: `Decode Live CW` says live PCM tap is empty
- **Cause**: The audio relay is not running yet, so no demodulated PCM has entered the ring buffer.
- **Fix**: Click **Play Demo FM** / **Start Audio Relay** first, tune a CW carrier in `CW` mode, then click **Decode Live CW**.

## Symptom: `egui_kittest` tests fail on Windows with DX12 `Device(Lost)`
- **Cause**: Headless wgpu DX12 adapter loss on Windows.
- **Fix**: Run `cargo test --workspace` with CWD set to the repo root so `.cargo/config.toml` applies `WGPU_BACKEND = "vulkan"`.
