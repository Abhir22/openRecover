# Release Checklist

OpenRecover is not release-ready until every mandatory item is checked.

- [x] Rust formatting passes.
- [x] Rust unit and documentation tests pass.
- [x] Angular strict type-check and production build pass.
- [x] Electron IPC allowlist tests pass.
- [x] Renderer has no Node integration or direct SQLite access.
- [x] External-tool and recovery limitations are documented.
- [x] Install and pass Clippy with warnings denied.
- [x] Run RustSec audit (zero findings across 97 locked packages).
- [x] Assess and disclose npm development/packaging advisories.
- [x] Pass two development and one unpacked-production startup readiness smokes.
- [x] Fail packaging closed when the optimized backend is absent or cannot run.
- [ ] Add signed, reproducible Electron packaging and installer tests.
- [ ] Perform an interactive desktop smoke test on each supported OS.
- [ ] Measure large-image throughput and peak memory.
- [ ] Test an authorized real Android device and removable SD card.
- [ ] Test FFprobe and PhotoRec integration with recorded tool versions.
- [x] Review dependency licenses and produce a distributable notices file.
- [ ] Resolve Windows protection classification of the optimized executable.
- [ ] Back up and restore a representative case database and referenced evidence.
- [ ] Obtain forensic workflow and security review sign-off.

Release decision: **NO-GO / prototype only**.
