@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Complete verification, with one consolidated report in scripts\build\reports.
if not "%~1"=="" goto USAGE
if not exist "%~dp0build.ps1" (
    echo [Craft Patterns] ERROR: Missing "%~dp0build.ps1".
    exit /b 1
)
powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0build.ps1" -Mode verify
exit /b %ERRORLEVEL%
:USAGE
echo Usage: scripts\build\check.cmd
exit /b 2
