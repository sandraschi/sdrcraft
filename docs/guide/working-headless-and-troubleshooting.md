# Working headless, CLI, MCP, legality and shortcuts

## CLI (`sdrcraft-mcp`) and MCP server (55 tools)

```powershell
# Liveness, canonical command catalog and headless GUI smoke check
sdrcraft-mcp status
sdrcraft-mcp commands --json
sdrcraft --smoke

# Start MCP 2026-07-28 stdio server (55 tools + skill:// resources)
sdrcraft-mcp mcp-stdio
```

MCP tools include `sdr.list_devices`, `sdr.device_status`, `sdr.set_frequency`, `sdr.set_gain`, `sdr.tune_preset`, `sdr.scan` (capped at 100 steps) and `sdr.decode_text`.

## Legal boundaries and common pitfalls

- **Receive-only**: SDRCraft never transmits.
- **Encrypted services**: European police TETRA, pay TV and private Meshtastic channels are encrypted; SDRCraft never attempts to decrypt them (see [docs/POLICE_AND_TV.md](../POLICE_AND_TV.md)).
- **Digital TV**: DVB-T/T2 and ATSC channels are wider than an RTL-SDR can sample and show as a broad hump around `470-694 MHz`, not a picture.
- **Bias-T safety**: leave Bias-T off unless powering an active antenna or LNA designed for it.
- **Chat privacy**: Chat stays inactive until you select a model; local Ollama/LM Studio stays on your machine, while a cloud model sends prompts to that provider.
