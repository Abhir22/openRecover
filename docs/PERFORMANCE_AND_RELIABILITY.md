# Performance and Reliability

Status date: 2026-11-04.

## Measured results

- Rust formatting passes; twenty-one unit tests and all documentation tests pass.
- Five Electron IPC policy tests pass, including denial of unknown operations,
  newline/control-character injection, invalid scan types/sizes, and acquisition
  without explicit authorization.
- Strict Angular TypeScript checking passes.
- Angular production build succeeds. Initial output is 174.76 kB raw and 48.26 kB
  estimated transfer size.
- Two development Electron smoke launches and one unpacked production smoke pass,
  each confirming main-process, preload-bridge, and renderer readiness. The second
  development exit emitted GPU command-buffer warnings after readiness.
- The deterministic eligible JPEG/PNG laboratory result remains 2/2 exact hashes.
- Debug-profile zero-image JPEG scans measured 16 MiB in 3.469 seconds
  (4.61 MiB/s) and 64 MiB in 2.857 seconds (22.40 MiB/s). These are single-run,
  cold-cache/process-influenced figures and must not be extrapolated as release
  throughput. Optimized measurement was blocked by Windows malware protection.
- The debug laboratory invocation took 0.033 seconds; its internal scan reported
  4 ms, 2/2 eligible exact matches, and 4/10 invalid candidates.

## Reliability controls

- Raw-image reads and recovery candidates are bounded.
- Electron executes the Rust binary directly with `shell: false`, hides child
  windows, caps combined streams independently at 8 MiB, and terminates operations
  after 120 seconds.
- Renderer inputs are type/range/control-character checked before argument
  construction. Supported operations are enumerated; arbitrary execution is
  rejected.
- SQLite changes for cases, scans, and acquisitions are transactional.
- Missing ADB, FFprobe, and PhotoRec produce explicit errors or unavailable states.

## Unmeasured or open

- No large-image throughput or peak-memory benchmark has been run.
- Cancellation currently occurs only at the Electron timeout; user-driven
  cancellation and resumable scans are not implemented.
- Startup/reopen automation passed, but no human interactive workflow, accessibility,
  long-duration, or clean-machine UI session has been tested.
- No real Android, SD-card, fragmented-media, FFprobe, or PhotoRec benchmark exists.
- Warning-denying Clippy passes for all targets.
- CPU usage, peak memory, raw disk throughput, hashing-only throughput, SQLite
  query latency, large-result UI responsiveness, and cancellation responsiveness
  are **NOT MEASURED**.
- npm first reported sixteen moderate advisories, then twenty-nine after adding
  packaging tooling. Final JSON and textual audits against the current 736-package
  lockfile report zero. No forced fix or lockfile remediation explains the changed
  service result, so the discrepancy is retained as release evidence.
- cargo-audit 0.22.2 found zero vulnerabilities and zero warnings across ninety-
  seven locked Rust dependencies using a 1,403-advisory database.
