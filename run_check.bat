@echo off
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsall.bat" x64
cd /d D:\codexhubcn\cc-switch-clone\src-tauri
cargo check > D:\codexhubcn\cc-switch-clone\harness_check.log 2>&1
