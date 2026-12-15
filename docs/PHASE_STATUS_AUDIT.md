# Phase 1–5 Status Audit

Audit date: 2026-11-04

This audit is based on repository source, the CLI surface, synthetic tests, and
the tools available on the audit workstation. Status terms mean:

- **Verified complete**: implemented and exercised by a passing automated or
  end-to-end test in the stated scope.
- **Partial**: useful implementation exists, but required behavior or evidence is
  incomplete.
- **Mock-tested**: exercised through a controlled fake boundary, not the real
  device or external executable.
- **Blocked**: implementation or measurement cannot be completed in the current
  environment because a required executable, dependency, or device is absent.
- **Unimplemented**: no working implementation exists.

## Audit summary

| Phase | Area | Status | Evidence and boundary |
|---|---|---|---|
| 1 | Rust workspace, bounded image I/O, normalized evidence types | Verified complete | Thirteen packages resolve; bounded-read tests pass; formatting and the full workspace test suite pass. |
| 1 | JPEG/PNG carving and structural validation | Verified complete for contiguous synthetic fixtures | Exact SHA-256 recovery is measured for the eligible decoder-generated JPEG and PNG lab samples. This does not prove fragmented recovery. |
| 1 | MP4/HEIF recovery | Partial | Conservative BMFF extent and top-level box parsing is tested. Lab samples are structural containers, not decodable media, and deep sample/item parsing is absent. |
| 1 | CLI inspect/scan/validate/report | Verified complete in current command scope | Commands compile and CLI help is available. Scan output retains offsets, hashes, confidence, and provenance. |
| 2 | Deterministic recovery laboratory | Verified complete for its declared fixture scope | Synthetic generation and exact comparison tests pass; eligible JPEG/PNG result is 2/2. Structural-only MP4/HEIF samples are excluded from recovery-rate claims. |
| 2 | FFprobe decoder validation | Blocked measurement | Timeout-bounded direct execution is implemented, but `ffprobe` is not installed, so no decoder-backed result has been measured here. |
| 2 | PhotoRec adapter and comparison | Partial / blocked measurement | Executable discovery and isolated invocation exist; PhotoRec is absent, and comparative results are therefore unavailable. |
| 2 | Fragment reconstruction | Partial | The evidence gate rejects unknown ordering and incomplete/overlapping layouts. It does not reconstruct fragmented files. |
| 2 | SQLite case and scan persistence | Verified complete for implemented graph | Tests transactionally cover cases, acquisitions, storage images, scan sessions, candidates, recovered-file references, validation, hashes, and activity. Media blobs remain outside SQLite. |
| 3 | ADB discovery and normalized device profile | Mock-tested | Authorized, unauthorized, offline, multiple-device, property, ABI, USB, and storage parsing paths are tested through a mock boundary. |
| 3 | Authorized logical shared-media acquisition | Mock-tested | Explicit authorization, fixed shared-media roots, safe filenames, per-file hashing, failure recording, manifest creation, and persistence are tested without a real phone. |
| 3 | Real Android acquisition | Blocked | ADB is absent and no authorized laboratory device is available. App-private/raw access, rooting, bootloader changes, and bypass behavior are intentionally unsupported. |
| 3 | AndroidQF execution | Unimplemented / blocked | The integration boundary is documented, but no executable adapter exists; Go and a built AndroidQF executable are unavailable. |
| 4 | FAT32 deleted-entry analysis | Partial | Synthetic root-directory deleted-entry parsing is tested. Cluster chains, subdirectories, long-name reconstruction, and recovery writes are absent. |
| 4 | exFAT deleted-entry analysis | Partial | Geometry and bounded root parsing exist, but there is no dedicated synthetic exFAT test and no allocation-chain traversal. |
| 4 | ext4/F2FS support | Identification-only | ext4 identification is tested; deleted-file metadata recovery is not implemented. F2FS is signature identification only. |
| 4 | E01 and physical removable-media imaging | Unimplemented | No proven library/tool adapter or physical-device test exists. |
| 5 | Quality baseline | Partial | Twenty-one unit tests, documentation tests, formatting, and warning-denying Clippy pass. Fuzzing, broad malformed corpora, peak memory, and cancellation measurements are absent. |
| 5 | Documentation and truthful limitation reporting | Partial | Status documents distinguish synthetic/mock/real results; the Phase 8 pass corrected known persistence/acquisition contradictions. |
| 6 | Desktop application | Partial | Angular 21 build/type-check and five strict IPC tests pass; ten real-data screens exist; two development and one unpacked-production startup smoke pass. Full workflows, accessibility, and clean-host use remain unverified. |
| 7 | Reliability and security | Partial | IPC/database/path defects were fixed; RustSec is clean; debug scans were measured. Runtime workflows, optimized metrics, accessibility, cancellation, and large-result tests remain open. |
| 8 | Release readiness | Blocked | Packaging is configured and the shell starts, but Windows blocks/removes the unsigned optimized backend. Mandatory preflight blocks incomplete packages; no valid installer or clean-VM test exists. |

## Pre-UI gate

The following are critical before renderer work can be described as connected to
the backend:

1. Add a stable, machine-readable desktop API for dashboard, case, device, scan,
   filesystem, laboratory, and report operations. Renderer code must not parse
   human-oriented CLI text.
2. Define a strict Electron IPC allowlist and validate all renderer inputs in the
   main process. The renderer must have neither Node.js access nor an arbitrary
   command-execution channel.
3. Correct stale README/architecture claims about scan persistence.
4. Preserve explicit unavailable/blocked states for ADB, FFprobe, PhotoRec, real
   hardware, and unsupported filesystems. The UI must not substitute sample data.

The absent external tools and real hardware block validation of those specific
features, but do not block a desktop application that truthfully displays their
unavailable state. Full filesystem recovery and fragment reconstruction remain
open research/implementation work and must not be labeled closed by the UI.

## Audit decision

Phases 1 and 2 are conditionally closed within their documented synthetic and
contiguous-file scope. Phase 3 is open and externally blocked for real-device
evidence. Phase 4 is open beyond bounded identification/root-entry analysis.
Phase 5 has a passing Rust baseline but remains open for lint installation,
performance measurement, security testing, and desktop validation.
