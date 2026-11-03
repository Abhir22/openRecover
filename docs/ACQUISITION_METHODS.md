# Acquisition Methods

- Existing raw images: implemented, read-only.
- Authorized ADB identification: implemented; media copying is not yet wired.
- AndroidQF: audited and adapter boundary documented; execution not implemented.
- PhotoRec: audited and adapter boundary documented; execution not implemented.
- E01 and read-only SD-card imaging: planned.

OpenRecover never roots, unlocks a bootloader, flashes, bypasses authentication,
or changes device settings. Logical ADB visibility is not physical acquisition.
Every future method must capture authorization, timestamps, method/tool versions,
logs, hashes, and immutable source identity.

