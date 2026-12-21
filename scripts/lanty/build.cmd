@echo off
rem Builds Lanty on Windows. Usage: scripts\lanty\build.cmd [command...]
rem With no arguments it makes the release exe; otherwise it runs the given
rem command inside the build environment (e.g. build.cmd cargo test).
setlocal
if not defined LANTY_TOOLS set "LANTY_TOOLS=F:\My_Lab\Toolchains\lanty"
set "VSROOT=C:\Program Files\Microsoft Visual Studio\18\Community"
set "PATH=C:\Program Files (x86)\Microsoft Visual Studio\Installer;%PATH%"
call "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "RUSTUP_HOME=%LANTY_TOOLS%\rustup"
set "CARGO_HOME=%LANTY_TOOLS%\cargo"
set "NATIVE=%LANTY_TOOLS%\native\Library"
set "PATH=%CARGO_HOME%\bin;%LANTY_TOOLS%\bun\node_modules\.bin;%NATIVE%\bin;%PATH%"
rem The speech engine builds through a short folder link in LOCALAPPDATA.
set "LOCALAPPDATA=%LANTY_TOOLS%\tmp"
if not exist "%LOCALAPPDATA%" mkdir "%LOCALAPPDATA%"
set "VULKAN_SDK=%NATIVE%"
set "CMAKE_PREFIX_PATH=%NATIVE%"
set "CMAKE_GENERATOR=Ninja"
set "HANDY_VC_REDIST_DIRS=%VCToolsRedistDir%x64\Microsoft.VC145.CRT;%VCToolsRedistDir%x64\Microsoft.VC145.OpenMP"
cd /d "%~dp0..\.."
if "%~1"=="" goto release
%*
exit /b %ERRORLEVEL%
:release
bun run tauri build --no-bundle
exit /b %ERRORLEVEL%
