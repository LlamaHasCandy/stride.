param([string]$ProjectDirectory=(Join-Path $PSScriptRoot '..'),[switch]$Visible)
$ErrorActionPreference='Stop'
$project=[IO.Path]::GetFullPath($ProjectDirectory)
$target=Join-Path $project 'target/x86_64-pc-windows-msvc/debug'
$exe=Join-Path $target 'stride-browser.exe'
$feature=Join-Path $target 'examples/feature_probe.exe'
$credential=Join-Path $target 'examples/credential_probe.exe'
foreach($file in @($exe,$feature,$credential)){if(-not(Test-Path -LiteralPath $file)){throw ('Build the x64 development application and examples first: '+$file)}}
$evidence=Join-Path $project ('build-tools/native-overhaul-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $evidence|Out-Null
function Run-Probe([string]$Name,[string]$File,[string]$Arguments,[string]$ReportPath=''){
    $start=[Diagnostics.ProcessStartInfo]::new();$start.FileName=$File;$start.Arguments=$Arguments;$start.WorkingDirectory=$project;$start.UseShellExecute=$false;$start.CreateNoWindow=$true;$start.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden;$start.RedirectStandardOutput=$true;$start.RedirectStandardError=$true
    $process=[Diagnostics.Process]::Start($start);$stdout=$process.StandardOutput.ReadToEndAsync();$stderr=$process.StandardError.ReadToEndAsync()
    if(-not $process.WaitForExit(40000)){$process.Kill();return [pscustomobject]@{name=$Name;passed=$false;error='Native probe timed out; no pass inferred.'}}
    $output=$stdout.GetAwaiter().GetResult();$diagnostics=$stderr.GetAwaiter().GetResult();[IO.File]::WriteAllText((Join-Path $evidence ($Name+'.stdout.txt')),$output);[IO.File]::WriteAllText((Join-Path $evidence ($Name+'.stderr.txt')),$diagnostics)
    if($ReportPath -and (Test-Path -LiteralPath $ReportPath)){$json=[IO.File]::ReadAllText($ReportPath)}else{$json=($output -split '[\r\n]+'|Where-Object{$_ -match '^\{.*\}$'}|Select-Object -Last 1)}
    if(-not $json){return [pscustomobject]@{name=$Name;passed=$false;exitCode=$process.ExitCode;error='Probe produced no JSON report.'}}
    try{$report=$json|ConvertFrom-Json;[IO.File]::WriteAllText((Join-Path $evidence ($Name+'.json')),$json);return [pscustomobject]@{name=$Name;passed=($report.passed -eq $true);exitCode=$process.ExitCode;report=$report}}catch{return [pscustomobject]@{name=$Name;passed=$false;error='Probe report could not be decoded.'}}
}
$flag=if($Visible){'--visible'}else{''}
$results=@()
$results+=Run-Probe 'webview-apis' $feature $flag
$results+=Run-Probe 'credential-world' $credential $flag
$security=Join-Path $project ('build-tools/security-test-'+[guid]::NewGuid().ToString('N'))
$results+=Run-Probe 'vault-storage' $exe ('--security-readiness="'+$security+'"') (Join-Path $security 'result.json')
$isolation=Join-Path $project ('build-tools/isolation-'+[guid]::NewGuid().ToString('N'))
$results+=Run-Probe 'profile-cookies' $exe ('--isolation-probe="'+$isolation+'"') (Join-Path $isolation 'result.json')
$summary=[pscustomobject]@{passed=(@($results|Where-Object{-not $_.passed}).Count -eq 0);authenticationPromptTested=$false;scope='Synthetic workspace fixtures only; no personal profiles opened. Native probes do not prove live Lens provider compatibility, full extension API compatibility, or Windows Hello consent.';binaries=@($exe,$feature,$credential)|ForEach-Object{[pscustomobject]@{path=$_;sha256=(Get-FileHash -LiteralPath $_ -Algorithm SHA256).Hash}};results=$results;evidence=$evidence}
$json=$summary|ConvertTo-Json -Depth 12;[IO.File]::WriteAllText((Join-Path $evidence 'summary.json'),$json);$json
if(-not $summary.passed){Write-Warning 'Some native checks failed. Preserve this report; existing browser data was not changed.'}
