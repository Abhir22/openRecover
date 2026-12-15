# Fragment Reconstruction Research

The `fragment-reconstruction` crate records candidate source regions, offsets,
structural evidence, missing regions, and whether ordering has been independently
proven. It sorts regions for reporting and rejects overflow/overlap. It explicitly
prohibits arbitrary concatenation when order is unknown or extents are missing.

The current module is an evidence gate, not a fragment recovery algorithm. It
does not yet query filesystem extents, infer JPEG entropy continuity, relate MP4
sample tables to `mdat`, or write reconstructed output. `reconstruction_attempted`
means only that supplied regions passed the prerequisite gate; decoder validation
would still be required before classifying output as recovered.

Future work should add read-only filesystem extent providers, JPEG restart/scan
continuity evidence, and MP4 sample/fragment offset mapping. Results with unknown
ordering must remain partial or unrecoverable.

