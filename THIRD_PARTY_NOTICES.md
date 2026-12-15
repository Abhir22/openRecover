# Third-Party Notices

OpenRecover is licensed under Apache License 2.0; see `LICENSE`.

The Rust dependency graph is locked in `Cargo.lock`. Cargo metadata reports
Apache-2.0, MIT, BSD-3-Clause, Zlib, 0BSD, Unlicense, Unicode-3.0, and
Apache-2.0-with-LLVM-exception license choices. Major runtime libraries include
Serde, Clap, Rusqlite/SQLite, SHA-2, image/png/jpeg codecs, Walkdir, and Thiserror.
Their copyright and full license texts are available from their package sources.

The desktop lockfile is `apps/desktop/package-lock.json`. Direct packages:

| Package family | License |
|---|---|
| Angular core/common/compiler/forms/platform-browser/router/build/CLI | MIT |
| Electron and electron-builder | MIT |
| RxJS and TypeScript | Apache-2.0 |
| tslib | 0BSD |
| zone.js | MIT |

Electron distributions also include Chromium, Node.js, and other components with
their own notices. The exact Electron distribution notices must be retained by
the packager. Electron 45.2.2 was obtained for local build and startup testing,
but no installer or redistributable package is approved by this audit.

External integrations are not included in the current package:

- AndroidQF: MVT License 1.1, `androidqf/LICENSE`.
- TestDisk/PhotoRec: GPL-2.0, `testdisk/COPYING`.
- Android Debug Bridge: user-installed Android SDK Platform-Tools.
- FFmpeg/FFprobe: user-installed; licensing depends on the selected build options.

Do not redistribute any external executable until its exact version, source offer,
notices, and redistribution obligations have been reviewed.
