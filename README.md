# OpenRecover

OpenRecover is an early-stage, read-only Android media recovery and forensic
triage toolkit. It reports capabilities instead of implying that encrypted,
trimmed, overwritten, or inaccessible Android storage can be recovered.

## Implemented foundation

- Streaming raw-image inspection and signature scanning without loading the
  source image into memory.
- JPEG and PNG boundary detection and structural validation (including PNG CRC).
- Conservative ISO BMFF parsing for MP4 and HEIC/HEIF candidates.
- Deterministic synthetic recovery laboratory with exact hash/offset comparison.
- Optional timeout-bounded FFprobe validation when `ffprobe` is installed.
- Local SQLite case creation/list/show and a complete indexed forensic schema.
- Controlled PhotoRec discovery/runner and conservative fragment evidence gate.
- SHA-256, source offsets, provenance, status, and evidence-oriented JSON output.
- ADB device-state/property discovery with explicit authorization reporting.
- Mock-tested, explicitly authorized ADB shared-media acquisition with hashing.
- FAT32/exFAT bounded directory-chain and nested deleted-entry analysis;
  ext4/F2FS identification-only.
- Path-preserving folder/Recycle Bin exports, separate source/original paths,
  collision-safe scan folders, and recovery manifests.
- Separate AndroidQF and PhotoRec trees; their code is not copied or modified.

This is a prototype, not a guarantee of recovery. Complete MP4/HEIF reconstruction,
fragment reassembly, E01 support, real-device validation, and deep filesystem
recovery remain unfinished. Scan-to-case persistence is implemented. An Angular
21/Electron desktop prototype is implemented with strict IPC and real CLI/SQLite
data. Development and unpacked production startup smoke tests pass on the audit
host, but packaging now fails closed because Windows protection blocks/removes the
optimized Rust backend. No installer is releasable.

## Build and run on this machine

```powershell
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
& $cargo +stable-x86_64-pc-windows-gnu build --workspace
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- inspect disk.img
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- scan disk.img --type jpeg
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- validate recovered
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- devices
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- acquire --device SERIAL --authorize
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- filesystem inspect disk.img
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- filesystem deleted fat32.img
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- lab generate
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- lab run
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- cases create "Lab case"
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- cases list
```

The acquire command has only mocked test coverage. Do not use it as evidence of
real-device compatibility until an authorized lab device has been tested.

Run `scripts/check-environment.ps1` and see `docs/ENVIRONMENT_SETUP.md` first.

## Desktop prototype

Build the Rust CLI first, then install and verify the desktop:

```powershell
cd apps/desktop
npm install
npm test
npm run typecheck
npm run build
npm start
```

The Electron main process locates `target/debug/openrecover.exe` by default. Set
`OPENRECOVER_CLI_PATH` to an explicit trusted build when required. The renderer
does not have Node.js, shell, or direct SQLite access.

Windows packaging additionally requires a runnable `target/release/openrecover.exe`.
`npm run pack:win` and `npm run dist:win` verify that prerequisite and refuse to
package a missing or blocked backend.

