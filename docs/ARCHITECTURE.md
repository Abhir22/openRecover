# Architecture

The Cargo workspace separates evidence types (`openrecover-core`), bounded raw
image I/O (`storage-reader`), scanners (`recovery-engine`), structural validation
and hashing (`media-validation`), ADB discovery (`device-manager`), acquisition
contracts (`acquisition`), reporting, and the `openrecover` CLI. Reads are
read-only, chunked at 4 MiB with overlap, and capped at 64 MiB per call. Candidate
extraction defaults to 256 MiB and has an explicit CLI ceiling.

Upstream AndroidQF and TestDisk remain independent. Their adapters are process
boundaries, protecting license separation and making tool versions and commands
part of provenance. SQLite persists case, acquisition, image, scan, candidate,
recovered-file, validation, hash, and activity metadata while media stays on disk.

Phase 2 adds deterministic laboratory generation/metrics (`recovery-lab`), an
evidence-only fragment gate (`fragment-reconstruction`), controlled PhotoRec
process isolation (`photorec-adapter`), optional FFprobe validation, and local
SQLite case metadata (`case-manager`). SQLite stores references and forensic
metadata, never recovered-media blobs. Scan-session persistence is the next
database integration step.

The desktop prototype lives in `apps/desktop`. Its Angular renderer calls a
minimal frozen preload API. Electron runs with context isolation and sandboxing,
without Node integration. The main process validates an operation allowlist and
maps each operation to exact direct-process CLI arguments; no arbitrary command,
shell string, or renderer database handle exists. The `cases snapshot` command
provides typed read-only dashboard, image, scan, recovery, and activity data.

