# Environment Setup

Observed on Windows on 2026-11-04:

| Tool | Status |
|---|---|
| Rust/Cargo | Installed during setup: Rust 1.99.1; GNU toolchain used |
| MinGW GCC | Present at `C:\MinGW\bin\gcc.exe` |
| Node/npm | 22.22.2 / 10.2.2 |
| Angular CLI | Installed, but `ng version` failed to resolve npm |
| Java/JDK | Temurin 17.0.17 |
| Python | 3.14.4 |
| Git | 2.39.1.windows.1 |
| Go | Missing |
| ADB | Missing |
| FFmpeg/FFprobe | Missing |
| SQLite CLI | Missing |

The default MSVC Rust target could not link because Visual C++ Build Tools were
absent. A minimal `stable-x86_64-pc-windows-gnu` toolchain was installed and uses
the existing MinGW compiler. Re-open a terminal to refresh Cargo on `PATH`, or use
the explicit commands in the root README. No global environment variables were
changed. Optional missing tools were not installed because the working CLI does
not yet require them; install Android platform-tools before `devices` is useful.

Run `powershell -ExecutionPolicy Bypass -File scripts/check-environment.ps1` for
a reproducible check. Linux is expected to use the normal stable toolchain.

