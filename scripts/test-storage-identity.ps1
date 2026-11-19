param([Parameter(Mandatory=$true)][string]$Executable,[string]$ProjectDirectory=(Join-Path $PSScriptRoot '..'))
$ErrorActionPreference='Stop'
$project=[IO.Path]::GetFullPath($ProjectDirectory)
$executablePath=[IO.Path]::GetFullPath($Executable)
$fixture=Join-Path $project ('build-tools\identity-native-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixture | Out-Null
$checks=[Collections.Generic.List[string]]::new()
function Assert-Identity($condition,[string]$label){if(-not $condition){throw $label};$checks.Add($label)}
function Run-Migration([string]$local,[string]$override=''){
    $start=[Diagnostics.ProcessStartInfo]::new()
    $start.FileName=$executablePath;$start.Arguments='--migrate-storage';$start.UseShellExecute=$false
    $start.WorkingDirectory=Split-Path $executablePath;$start.CreateNoWindow=$true
    $start.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
    $start.RedirectStandardOutput=$true;$start.RedirectStandardError=$true
    $start.EnvironmentVariables['LOCALAPPDATA']=$local
    $start.EnvironmentVariables.Remove('STRIDE_PROFILE_DIR')
    $start.EnvironmentVariables.Remove('STRIDE_STARTUP_LOG')
    # A retired variable must never redirect storage or recreate its old destination.
    $start.EnvironmentVariables['AIRFLIGHT_PROFILE_DIR']=Join-Path $local 'AirFlight Browser'
    if($override){$start.EnvironmentVariables['STRIDE_PROFILE_DIR']=$override}
    $process=[Diagnostics.Process]::Start($start)
    if(-not $process.WaitForExit(45000)){$process.Kill();throw 'Migration probe timed out.'}
    $out=$process.StandardOutput.ReadToEnd();$errorText=$process.StandardError.ReadToEnd()
    if($override){Assert-Identity ($process.ExitCode -ne 0) 'retired explicit override is rejected';return}
    if($process.ExitCode -ne 0){throw ('Migration probe failed: '+$errorText)}
    $result=$out|ConvertFrom-Json
    Assert-Identity ($result.root -eq (Join-Path $local 'Stride')) 'native launch selects canonical Stride root'
    Assert-Identity ($result.applicationId -eq 'Stride.Browser') 'native launch reports Stride application identity'
}
function Write-Fixture([string]$root,[string]$name){
    New-Item -ItemType Directory -Force -Path (Join-Path $root 'WebView2'),(Join-Path $root 'NewTabAssets') | Out-Null
    [IO.File]::WriteAllText((Join-Path $root 'profile.json'),'{"theme":"system","bookmarks":[],"history":[]}')
    [IO.File]::WriteAllText((Join-Path $root 'WebView2\synthetic-storage'),$name)
    [IO.File]::WriteAllBytes((Join-Path $root 'vault-key.dpapi'),[byte[]](1,7,3,9))
    [IO.File]::WriteAllText((Join-Path $root 'NewTabAssets\synthetic-image'),$name)
}
try {
    $fresh=Join-Path $fixture 'fresh';New-Item -ItemType Directory -Path $fresh | Out-Null
    Run-Migration $fresh;Run-Migration $fresh
    foreach($name in @('AirFlight','AirFlight Browser','AirFlight-Wry-Test')){Assert-Identity (-not(Test-Path -LiteralPath (Join-Path $fresh $name))) ('fresh/repeated launch does not create '+$name)}
    Run-Migration $fresh (Join-Path $fresh 'AirFlight')
    $adopt=Join-Path $fixture 'adopt';$legacy=Join-Path $adopt 'AirFlight';Write-Fixture $legacy 'synthetic legacy runtime'
    $before=(Get-FileHash -LiteralPath (Join-Path $legacy 'profile.json')).Hash
    Run-Migration $adopt;Run-Migration $adopt
    Assert-Identity ((Get-FileHash -LiteralPath (Join-Path $adopt 'Stride\profile.json')).Hash -eq $before) 'legacy profile content is preserved in canonical root'
    Assert-Identity ((Get-FileHash -LiteralPath (Join-Path $legacy 'profile.json')).Hash -eq $before) 'legacy source remains intact for recovery'
    Assert-Identity ((Get-FileHash -LiteralPath (Join-Path $adopt 'Stride\vault-key.dpapi')).Hash -eq (Get-FileHash -LiteralPath (Join-Path $legacy 'vault-key.dpapi')).Hash) 'protected-key bytes are copied unchanged without decryption'
    $conflict=Join-Path $fixture 'conflict';Write-Fixture (Join-Path $conflict 'Stride') 'current runtime';Write-Fixture (Join-Path $conflict 'AirFlight') 'legacy runtime'
    $cef=Join-Path $conflict 'AirFlight Browser\CEF';New-Item -ItemType Directory -Force -Path $cef | Out-Null
    [IO.File]::WriteAllText((Join-Path $cef 'synthetic-storage'),'separate synthetic CEF store')
    Run-Migration $conflict;Run-Migration $conflict
    $catalog=Get-Content -Raw -LiteralPath (Join-Path $conflict 'Stride\profiles.json')|ConvertFrom-Json
    Assert-Identity ($catalog.profiles.Count -eq 2 -and $catalog.selected -eq 'default') 'repeated migration imports once and preserves current selection'
    Assert-Identity ([IO.File]::ReadAllText((Join-Path $conflict 'Stride\WebView2\synthetic-storage')) -eq 'current runtime') 'existing WebView2 store is not overwritten'
    $recovered=$catalog.profiles | Where-Object id -ne 'default'
    Assert-Identity ([IO.File]::ReadAllText((Join-Path $conflict ('Stride\Profiles\'+$recovered.id+'\WebView2\synthetic-storage'))) -eq 'legacy runtime') 'legacy WebView2 profile is recovered independently'
    Assert-Identity ([IO.File]::ReadAllText((Join-Path $conflict 'Stride\LegacyCef\synthetic-storage')) -eq 'separate synthetic CEF store') 'CEF storage is preserved separately from WebView2'
    [pscustomobject]@{Passed=$true;Checks=$checks;Fixtures=$fixture;Executable=$executablePath}|ConvertTo-Json -Depth 5
} catch {
    [pscustomobject]@{Passed=$false;Checks=$checks;Fixtures=$fixture;Error=$_.Exception.Message}|ConvertTo-Json -Depth 5
    throw
}
