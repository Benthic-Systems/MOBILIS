@echo off
cd /d "%~dp0"
if /i "%~1"=="--desktop" goto :desktop
set "EXE=mobilis.exe"
if not exist "%EXE%" set "EXE=target\release\mobilis.exe"
if not exist "%EXE%" (
  echo mobilis.exe not found.
  echo Build it once with:  cargo build --release
  pause
  exit /b 1
)
start "MOBILIS Server" /MIN cmd /c "%EXE%" --server
timeout /t 2 /nobreak >nul
set "OPEN_PORT=%PORT%"
if "%OPEN_PORT%"=="" set "OPEN_PORT=8787"
start "" http://localhost:%OPEN_PORT%
echo MOBILIS is running at http://localhost:%OPEN_PORT%
echo Close the minimized "MOBILIS Server" window to stop it.
timeout /t 4 /nobreak >nul
exit /b

:desktop
call "%~dp0start-desktop.bat"
exit /b %ERRORLEVEL%
