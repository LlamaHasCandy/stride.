@echo off
setlocal
pushd "%~dp0.."
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0test-release-acceptance.ps1" -VerifyWindowsConsent
set "stride_test_exit=%errorlevel%"
popd
echo.
echo Copy the JSON report above back to Codex. No personal browser profile was opened.
pause
exit /b %stride_test_exit%
