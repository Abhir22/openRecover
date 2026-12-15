# Phase 2 Closure

Status: **implemented with external-tool blockers** as of 2026-11-04.

Every CLI scan is now associated with a SQLite case. A scan transaction records
an existing-image acquisition, storage image and SHA-256, scan configuration and
completion, candidates, recovered-file references, validation, evidence hashes,
and activity. If `--case-id` is omitted, the first case is reused or a clearly
named Default CLI case is created.

FFprobe execution is implemented with direct arguments, timeout/kill, and bounded
JSON output, but FFmpeg/FFprobe is not installed, so decoder results remain
unmeasured. PhotoRec discovery/isolated execution is implemented, but no executable
is installed or built; the source checkout cannot be built here because Go/CMake
and required native dependencies are missing. MP4/HEIF laboratory samples remain
structural-only, not proof of decodable media.

The deterministic eligible JPEG/PNG result remains 2/2 exact SHA-256 matches.

