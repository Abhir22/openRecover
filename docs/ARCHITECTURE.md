# Architecture

The Cargo workspace separates evidence types (`openrecover-core`), bounded raw
image I/O (`storage-reader`), scanners (`recovery-engine`), structural validation
and hashing (`media-validation`), ADB discovery (`device-manager`), acquisition
contracts (`acquisition`), reporting, and the `openrecover` CLI. Reads are
read-only, chunked at 4 MiB with overlap, and capped at 64 MiB per call. Candidate
extraction defaults to 256 MiB and has an explicit CLI ceiling.

Upstream AndroidQF and TestDisk remain independent. Their future adapters are
process boundaries, protecting license separation and making tool versions and
commands part of provenance. SQLite case persistence and structured logging are
planned, not implemented. The Angular/Electron UI is intentionally deferred
until acquisition adapters and recovery correctness mature.

