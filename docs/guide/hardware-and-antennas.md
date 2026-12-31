# Receivers, RSP1B, below 24 MHz and antennas

## Choosing a receiver

- **SDRplay RSP1B (Recommended)**: `1 kHz - 2 GHz`, 14-bit ADC, up to 10 MHz bandwidth, steel case, MW/FM/DAB notches and 4.7 V Bias-T (stays off unless needed). Remember: only one program owns the radio - close SDRconnect before pressing **Use RSP1B** (see [docs/RSP1B.md](../RSP1B.md)).
- **Airspy HF+ Discovery**: benchmark HF (`< 31 MHz`) sensitivity with open drivers (`9 kHz - 31 MHz` and `60 - 260 MHz`), no UHF.
- **RTL-SDR Blog v4**: best budget stick (`0.5 - 1766 MHz` with built-in HF direct sampling and Bias-T), 8-bit dynamic range.
- **Plain R820T2 stick** (e.g. Nooelec NESDR Nano 2 Plus): ~`25 - 1750 MHz` only; needs a **Ham It Up** upconverter (`+125 MHz` shift - tune 198 kHz longwave as `125.198 MHz AM`) for HF/MW/LW.
- **HackRF One**: 8-bit transceiver with higher noise floor; skip for RX-only listening.

## Why the first session feels quiet (antennas)

The small whip included with budget sticks sits inside laptop RF noise and is the wrong length for shortwave. Move the stick onto a USB extension at a window first. For VHF/UHF, upgrade to a two-rod dipole or discone; for HF (`< 24 MHz`) and longwave (`198 kHz`), use a window/outdoor long wire or an indoor magnetic loop (see [docs/ANTENNAS.md](../ANTENNAS.md) and [docs/TUNING_RANGE.md](../TUNING_RANGE.md)).
