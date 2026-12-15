# Test Results

Test date: 2026-11-04. Tests are synthetic unit tests only—no SD card and no real
phone were used.

The workspace test suite covers bounded reads/EOF behavior, absolute source
offsets, JPEG recognition, malformed `ftyp` rejection, incomplete JPEG handling,
and mocked ADB authorization states. The first run exposed the absent MSVC linker;
the GNU Rust toolchain was selected. A subsequent scanner test exposed an
unbounded implausible BMFF box size and the scanner was corrected to reject boxes
over 256 MiB.

## Phase 2 synthetic laboratory

The deterministic combined image contains complete decoder-generated JPEG/PNG,
structural-only MP4/HEIF, and corrupt/truncated variants. On the 2026-11-04 run:

| Format | Eligible originals | Candidates | Structurally valid | Exact matches |
|---|---:|---:|---:|---:|
| JPEG | 1 | 2 | 1 | 1 |
| PNG | 1 | 2 | 1 | 1 |
| MP4 | 0 | 4 | 2 | 0 |
| HEIF | 0 | 2 | 2 | 0 |

Eligible exact recovery was 2/2 (100%). Four of ten signature candidates were
structurally invalid (40%). MP4/HEIF were excluded from eligible-media recovery
because their fixtures have structural containers but no decodable media. Two
HEIF candidates passed current shallow structural checks, demonstrating why deep
item parsing and decoding remain required.

The current workspace has twenty-one passing unit tests plus passing documentation
tests. They cover bounded reads, device states, JPEG entropy/stuffing/restarts,
truncation, BMFF extents/extended headers, laboratory exact hashes, fragment-order
gating, PhotoRec absence, and transactional case operations.

FFmpeg/FFprobe and PhotoRec are absent, so decoder and comparative recovery values
were not measured. No SD card or real phone was tested. Large-image throughput,
peak-memory measurement, filesystem deletion images, fuzzing, and genuine
fragment reconstruction remain unperformed.

Phase 8 additionally passed warning-denying Clippy and five Electron IPC security
tests. Angular strict type checking and production build pass. Electron
startup/reopen smoke passed twice in development and once from the unpacked
production shell. The shell package lacked its backend; packaging now rejects the
Windows-blocked backend, so installer and clean-VM tests remain blocked/not tested.

