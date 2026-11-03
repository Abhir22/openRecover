# Phase 2 Implementation Plan

Audit date: 2026-11-04.

## Baseline audit

The workspace contains eight Apache-2.0 Rust packages. Raw images are opened
read-only, scanned in bounded overlapping chunks, and candidates retain offsets
and provenance. JPEG/PNG signature scanning, limited boundary detection,
top-level ISO BMFF walking, structural validation, SHA-256, ADB state parsing,
and five CLI commands compile and pass the five existing unit tests.

Important corrections are required. JPEG extraction currently searches for the
first raw `FF D9`, without parsing scan data or stuffed bytes. BMFF parsing does
not expose box structure or required MP4/HEIF evidence. HIGH confidence currently
does not require successful decoding. A candidate without a recognized end is
written to the configured maximum, which can absorb unrelated following data.
The integration directories are documentation-only. There is no case database,
laboratory, measured benchmark, or Phase 2 CLI surface.

FFmpeg, FFprobe, PhotoRec, and the SQLite command-line program are not installed.
The TestDisk checkout contains source but no built PhotoRec executable. Decoder
and comparative benchmark features must therefore report availability honestly
and remain optional.

## Implementation sequence

1. Add a deterministic `recovery-lab` crate and `openrecover lab generate/run`
   commands. Generate small valid and malformed JPEG, PNG, MP4, and HEIF
   structures plus a manifest of offsets and SHA-256 hashes.
2. Replace raw JPEG ending with a stateful marker/entropy parser that recognizes
   SOS, stuffed bytes, restart markers, EOI, truncation, dimensions, and safe
   reconstruction extent.
3. Add optional FFprobe validation with direct argument passing, bounded output,
   timeout/termination behavior, and normalized decoder results. Absence remains
   a reported capability, not a scan failure.
4. Add a reusable ISO BMFF parser with 32-bit, extended-size, size-zero, nested
   container, and boundary checks. Record MP4 `moov`/`mdat`/`moof`/`traf` and HEIF
   `meta` item-structure evidence in validation.
5. Add an experimental fragment-analysis crate that reports fragment evidence and
   missing regions but does not guess ordering.
6. Add a PhotoRec subprocess adapter and benchmark comparison. With no executable
   present, verify availability/error behavior and document the reproducible run.
7. Add SQLite-backed cases and connect scans/results to case records, followed by
   case list/show and durable JSON reporting.

Every milestone will be formatted, compiled, tested, and reflected in the test
results and progress log. The Angular/Electron UI remains out of scope.

