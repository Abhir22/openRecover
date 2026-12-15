# PhotoRec Benchmark

OpenRecover includes a process-isolated PhotoRec adapter. It searches for
`photorec_win.exe`/`photorec.exe` on Windows or `photorec` elsewhere, accepts an
explicit executable, requires regular executable/image files, creates an isolated
temporary output directory, uses direct arguments and null input/output streams,
and terminates the child after a caller-supplied timeout. Exit status and output
file paths are captured for later independent hashing and validation.

No PhotoRec executable exists on this machine or in the upstream source checkout,
so no comparison values were measured. `openrecover lab benchmark` reports real
availability rather than zero-valued or invented PhotoRec metrics.

Once PhotoRec is built or installed, place its executable on `PATH`, run
`openrecover lab generate`, then `openrecover lab benchmark`. Wiring an available
adapter run into the full hash/validation metric comparator remains unfinished.

