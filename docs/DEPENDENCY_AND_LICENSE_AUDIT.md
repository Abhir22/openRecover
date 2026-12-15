# Dependency and License Audit

Audit date: 2026-11-04.

## npm

The final `npm audit --json` and textual `npm audit` runs report 0 findings across
736 packages. Earlier on the same date, the advisory service reported 29 moderate
findings through development-only Angular CLI/electron-builder chains such as
`glob`, `minimatch`, pacote/npm packaging helpers, and builder helpers. No lockfile
upgrade or forced audit fix explains the changed service response, so both results
are disclosed and the final zero snapshot is not treated as proof that the earlier
advisories were remediated.

`npm audit fix --force` was not used. Mitigation remains: build only trusted locked
source, isolate packaging, reject untrusted glob/build inputs, and re-run audits in
the release environment immediately before any future distribution.

## Rust

cargo-audit 0.22.2 scanned 97 locked packages against a 1,403-advisory RustSec
database current through 2026-11-03. Result: zero vulnerabilities and zero
informational warnings. Warning-denying Clippy also passes. Duplicate analysis
found miniz_oxide 0.8.9 and 0.9.1 through the PNG/image dependency chain.

## Licenses

OpenRecover source is Apache-2.0. Direct npm runtime dependencies are MIT,
Apache-2.0, or 0BSD; direct development dependencies are MIT or Apache-2.0. Cargo
metadata reports compatible permissive choices including Apache-2.0, MIT, BSD,
Zlib, 0BSD, Unlicense, Unicode-3.0, and LLVM-exception variants.

AndroidQF is MVT License 1.1 and TestDisk/PhotoRec is GPL-2.0. Their source remains
unmodified and process-separated. Neither is bundled. ADB, FFprobe, PhotoRec, and
AndroidQF are optional PATH/user-installed tools until a separate redistribution
review approves a specific binary build. FFmpeg licensing depends on its actual
configuration; no FFmpeg binary is distributed.

No known license violation was identified. A final installer must include the
notices file and license texts for the exact packaged dependency set.
