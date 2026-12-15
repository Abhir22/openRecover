# Advanced Fragment Analysis

Status: **experimental evidence gate**.

The fragment crate records regions, offsets, evidence, missing ranges, overlap or
overflow, and whether ordering is independently proven. It refuses arbitrary
concatenation and only marks reconstruction prerequisites satisfied when regions
are non-overlapping, complete, and ordered by evidence.

It does not yet consume FAT/exFAT cluster chains, JPEG entropy continuity, MP4
sample tables, or write reconstructed media. No complete fragmented recovery has
been demonstrated.

