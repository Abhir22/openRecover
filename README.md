# OpenRecover

OpenRecover is an early-stage, read-only Android media recovery and forensic
triage toolkit. It reports capabilities instead of implying that encrypted,
trimmed, overwritten, or inaccessible Android storage can be recovered.

## Implemented foundation

- Streaming raw-image inspection and signature scanning without loading the
  source image into memory.
- JPEG and PNG boundary detection and structural validation (including PNG CRC).
- Conservative ISO BMFF parsing for MP4 and HEIC/HEIF candidates.
- SHA-256, source offsets, provenance, status, and evidence-oriented JSON output.
- ADB device-state/property discovery with explicit authorization reporting.
- Separate AndroidQF and PhotoRec trees; their code is not copied or modified.

This is a prototype, not a guarantee of recovery. MP4/HEIF reconstruction,
fragment reassembly, E01 support, decoder-backed validation, case persistence,
and the desktop UI remain unfinished.

## Build and run on this machine

```powershell
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
& $cargo +stable-x86_64-pc-windows-gnu build --workspace
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- inspect disk.img
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- scan disk.img --type jpeg
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- validate recovered
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- devices
```

Run `scripts/check-environment.ps1` and see `docs/ENVIRONMENT_SETUP.md` first.

