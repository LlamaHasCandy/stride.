param(
    [string]$Executable = (Join-Path $PSScriptRoot '..\target\x86_64-pc-windows-msvc\debug\stride-browser.exe'),
    [string]$ProjectDirectory = (Join-Path $PSScriptRoot '..'),
    [switch]$Private,
    [switch]$VerifyRestart,
    [switch]$ReportOnly,
    [int]$TimeoutSeconds = 45
)
$ErrorActionPreference='Stop'
$projectPath=[IO.Path]::GetFullPath($ProjectDirectory)
$root=Join-Path $projectPath ('build-tools\ui-acceptance-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $root | Out-Null
$startInfo=New-Object Diagnostics.ProcessStartInfo
$startInfo.FileName=[IO.Path]::GetFullPath($Executable)
$startInfo.WorkingDirectory=Split-Path $startInfo.FileName
$startInfo.Arguments=if($Private){'--private --ui-self-test'}else{'--ui-self-test'}
$startInfo.UseShellExecute=$false
$startInfo.CreateNoWindow=$true
$startInfo.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
$startInfo.EnvironmentVariables['STRIDE_PROFILE_DIR']=$root
$startInfo.EnvironmentVariables['STRIDE_STARTUP_LOG']=Join-Path $root 'startup.log'
$process=[Diagnostics.Process]::Start($startInfo)
$exited=$process.WaitForExit($TimeoutSeconds*1000)
if(-not $exited){$process.Kill()}
$resultPath=Join-Path $root 'ui-test-result.json'
$result=if(Test-Path -LiteralPath $resultPath){Get-Content -Raw -LiteralPath $resultPath | ConvertFrom-Json}else{[pscustomobject]@{passed=$false;error='Native UI self-test did not finish before timeout.'}}
$restart=$null
if($VerifyRestart -and -not $Private -and $result.passed) {
    Copy-Item -LiteralPath $resultPath -Destination (Join-Path $root 'ui-test-initial.json')
    Remove-Item -LiteralPath $resultPath
    $startInfo.Arguments='--ui-self-test-restart'
    $process=[Diagnostics.Process]::Start($startInfo)
    if(-not $process.WaitForExit($TimeoutSeconds*1000)){$process.Kill()}
    $restart=if(Test-Path -LiteralPath $resultPath){Get-Content -Raw -LiteralPath $resultPath|ConvertFrom-Json}else{[pscustomobject]@{passed=$false;error='Restart test timed out.'}}
}
[pscustomobject]@{Private=[bool]$Private;Result=$result;Restart=$restart;ProfilePersisted=(Test-Path -LiteralPath (Join-Path $root 'profile.json'));Artifacts=$root} | ConvertTo-Json -Depth 6
if((-not $result.passed -or ($restart -and -not $restart.passed)) -and -not $ReportOnly){throw "Native UI acceptance failed; see the result and startup log above."}
