@echo off
cd /d "%~dp0"
set "EXE=mobilis.exe"
if not exist "%EXE%" set "EXE=target\release\mobilis.exe"
if not exist "%EXE%" (
  echo mobilis.exe not found.
  echo Build it once with:  cargo build --release
  pause
  exit /b 1
)
start "" "%EXE%"
exit /b