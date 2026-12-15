# Acquisition Test Results

Date: 2026-11-04.

- Mocked device discovery: authorized, unauthorized, offline, and multiple-device
  output passed.
- Mocked profile collection: manufacturer, model, codename, Android/API, security
  patch, fingerprint, ABI, USB state, and storage parsing passed.
- Mocked logical acquisition: explicit-authorization refusal passed; two shared
  media files were copied to a disposable directory, hashed, and reported.
- Real Android device: not tested; ADB is not installed and no authorized phone is
  connected.
- External SD card/card reader: not tested.
- AndroidQF: adapter remains planned; Go is missing and no executable is present.
- Existing images: read-only inspect/scan works; a separate image-copy acquisition
  command is not implemented.

