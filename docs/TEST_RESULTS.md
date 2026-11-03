# Test Results

Test date: 2026-11-04. Tests are synthetic unit tests only—no SD card and no real
phone were used.

The workspace test suite covers bounded reads/EOF behavior, absolute source
offsets, JPEG recognition, malformed `ftyp` rejection, incomplete JPEG handling,
and mocked ADB authorization states. The first run exposed the absent MSVC linker;
the GNU Rust toolchain was selected. A subsequent scanner test exposed an
unbounded implausible BMFF box size and the scanner was corrected to reject boxes
over 256 MiB.

Large-image throughput, deleted-file filesystem lab images, PNG fixtures,
complete/corrupt/fragmented MP4, HEIC fixtures, recovery-rate measurement, decoder
validation, and PhotoRec comparison remain unperformed. No recovery-rate claim is
made.

