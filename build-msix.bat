@echo off
setlocal
cd /d "%~dp0"

echo.
echo === Arduino Repair Tool: Microsoft Store package (MSIX) ===
echo.

if exist "src-tauri\target\release\arduino-repair-tool.exe" goto pack

echo The release EXE is missing: building it first.
echo [1/2] Installing packages with pnpm...
call pnpm install
if errorlevel 1 goto fail
echo [2/2] Building the application with pnpm tauri build...
call pnpm tauri build --no-bundle
if errorlevel 1 goto fail

:pack
echo.
choice /c YN /n /m "Also make a self-signed test package to install on this PC? [Y/N] "
if errorlevel 2 (
  powershell -NoProfile -ExecutionPolicy Bypass -File "packaging\msix\make-msix.ps1"
) else (
  powershell -NoProfile -ExecutionPolicy Bypass -File "packaging\msix\make-msix.ps1" -TestSign
)
if errorlevel 1 goto fail

echo.
echo Done. Files in the Release folder:
dir /b "Release"
echo.
pause
exit /b 0

:fail
echo.
echo The MSIX build failed. Read the messages above.
echo.
pause
exit /b 1
