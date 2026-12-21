@echo off
rem Builds Lanty on Windows. Usage: scripts\lanty\build.cmd [command...]
rem With no arguments it makes the release exe; otherwise it runs the given
rem command inside the build environment (e.g. build.cmd cargo test).
setlocal
rem LANTY_TOOLS: the folder with rustup, cargo, bun and native (CMake, Ninja,
rem Vulkan headers, glslc). Default: a Toolchains\lanty folder beside the
rem one that holds this repository.
if not defined LANTY_TOOLS set "LANTY_TOOLS=%~dp0..\..\..\..\Toolchains\lanty"
set "PATH=C:\Program Files (x86)\Microsoft Visual Studio\Installer;%PATH%"
rem The newest Visual Studio with the C++ tools.
for /f "usebackq delims=" %%i in (`vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSROOT=%%i"
if not defined VSROOT (echo Visual Studio with the C++ tools is needed & exit /b 1)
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
