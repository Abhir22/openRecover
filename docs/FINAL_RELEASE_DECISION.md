# Final Release Decision

Decision date: 2026-11-04

## <NO-GO>

OpenRecover is not ready for public release or beta distribution.

Passing evidence: 21 Rust unit tests and documentation tests; formatting; Clippy
with warnings denied; zero RustSec findings; five IPC security tests; Angular
strict type-check and production build; deterministic 2/2 eligible synthetic
JPEG/PNG exact recovery; transactional SQLite persistence; standalone debug CLI
workflows; two successful development Electron startup/reopen smokes; successful
unpacked production main/preload/renderer readiness; and documented license
separation.

Mandatory failures/blockers:

- Windows protection rejects and removes/blocks the optimized executable.
- The unpacked shell starts, but the optimized backend is absent from the prior
  diagnostic package and is blocked/removed by Windows protection. Mandatory
  preflight now prevents another incomplete package.
- NSIS creation is stopped by that gate; clean-environment installation,
  uninstallation, upgrade, and signing are not tested.
- Export and signed case-report workflows are not implemented.
- Real Android/SD-card, FFprobe, PhotoRec, and AndroidQF execution are not tested.
- Performance coverage lacks optimized CPU, memory, disk, SQLite, UI, and
  cancellation measurements.
- npm's final audit reports zero findings, but an earlier same-day response
  reported 29 moderate build-tool findings without an intervening remediation;
  this advisory-service discrepancy remains disclosed.

The project may continue as source-only forensic research. Do not distribute an
installer until Windows protection classification, backend packaging, clean-VM,
evidence export/reporting, and required external/hardware tests are resolved.
