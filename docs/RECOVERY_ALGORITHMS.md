# Recovery Algorithms

JPEG scanning recognizes SOI and uses a bounded stateful marker parser for EOI.
The parser handles sized segments, SOF dimensions, SOS entropy data, stuffed
bytes, restart markers, malformed lengths, and truncation. PNG scanning recognizes the 8-byte
signature; validation walks bounded chunks, checks CRCs, extracts IHDR dimensions,
and requires IEND for completeness. MP4/HEIF use the ISO BMFF `ftyp` box with
plausible sizes; HEIF additionally requires a known compatible brand. The parser
walks top-level boxes with overflow and 256 MiB box limits.

These algorithms do not reconstruct fragmented extents. A BMFF signature alone
is classified conservatively. HIGH means structurally valid and complete in the
current parser. HIGH additionally requires successful optional FFprobe stream
validation; without FFprobe a complete structurally valid file remains MEDIUM.

