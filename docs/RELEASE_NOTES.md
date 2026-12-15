# OpenRecover 0.1.0 Release Notes — Unreleased

This build is a research prototype, not a public release candidate. Verified scope
includes existing-image inspection, contiguous synthetic JPEG/PNG recovery,
controlled laboratory metrics, local case persistence, limited filesystem
analysis, and a buildable secure desktop renderer.

Do not advertise guaranteed deleted-photo recovery, universal Android support,
physical acquisition, ext4/F2FS deletion recovery, or fragment reconstruction.

Release blocker: Windows malware protection rejects the unsigned optimized GNU
Rust executable. Electron development startup/reopen and unpacked production
startup pass, but the diagnostic unpacked shell omitted the blocked backend.
Packaging now fails closed. Installer, uninstall, upgrade, full workflows, and
clean-VM behavior are NOT TESTED.
