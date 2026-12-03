@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "MODE=%~1"
if not defined MODE set "MODE=release"
if not "%~2"=="" goto USAGE
if /i "%MODE%"=="release" goto RUN
if /i "%MODE%"=="local" goto RUN
if /i "%MODE%"=="debug" goto RUN
if /i "%MODE%"=="check" goto RUN
if /i "%MODE%"=="test" goto RUN
goto USAGE
:RUN
if not exist "%~dp0build.ps1" (
    echo [Craft Patterns] ERROR: Missing "%~dp0build.ps1".
    exit /b 1
)
powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0build.ps1" -Mode "%MODE%"
exit /b %ERRORLEVEL%
:USAGE
echo Usage: scripts\build\build.cmd [release^|local^|debug^|check^|test]
exit /b 2
