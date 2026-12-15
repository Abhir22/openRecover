# User Guide

## Safe start

Work only on evidence you are authorized to examine. Preserve the original and
scan a verified image or logical copy. OpenRecover does not root devices, unlock
bootloaders, bypass authentication, or write to source images.

## CLI workflow

1. Create a case with `openrecover cases create "Case name"`.
2. Inspect an image with `openrecover inspect IMAGE`.
3. Scan with `openrecover scan IMAGE --type jpeg --case-id ID --output DIRECTORY`.
4. Review structured output and `openrecover cases snapshot ID`.
5. Use `filesystem inspect` or `filesystem deleted` only within documented support.

Use `devices` to discover ADB state. Run `acquire` only after confirming lawful
authorization and understanding that it copies shared media only.

## Desktop workflow

Build the Rust CLI and desktop as shown in the README, then run `npm start` from
`apps/desktop`. Create or select a case in the sidebar. Dashboard, Images, Scan,
Recovered, and Reports use the selected case database. Devices and external tools
show actual backend responses; an unavailable message is a real limitation, not a
request to disable security.

The Lab screen generates synthetic evidence and must never be confused with real
case evidence. The Reports screen is a case snapshot preview, not a signed report.

## Interpreting results

A signature is only a candidate. Review structural validity, completeness,
decoder status, confidence, SHA-256, source offset, and limitations together.
`decoder_valid: null` means no decoder result was available; it is not success.

## Deleted items and folder paths

In **Scan**, choose a source folder or a discovered Recycle Bin and an output
folder outside the source, then run the scan. The case database must also be
outside the source being scanned. In **Images**, filter **Deleted / Trash**, **Cache**,
or **Carved** and search by filename or path. Each source path remains visible,
including files with identical contents. Original, observed source, and saved
paths are separate; **Show in Folder** opens the saved copy.

Each local scan creates a new `scan-...` directory in the output folder. Known
Recycle Bin paths are recreated below `restored`, for example
`C:\Pictures\Trip\photo.jpg` becomes `restored/C/Pictures/Trip/photo.jpg`.
Deleted folders with retained `$I` metadata preserve their child paths too.
Ordinary folder scans retain paths relative to the scanned folder. Unsafe
filename characters are encoded for export; exact known paths remain in the
case and `recovery-manifest.json`. Repeated scans preserve earlier output.

Carved media is saved under `carved` with source offsets. Raw signatures do not
reveal original names, parent folders, or whether the file was deleted. A cache,
orphaned thumbnail, or LOST.DIR file is not proof that an original is deleted.
JSON photo sidecars contain metadata, not the original photo bytes.

The scan reports unreadable files and files exceeding `--max-mib` (256 MiB by
default). Review warnings before treating a scan as complete. Raw containers are
scanned in chunks; the size setting bounds each carved candidate. Folder scans
currently export JPEG, PNG, MP4/MOV and HEIC/HEIF media, not arbitrary documents.

Android acquisition copies accessible trash/cache evidence into a separate
acquisition folder while retaining remote source paths. MediaStore queries and
directory access failures are reported. Rescan after connecting an authorized
device; older cases are preserved, but missing files already overwritten by an
older version cannot be reconstructed from database rows alone.

Recovery recreates available paths **inside the selected output folder**; it
does not move files back onto the source device. Permanently erased, overwritten,
trimmed, encrypted, or inaccessible data and missing folder metadata cannot be
guaranteed recoverable.
