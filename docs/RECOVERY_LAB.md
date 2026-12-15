# Controlled Recovery Laboratory

The laboratory is deterministic and uses only generated media. `lab generate`
creates decoder-encoded 8x6 JPEG and PNG files, structural-only MP4 and HEIF
containers, truncated/corrupt variants, a combined disposable image, and a JSON
manifest containing exact offsets, lengths, conditions, and SHA-256 hashes.

`lab run` scans the image independently for each format, carves only parser-known
extents, structurally validates each result, and compares offset plus SHA-256 with
eligible originals. MP4 and HEIF structural-only samples are deliberately not
eligible recovery originals because they contain no decodable media payload.

```powershell
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- lab generate
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- lab run
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- lab report
& $cargo +stable-x86_64-pc-windows-gnu run -p openrecover -- lab benchmark
```

Generated artifacts live below `tests/recovery-lab` and are ignored by Git. The
committed README and generator are the reproducible source. Fragmented cases and
peak-memory measurement remain future work.

