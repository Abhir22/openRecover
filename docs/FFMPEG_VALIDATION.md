# FFmpeg / FFprobe Validation

OpenRecover optionally invokes `ffprobe` after writing a bounded carved file. It
uses direct process arguments rather than a shell, null input, a ten-second CLI
timeout, forced child termination, and a one-MiB JSON-output cap. Parsed fields
include codec, dimensions, and duration. HIGH confidence is reserved for complete,
structurally valid files with a successfully reported stream.

FFmpeg and FFprobe were not installed during the 2026-11-04 Phase 2 run. Their
absence is recorded in each validation result and does not disable structural
scanning. Install an official FFmpeg build, ensure `ffprobe` is on `PATH`, and
rerun `openrecover validate <directory>`. Decoder results have not yet been
measured in this environment.

