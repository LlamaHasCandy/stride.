param([string]$ProjectDirectory=(Join-Path $PSScriptRoot '..'),[string]$Executable)
$ErrorActionPreference='Stop'
$project=[IO.Path]::GetFullPath($ProjectDirectory)
if(-not $Executable){$Executable=Join-Path $project 'target/x86_64-pc-windows-msvc/debug/stride-browser.exe'}
$exe=[IO.Path]::GetFullPath($Executable);if(-not(Test-Path -LiteralPath $exe)){throw 'Build the x64 development executable first, or pass -Executable.'}
$fixture=Join-Path $project ('build-tools/security-test-'+[guid]::NewGuid().ToString('N'))
$start=[Diagnostics.ProcessStartInfo]::new();$start.FileName=$exe;$start.Arguments='--security-readiness="'+$fixture+'"';$start.WorkingDirectory=$project;$start.UseShellExecute=$false;$start.CreateNoWindow=$true;$start.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
$process=[Diagnostics.Process]::Start($start);if(-not $process.WaitForExit(45000)){$process.Kill();throw 'Synthetic vault acceptance timed out.'}
$resultPath=Join-Path $fixture 'result.json';if(-not(Test-Path -LiteralPath $resultPath)){throw 'The native probe produced no report.'}
$report=Get-Content -LiteralPath $resultPath -Raw|ConvertFrom-Json
[pscustomobject]@{Executable=$exe;ExecutableSHA256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash;RunFromNormalWindowsSession='Run this script from your normal PowerShell, outside managed Codex. This script does not elevate, change account or bypass authentication.';Report=$report;Evidence=$resultPath}|ConvertTo-Json -Depth 8
if(-not $report.passed){throw 'Native vault acceptance failed. Existing personal profiles were not opened or changed.'}
