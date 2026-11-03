# Existing Project Audit

Audit date: 2026-11-04. Both upstream repositories were inspected in place and
were not modified.

## AndroidQF

- **Tree/version:** `androidqf/`, commit `961fc179d0f9b5280136cd95583c0423605fd69a`
  dated 2026-10-20. Entry point is `main.go`; a device-side collector has its own
  `android-collector/main.go` and Cobra command root.
- **Architecture:** Go host CLI, platform-specific ADB implementations, embedded
  platform assets, acquisition ZIP writer, and discrete modules. Modules include
  getprop, settings, processes, packages/APKs/APEX, file inventory, logs/logcat,
  dumpsys, bugreports, backup, temp files, root indicators, browser history,
  Magisk metadata, and init scripts. Archives contain acquisition state,
  command logs, and SHA-256 hashes.
- **Dependencies:** Go module currently declares Go 1.27.3; direct libraries
  include age, APK verifier, UUID, promptui, and streaming encryption. Builds also
  require its cross-compiled collector and ADB unless using bundled assets.
- **License:** MVT License 1.1, not Apache-2.0. Keep it process-separated and do
  not copy its implementation into OpenRecover. Distribution/legal review is
  required, especially for combined packaging.
- **Reusable capability:** invoke a known executable with explicit flags/serial,
  preserve its archive, ingest acquisition JSON/hash/command logs, and expose
  coverage as logical acquisition—not raw storage recovery.
- **Limitations:** USB debugging and user authorization are required. Android
  permissions, profiles, policies, OS version, and root status constrain results.
  `adb backup` is largely ineffective on modern Android. Existing root may enable
  specific modules, but AndroidQF does not create it. It does not provide generic
  decrypted raw internal storage or deleted-block recovery.
- **Local test status:** not run because Go is not installed. No prebuilt Windows
  AndroidQF executable was present in the inspected tree.

## TestDisk / PhotoRec

- **Tree/version:** `testdisk/`, commit `f9e57dc98be47a952078e6a7f54cb134bddfb141`
  dated 2026-10-25. Build definitions are Autoconf/Automake. Console PhotoRec is
  assembled around `src/photorec.c` and its CLI/main support; QPhotoRec is the Qt
  front end. TestDisk, `fidentify`, and PhotoRec are separate programs.
- **Architecture:** C disk/filesystem access plus signature-driven carving. The
  tree contains 353 `src/file_*.c` format-family handlers; the upstream README
  states more than 480 extensions/about 300 families. Filesystem support includes
  FAT, NTFS, ext, HFS/HFS+, UFS, XFS, exFAT, F2FS, APFS analysis, and others.
- **Dependencies:** platform/configuration dependent: curses, iconv/gettext,
  zlib, optional libjpeg, libewf, NTFS/NTFS-3G, ext2fs, and Qt for QPhotoRec.
- **License:** GPL-2.0. Do not link or copy PhotoRec code into Apache-2.0 crates.
  A separately invoked executable with clear license/source distribution is the
  recommended boundary.
- **Reusable capability:** command-line carving of acquired raw/EWF sources and a
  comparative baseline. OpenRecover should capture the exact command/version,
  isolate output, and independently hash and validate every result.
- **Limitations:** carving can lose original names/paths and produce false
  positives; fragmentation and missing metadata reduce recoverability. PhotoRec
  does not overcome Android encryption, TRIM, inaccessible blocks, or absent raw
  acquisition.
- **Local test status:** not built: this checkout has source only and its required
  Windows build/configuration dependencies are not installed. Therefore no claim
  is made that this current checkout works locally.

## Recommendation

Use adapters/subprocesses, immutable input paths, separate output directories,
captured versions and logs, and post-validation. OpenRecover's original scanners
remain independently testable and must never silently substitute a signature hit
for validated recovery.

