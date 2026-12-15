# Android Acquisition Architecture

Status: **partially implemented; mocked validation only**.

`device-manager` discovers ADB on `PATH`, reports its version, executes without a
shell with a 15-second timeout and one-MiB output caps, enumerates device states,
and builds normalized profiles from device properties and `df`. Capabilities are
derived from observed access and never from manufacturer names. Raw internal
access defaults to false.

`AdbLogicalProvider` requires explicit authorization, accepts a selected serial,
enumerates fixed shared-media roots (`DCIM`, `Pictures`, `Movies`, `Download`, and
`Android/media`), filters media extensions, pulls files into a separate directory,
hashes them, retains source paths, records failures/skips, and emits
`acquisition.json`. `openrecover acquire --device SERIAL --authorize` connects the
provider to case persistence.

This is logical shared-media acquisition. It is not physical acquisition and does
not overcome Android encryption, permissions, TRIM, app sandboxes, or inaccessible
storage.

