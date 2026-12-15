# Troubleshooting

## Desktop cannot find the backend

Build the CLI with the stable GNU Rust toolchain. The desktop expects
`target/debug/openrecover.exe` from the workspace root. Alternatively set
`OPENRECOVER_CLI_PATH` to the absolute trusted executable path before launch.

## ADB, FFprobe, or PhotoRec is unavailable

Install the official tool, ensure its directory is on `PATH`, restart the desktop,
and verify the version from a terminal. Do not replace missing-tool errors with
mock output in a real case.

## Angular build reports `spawn EPERM`

The execution environment may forbid worker processes. Run the build in a normal
trusted terminal or grant only the build/test process permission to spawn workers.

## Case data is missing

The desktop database is stored in Electron's per-user application-data directory.
CLI commands use `openrecover.db` unless `--database` is supplied. Ensure both
interfaces point to the same database before expecting shared cases.

## A scan is slow or produces large files

Use the smallest defensible media type and candidate-size limit. Stop the process
if the source or destination is incorrect. User cancellation/resume is not yet
implemented; the desktop enforces a 120-second backend timeout.

## Result confidence seems lower than expected

Missing FFprobe, incomplete structure, truncation, or ambiguous BMFF evidence
reduces confidence by design. Do not manually raise confidence without new evidence.
