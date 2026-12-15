# Acquisition Methods

- Existing raw images: implemented, read-only.
- Authorized ADB identification and shared-media copying: implemented and
  mock-tested; real-device execution is not tested.
- AndroidQF: audited and adapter boundary documented; execution not implemented.
- PhotoRec: isolated adapter implemented; no executable is installed, so recovery
  comparison is unmeasured.
- E01 and read-only SD-card imaging: planned.

OpenRecover never roots, unlocks a bootloader, flashes, bypasses authentication,
or changes device settings. Logical ADB visibility is not physical acquisition.
Every future method must capture authorization, timestamps, method/tool versions,
logs, hashes, and immutable source identity.

