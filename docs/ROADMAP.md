# Roadmap

This release-focused roadmap complements `DEVELOPMENT_ROADMAP.md`.

1. Investigate the Windows protection detection using independent scanners,
   reproducible builds, symbol/toolchain analysis, and signed release candidates.
2. Replace the default icon, sign trusted artifacts, and complete interactive
   desktop workflow/accessibility tests beyond the passed startup smokes.
3. Produce and test NSIS packaging in a clean Windows VM without disabling
   security, only after the backend passes mandatory execution preflight.
4. Implement signed case report and recovered-file export with post-copy hashes.
5. Add cancellation/progress, migration/reopen/invalid-DB tests, large-result UI
   tests, accessibility review, and CPU/memory/disk measurements.
6. Validate ADB acquisition on authorized devices and removable media.
7. Continue deep BMFF, FAT/exFAT chain, fragmentation, and filesystem research.
