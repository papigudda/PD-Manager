@echo off
setlocal
set "SETUP_EXE=%~dp0..\installer\PD-Manager-Setup.exe"
if exist "%SETUP_EXE%" (
  start "" "%SETUP_EXE%"
  exit /b 0
)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0install-windows.ps1"
if errorlevel 1 (
  echo.
  echo Installation failed. Check messages above.
  pause
  exit /b 1
)
echo.
echo Done! Search "PD Manager" in Windows Search to launch.
pause
