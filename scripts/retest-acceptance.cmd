@echo off
setlocal
pushd "%~dp0.."
echo This reruns only extension compatibility and Windows verification.
echo CANCEL the FIRST Windows verification prompt. APPROVE the SECOND.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0test-release-acceptance.ps1" -Checks Affected -VerifyWindowsConsent
set "stride_test_exit=%errorlevel%"
popd
echo.
echo The JSON report is saved automatically in the project root.
pause
exit /b %stride_test_exit%
