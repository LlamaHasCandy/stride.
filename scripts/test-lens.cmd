@echo off
setlocal
pushd "%~dp0.."
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0test-release-acceptance.ps1" -Checks UiAndLens
set "stride_test_exit=%errorlevel%"
popd
echo.
echo Your observations were saved as a JSON report in the project root.
pause
exit /b %stride_test_exit%
