# OpenRecover Progress Log

This document records work performed in the OpenRecover repository. It contains
activity summaries and verification results, not source code.

## Logging convention

Every AI agent working in this repository must append an entry after each command
it executes and after every file or code change it makes. Entries must state:

- Date and time when known.
- Agent or tool performing the work.
- Action or command, described without exposing secrets.
- Files or areas affected.
- Outcome, including failures and unresolved issues.

Commands that only inspect the repository must still be recorded. Several related
changes performed atomically in one edit may be recorded as one entry. Never place
passwords, access tokens, private device data, or other secrets in this log.

## Work completed before this log was introduced

### 2026-11-04 — Initial repository inspection

- Inspected the OpenRecover workspace and located the existing `androidqf` and
  `testdisk` repositories.
- Confirmed both upstream repositories were initially untracked by the parent
  repository and were preserved without source modifications.
- Inspected their README files, licenses, dependency definitions, entry points,
  acquisition features, build systems, modules, and relevant source structure.
- Identified AndroidQF as an MVT License 1.1 Go application and PhotoRec/TestDisk
  as GPL-2.0 C/C++ software. Chose subprocess integration boundaries to avoid
  copying incompatible source into Apache-2.0 OpenRecover crates.
- Verified both upstream working trees remained clean after the audit.

### 2026-11-04 — Development environment audit

- Checked Rust, Cargo, Node.js, npm, Angular CLI, Java/JDK, Python, Go, ADB, Git,
  FFmpeg, FFprobe, SQLite, and native compiler availability.
- Found Node.js 22.22.2, npm 10.2.2, Temurin JDK 17.0.17, Python 3.14.4, Git
  2.39.1, and MinGW GCC installed.
- Found Go, ADB, FFmpeg, FFprobe, and the SQLite CLI missing.
- Found Angular CLI installed but unable to resolve npm through its own check.
- Installed Rust 1.99.1 with rustup. The default MSVC target could not link
  because Visual C++ Build Tools were absent.
- Installed and selected the stable Windows GNU Rust toolchain so the existing
  MinGW compiler could build the workspace.
- Installed the Rust formatter component.
- Added a reproducible PowerShell environment-check script.

### 2026-11-04 — Rust workspace and forensic core

- Established an Apache-2.0 Cargo workspace with separate core, device manager,
  storage reader, recovery engine, media validation, acquisition, reporting, and
  CLI crates.
- Added normalized media, candidate, validation, recovery, confidence, provenance,
  and error types.
- Implemented read-only raw-image opening, bounded reads, chunked scanning, byte
  offset preservation, and input-size safeguards.
- Implemented JPEG and PNG signature scanning and file-boundary detection.
- Implemented conservative MP4 and HEIC/HEIF ISO BMFF signature and top-level box
  handling with size and overflow checks.
- Implemented JPEG marker/dimension validation, PNG chunk/CRC/dimension validation,
  BMFF structural checks, and SHA-256 hashing.
- Implemented normalized ADB device information, connection and authorization
  states, build-property discovery, and conservative capability reporting.
- Added acquisition-provider and forensic-report data interfaces.
- Added controlled integration documentation for AndroidQF and PhotoRec without
  modifying or copying their implementations.

### 2026-11-04 — Working command-line interface

- Implemented `openrecover inspect` for read-only image metadata.
- Implemented `openrecover scan` for JPEG, PNG, MP4, and HEIC candidates.
- Implemented `openrecover validate` for recovered-media directories.
- Implemented `openrecover devices` for ADB discovery.
- Implemented the initial JSON `openrecover report` command.
- Added explicit candidate-size limits and output provenance.

### 2026-11-04 — Testing and corrections

- Downloaded the declared Rust dependencies and compiled the workspace.
- Fixed an ADB property-parsing closure type error found by the compiler.
- Ran the workspace tests. A malformed BMFF test initially failed because an
  implausibly large box size was accepted by the signature scanner.
- Corrected the scanner to reject BMFF boxes larger than 256 MiB.
- Re-ran the complete workspace suite successfully: five unit tests and all
  documentation tests passed.
- Created a temporary synthetic disk image and ran the CLI end to end.
- Confirmed `inspect` reported the correct image size and read-only state.
- Confirmed JPEG scanning retained the exact source offset, wrote a recovered
  candidate, calculated SHA-256, and conservatively classified the intentionally
  minimal JPEG as LOW confidence rather than claiming valid recovery.

### 2026-11-04 — Documentation

- Added the main README, contribution policy, Apache-2.0 license, and ignore rules.
- Added project architecture, environment setup, Android compatibility,
  acquisition methods, recovery algorithms, test results, and development roadmap
  documents.
- Documented actual implementation status and clearly separated implemented,
  planned, simulated, and untested functionality.
- Deferred the Angular/Electron UI until the recovery and acquisition core is
  sufficiently mature.

## Current limitations and next milestone

- Decoder-backed FFmpeg validation is not implemented.
- Fragmented JPEG/MP4 reconstruction is not implemented.
- Deep MP4 `moov`/`mdat`/`moof` and HEIF item metadata parsing remains incomplete.
- SQLite case persistence and durable acquisition logs are not implemented.
- Logical media copying and executable AndroidQF/PhotoRec adapters are not yet
  implemented.
- E01 support and read-only removable-media imaging are not implemented.
- No real Android device or SD-card recovery test has been performed.
- The next recommended milestone is a controlled fixture laboratory with complete,
  corrupt, incomplete, and fragmented media embedded in synthetic disk images,
  followed by measured recovery rates and comparison with PhotoRec.

## Activity after introducing this log

### 2026-11-04 — Progress policy introduced

- Created `progress.md` with the complete work summary above and a reusable entry
  format.
- Created `rule.md` requiring AI agents to update this log after every command and
  every repository change.

### 2026-11-04 — Standardized progress-log filename

- Agent: Codex AI agent.
- Action: Renamed the progress log through a temporary filename so its tracked
  casing exactly matches the requested `progress.md` name on Windows.
- Affected: `progress.md` and all filename references in `rule.md`.
- Result: The progress policy now consistently uses the lowercase filename.

### 2026-11-04 — Re-read master development brief

- Agent: Codex AI agent.
- Action: Read the attached master development prompt before the turn was
  interrupted; no build or repository command was left running.
- Affected: Development requirements review only; no project source files.
- Result: Confirmed the original foundation requirements and the instruction to
  continue implementation without modifying the upstream repositories.

### 2026-11-04 — Read Phase 2 development brief

- Agent: Codex AI agent.
- Action: Read the replacement Phase 2 master prompt supplied as an attachment.
- Affected: Development requirements review only; no project source files.
- Result: Confirmed the required priority order: audit, controlled recovery lab,
  JPEG reconstruction and validation, BMFF improvements, fragmentation research,
  PhotoRec benchmarking, then SQLite case persistence and CLI extensions.

### 2026-11-04 — Inspected Phase 2 baseline and required documents

- Agent: Codex AI agent.
- Action: Read `rule.md`, this progress log, the README, architecture, recovery
  algorithms, test results, and roadmap; listed project-owned files and queried
  Cargo workspace metadata without dependencies.
- Affected: Entire OpenRecover workspace, read-only inspection.
- Result: Confirmed eight compiling workspace packages and a small test baseline.
  The laboratory, decoder validation, deep BMFF parsing, fragment module,
  PhotoRec runner, SQLite persistence, and Phase 2 CLI commands are still absent.

### 2026-11-04 — Audited existing crates, CLI, tests, and integrations

- Agent: Codex AI agent.
- Action: Read every current Rust implementation file and both integration
  boundary documents; checked FFmpeg, FFprobe, PhotoRec, and SQLite CLI
  availability and searched the upstream TestDisk tree for built PhotoRec files.
- Affected: All existing crates and `integrations/`, read-only inspection.
- Result: Existing readers are bounded and current commands are functional, but
  JPEG termination is an unsafe raw EOI search, BMFF parsing is only top-level,
  validation has no decoder, and tests are inadequate. FFmpeg, FFprobe, PhotoRec,
  SQLite CLI, and a built upstream PhotoRec executable are unavailable.

### 2026-11-04 — Ran Phase 2 baseline tests

- Agent: Codex AI agent.
- Action: Executed the complete Cargo workspace test suite with the installed
  stable Windows GNU toolchain.
- Affected: All workspace crates; no files changed by the test command.
- Result: Success. Five unit tests and all documentation tests passed, confirming
  the pre-Phase-2 baseline before implementation changes.

### 2026-11-04 — Created Phase 2 implementation plan

- Agent: Codex AI agent.
- Action: Documented the audit findings, correctness gaps, environmental blockers,
  and ordered implementation milestones.
- Affected: `docs/PHASE_2_PLAN.md`.
- Result: Priority 1 begins with a deterministic recovery laboratory, followed by
  conservative JPEG parsing and optional decoder validation; UI work remains out
  of scope.

