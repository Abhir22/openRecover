# Deleted File Analysis

Status: **partial and experimental**.

The normalized deleted-entry record contains filesystem type, retained name,
volume-relative `original_path`, `is_directory`, retained size, directory-entry
byte offset, first-data byte offset, extent-availability flag, and metadata status.
FAT32 entries beginning with `E5` and checksum-valid exFAT deleted file/stream/name
entry sets are recognized.

The parser follows bounded directory FAT chains and live subdirectories. exFAT
contiguous directories are followed when their stream metadata provides a valid
length. Offsets are computed from the data heap rather than assuming the root
directory starts at cluster 2. Retained FAT long filenames remain provisional;
`?` marks a lost short-name first character. Directory end markers, invalid
clusters and cycles prevent speculative traversal.

Deleted directories are listed, but their freed/reused contents are not traversed.
Allocation ownership, deleted file extents, timestamps, and fragment reconstruction
remain unavailable. `extent_information_available` is false: a first cluster alone
does not establish a recoverable file. Corrupt readable chains mark entries with
`incomplete_directory_chain`. Byte/count/depth limits return an explicit error.

This command lists metadata, not recovered file contents. Folder/Recycle Bin
scanning separately exports accessible media with known original paths below the
selected output directory; raw carving cannot recreate absent path metadata.

