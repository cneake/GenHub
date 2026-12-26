@echo off
rem 切换控制台代码页到 UTF-8，避免 Rust/Node 输出的中文日志乱码
chcp 65001 >nul
echo Setting up MSVC environment...
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvarsall.bat" x64
echo.
echo Starting GenHub dev server...
cd /d "D:\codexhubcn\cc-switch-clone"
if exist node_modules\.vite (
  echo Clearing vite cache...
  rmdir /s /q node_modules\.vite
)
pnpm tauri dev
pause
