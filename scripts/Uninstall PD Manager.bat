@echo off
setlocal
set "UNINST_EXE=%LOCALAPPDATA%\Programs\PDManager\pd-uninstall.exe"
if exist "%UNINST_EXE%" (
  start "" "%UNINST_EXE%" --uninstall
  exit /b 0
)
set "SETUP_EXE=%~dp0..\installer\PD-Manager-Setup.exe"
if exist "%SETUP_EXE%" (
  start "" "%SETUP_EXE%" --uninstall
  exit /b 0
)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0uninstall-windows.ps1"
if errorlevel 1 (
  echo.
  echo Uninstall encountered an error. Check messages above.
  pause
  exit /b 1
)
echo.
echo PD Manager uninstalled.
pause
