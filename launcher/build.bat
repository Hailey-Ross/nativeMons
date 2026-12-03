@echo off
rem Builds all of nativeMons into one ready-to-run folder (build-all.ps1), at low priority so the PC stays usable.
start "" /b /wait /low powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build-all.ps1"
set "RESULT=%errorlevel%"
if not "%RESULT%"=="0" echo. & echo Build failed.
echo.
pause
exit /b %RESULT%
