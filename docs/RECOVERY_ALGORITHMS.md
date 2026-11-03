# Recovery Algorithms

JPEG scanning recognizes SOI and searches a bounded candidate for EOI. Validation
parses marker lengths and SOF dimensions. PNG scanning recognizes the 8-byte
signature; validation walks bounded chunks, checks CRCs, extracts IHDR dimensions,
and requires IEND for completeness. MP4/HEIF use the ISO BMFF `ftyp` box with
plausible sizes; HEIF additionally requires a known compatible brand. The parser
walks top-level boxes with overflow and 256 MiB box limits.

These algorithms do not reconstruct fragmented extents. A BMFF signature alone
is classified conservatively. HIGH means structurally valid and complete in the
current parser, but decoder compatibility is `null` until FFmpeg-backed decoding
is added; consequently production policy may downgrade these prototype results.

