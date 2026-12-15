# Known Limitations

- Recovery is not guaranteed for encrypted, trimmed, overwritten, inaccessible,
  fragmented, or unsupported storage.
- JPEG and PNG exact recovery is demonstrated only on small contiguous synthetic
  fixtures. MP4/HEIF support remains conservative structural parsing.
- Fragment analysis is an evidence gate, not fragment reconstruction.
- FAT32/exFAT analysis is bounded to limited root deleted-entry metadata; chain and
  subdirectory traversal are absent. ext4/F2FS are identification-only.
- E01 and physical removable-media imaging are not implemented.
- Android acquisition is mock-tested only. It covers explicitly authorized shared
  media, not app-private/raw storage, rooting, bootloader changes, or bypasses.
- FFprobe and PhotoRec are absent on the test workstation, so their results are
  unmeasured. AndroidQF execution is not implemented.
- Case report export is currently a UI snapshot/JSON view, not a signed forensic
  report package.
- Automated development and unpacked-production startup smokes pass, but the
  prior unpacked shell omitted its backend. Valid packaging, signing, interactive
  workflow testing, progress streaming, cancellation, resumability, accessibility
  review, and localization are open.
- npm's final audit reports zero findings, but an earlier same-day service response
  reported twenty-nine moderate development/packaging findings without an
  intervening remediation. Re-audit in the eventual release environment.
- Windows malware protection blocks the unsigned optimized GNU Rust executable on
  this workstation. Release packaging and optimized performance therefore cannot
  be accepted until the binary is independently analyzed and the build/signing
  process is corrected without disabling protection.
