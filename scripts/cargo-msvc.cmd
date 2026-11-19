@echo off
setlocal
set "STRIDE_VS_ROOT=%ProgramFiles%\Microsoft Visual Studio\2022\Community"
if exist "%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" (
  for /f "usebackq delims=" %%I in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "STRIDE_VS_ROOT=%%I"
)
if not exist "%STRIDE_VS_ROOT%\VC\Auxiliary\Build\vcvarsall.bat" (
  echo Visual Studio C++ Build Tools are required. 1>&2
  exit /b 1
)
call "%STRIDE_VS_ROOT%\VC\Auxiliary\Build\vcvarsall.bat" %1 >nul
if errorlevel 1 exit /b %errorlevel%
if not defined STRIDE_CARGO set "STRIDE_CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
"%STRIDE_CARGO%" %2 %3 %4 %5 %6 %7 %8 %9
exit /b %errorlevel%
