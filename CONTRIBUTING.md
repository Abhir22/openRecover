# Contributing

Preserve evidence and upstream source trees. New acquisition code must be
read-only by default, require explicit authorization, retain offsets and hashes,
and never root, unlock, flash, bypass authentication, or silently change a
device. Treat all images and media as hostile input; bound allocations and
validate integer/offset arithmetic. Run `cargo fmt --all` and
`cargo test --workspace`. Document simulated, removable-media, and real-device
results separately. Apache-2.0 applies to original OpenRecover code; do not copy
MVT License or GPL-2.0 code into it.

