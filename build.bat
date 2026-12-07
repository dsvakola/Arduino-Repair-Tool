@echo off
setlocal
cd /d "%~dp0"

echo.
echo === Arduino Repair Tool: build ===
echo.

echo [1/3] Installing packages with pnpm...
call pnpm install
if errorlevel 1 goto fail

echo.
echo [2/3] Building the application with pnpm tauri build...
call pnpm tauri build
if errorlevel 1 goto fail

echo.
echo [3/3] Collecting the files in the Release folder...
for /f "usebackq delims=" %%v in (`powershell -NoProfile -Command "(Get-Content 'src-tauri\tauri.conf.json' -Raw | ConvertFrom-Json).version"`) do set "VER=%%v"
if "%VER%"=="" goto fail

if not exist "Release" mkdir "Release"
copy /y "src-tauri\target\release\bundle\nsis\Arduino Repair Tool_%VER%_x64-setup.exe" "Release\ArduinoRepairTool_%VER%_Setup.exe"
if errorlevel 1 goto fail
copy /y "src-tauri\target\release\arduino-repair-tool.exe" "Release\ArduinoRepairTool_%VER%_Portable.exe"
if errorlevel 1 goto fail

echo.
echo Done. Files in the Release folder:
dir /b "Release"
echo.
pause
exit /b 0

:fail
echo.
echo The build failed. Read the messages above.
echo.
pause
exit /b 1
