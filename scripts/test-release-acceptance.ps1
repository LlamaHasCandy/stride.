param(
    [string]$ProjectDirectory=(Join-Path $PSScriptRoot '..'),
    [string]$Executable,
    [switch]$VerifyWindowsConsent,
    [switch]$SkipUi,
    [ValidateSet('All','Extensions','Credentials','Affected','Lens','UiAndLens')][string]$Checks='All'
)
$ErrorActionPreference='Stop'
if($Checks -in @('Credentials','Affected') -and -not $VerifyWindowsConsent){throw 'Credential acceptance requires -VerifyWindowsConsent; no authentication result is inferred.'}
$project=[IO.Path]::GetFullPath($ProjectDirectory)
if(-not $Executable){
    $pointer=Join-Path $project 'validation/overhaul-unreleased/LATEST-ACCEPTANCE.json'
    if(Test-Path -LiteralPath $pointer){
        $candidate=Get-Content -LiteralPath $pointer -Raw|ConvertFrom-Json
        $Executable=[IO.Path]::GetFullPath((Join-Path $project $candidate.executable))
        if(-not $Executable.StartsWith(($project.TrimEnd('\')+'\'),[StringComparison]::OrdinalIgnoreCase)){throw 'Acceptance candidate must stay inside this workspace.'}
        if((Get-FileHash -LiteralPath $Executable -Algorithm SHA256).Hash -ne $candidate.sha256){throw 'Acceptance candidate hash changed; no stale or altered build was tested.'}
    }else{$Executable=Join-Path $project 'target/x86_64-pc-windows-msvc/debug/stride-browser.exe'}
}
$exe=[IO.Path]::GetFullPath($Executable)
$extension=Join-Path $project 'target/x86_64-pc-windows-msvc/debug/examples/extension_acceptance.exe'
foreach($file in @($exe,$extension)){if(-not(Test-Path -LiteralPath $file)){throw ('Build the current application and extension_acceptance example first: '+$file)}}
$evidence=Join-Path $project ('build-tools/release-acceptance-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $evidence|Out-Null
# Freeze the tested binaries so a concurrent development build cannot change
# executable identity between the import, UI, restart and verification stages.
$binaryDirectory=Join-Path $evidence 'binaries';New-Item -ItemType Directory -Path $binaryDirectory|Out-Null
$sourceExe=$exe;$sourceExtension=$extension
$exe=Join-Path $binaryDirectory 'Stride.exe';$extension=Join-Path $binaryDirectory 'extension_acceptance.exe'
Copy-Item -LiteralPath $sourceExe -Destination $exe
Copy-Item -LiteralPath $sourceExtension -Destination $extension
foreach($pair in @(@($sourceExe,$exe),@($sourceExtension,$extension))){if((Get-FileHash -LiteralPath $pair[0] -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $pair[1] -Algorithm SHA256).Hash){throw 'Acceptance binary snapshot verification failed.'}}
$results=@()
function Run-Acceptance([string]$Name,[string]$File,[string]$Arguments,[string]$ReportPath,[int]$TimeoutSeconds=60){
    $before=(Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash
    $start=[Diagnostics.ProcessStartInfo]::new();$start.FileName=$File;$start.Arguments=$Arguments;$start.WorkingDirectory=$project
    $start.UseShellExecute=$false;$start.CreateNoWindow=$true;$start.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden
    $start.RedirectStandardOutput=$true;$start.RedirectStandardError=$true
    $process=[Diagnostics.Process]::Start($start);$output=$process.StandardOutput.ReadToEndAsync();$errors=$process.StandardError.ReadToEndAsync()
    if(-not $process.WaitForExit($TimeoutSeconds*1000)){$process.Kill();$process.WaitForExit();$timedOut=$true}else{$timedOut=$false}
    [IO.File]::WriteAllText((Join-Path $evidence ($Name+'.stdout.txt')),$output.GetAwaiter().GetResult())
    [IO.File]::WriteAllText((Join-Path $evidence ($Name+'.stderr.txt')),$errors.GetAwaiter().GetResult())
    $after=(Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash
    if(Test-Path -LiteralPath $ReportPath){$report=Get-Content -LiteralPath $ReportPath -Raw|ConvertFrom-Json}else{$report=[pscustomobject]@{passed=$false;error='No report produced; native acceptance was not inferred.'}}
    [IO.File]::WriteAllText((Join-Path $evidence ($Name+'.json')),($report|ConvertTo-Json -Depth 14))
    [pscustomobject]@{name=$Name;passed=($report.passed -eq $true -and -not $timedOut -and $before -eq $after -and $process.ExitCode -eq 0);timedOut=$timedOut;exitCode=$process.ExitCode;executable=$File;sha256=$before;binaryUnchanged=($before -eq $after);report=$report}
}
if($Checks -eq 'All'){
    $import=Join-Path $project ('build-tools/import-acceptance-'+[guid]::NewGuid().ToString('N'))
    $results+=Run-Acceptance 'password-import' $exe ('--import-acceptance="'+$import+'"') (Join-Path $import 'result.json')
}
if($Checks -in @('All','Extensions','Affected')){
    $ext=Join-Path $project ('build-tools/extension-acceptance-'+[guid]::NewGuid().ToString('N'))
    $install=Run-Acceptance 'extensions-install' $extension ('--visible --fixture="'+$ext+'"') (Join-Path $ext 'install-result.json')
    $results+=$install
    if($install.passed){$results+=Run-Acceptance 'extensions-restart' $extension ('--visible --restart --fixture="'+$ext+'"') (Join-Path $ext 'restart-result.json')}
}
if(-not $SkipUi -and $Checks -in @('All','UiAndLens')){
    try {
        $ui=& (Join-Path $project 'scripts/smoke-ui.ps1') -Executable $exe -ProjectDirectory $project -VerifyRestart -TimeoutSeconds 100 -ReportOnly
        $uiText=$ui -join [Environment]::NewLine;[IO.File]::WriteAllText((Join-Path $evidence 'native-ui.json'),$uiText)
        $uiReport=$uiText|ConvertFrom-Json
        $results+=[pscustomobject]@{name='native-ui-restart';passed=($uiReport.Result.passed -eq $true -and $uiReport.Restart.passed -eq $true);report=$uiReport}
    } catch {$results+=[pscustomobject]@{name='native-ui-restart';passed=$false;error=$_.Exception.Message}}
}
if($VerifyWindowsConsent -and $Checks -notin @('Extensions','Lens')){
    Write-Host 'The synthetic credential test now opens TWO Windows verification prompts. CANCEL the first; APPROVE the second. Your PIN stays with Windows. Closing the test window records a failure.'
    $credential=Join-Path $project ('build-tools/credential-acceptance-'+[guid]::NewGuid().ToString('N'))
    $results+=Run-Acceptance 'windows-consent-fill' $exe ('--credential-acceptance="'+$credential+'"') (Join-Path $credential 'result.json') 260
}
if($Checks -in @('Lens','UiAndLens')){
    $lensRoot=Join-Path $project ('build-tools/lens-manual-'+[guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $lensRoot|Out-Null
    $profile=@{onboarding_complete=$true;credentials=@{enabled=$false};privacy=@{local_diagnostics=$true};lens=@{provider='google';capture_mode='page';review_before_sending=$false;question='What is shown in this image?'}}|ConvertTo-Json -Depth 5
    [IO.File]::WriteAllText((Join-Path $lensRoot 'profile.json'),$profile)
    $catalog=@{selected='default';show_picker=$false;profiles=@(@{id='default';name='Lens test (isolated)';icon='orbit'})}|ConvertTo-Json -Depth 5
    [IO.File]::WriteAllText((Join-Path $lensRoot 'profiles.json'),$catalog)
    $start=[Diagnostics.ProcessStartInfo]::new();$start.FileName=$exe;$start.Arguments='--profile=default';$start.WorkingDirectory=$project;$start.UseShellExecute=$false;$start.CreateNoWindow=$true;$start.WindowStyle=[Diagnostics.ProcessWindowStyle]::Normal
    $start.EnvironmentVariables['STRIDE_PROFILE_DIR']=$lensRoot
    $start.EnvironmentVariables['STRIDE_STARTUP_LOG']=Join-Path $lensRoot 'startup.log'
    Write-Host 'This opens a fresh, isolated Stride profile to test the new automatic-visible-page option. Clicking Lens explicitly sends the visible page to Google; there is no background capture.'
    Write-Host '1. Click Lens on the fresh new-tab page. Automatic capture is enabled for this test profile, so that click captures and sends the visible page to Google without dragging.'
    Write-Host '2. Keep results open, navigate the ORIGINAL tab to https://www.google.com, wait for its content, and click Lens. Click Lens again to replace the result. Check for an image/results and no added Google tab in the tab strip.'
    Write-Host 'Use signed-out Google Lens and synthetic/new-tab content only. Do not sign into a personal account for this test. If Google blocks the flow, report that result.'
    Write-Host 'Close the test browser when finished, then answer the questions below. These are user observations, not automatic server-delivery verification.'
    $manualProcess=[Diagnostics.Process]::Start($start)
    $first=(Read-Host 'Did Google Lens display the selected image and search results? (y/n/untested)').Trim().ToLowerInvariant()
    $second=(Read-Host 'Did website capture AND another capture work with the sidebar open and no extra Google tab? (y/n/untested)').Trim().ToLowerInvariant()
    $details='';if($first -notin @('y','yes') -or $second -notin @('y','yes')){$details=Read-Host 'Briefly describe the failure or blocked step (no private data)'}
    $results+=[pscustomobject]@{name='google-lens-manual';passed=($first -in @('y','yes') -and $second -in @('y','yes'));verificationLevel='user-observed';provider='google';firstSearch=$first;repeatedSearch=$second;details=$details;profile=$lensRoot;executable=$exe;sha256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash;scope='Manual signed-out Google Lens only; no claim about AI providers, arbitrary websites or all DPI values.'}
}
$summary=[pscustomobject]@{
    passed=(@($results|Where-Object{-not $_.passed}).Count -eq 0)
    applicationVersion=(Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
    sourceExecutable=$sourceExe
    selectedChecks=$Checks
    windowsConsentRequested=[bool]$VerifyWindowsConsent
    notRun=@($(if($Checks -ne 'All'){'Password CSV import'}),$(if(-not $VerifyWindowsConsent -or $Checks -in @('Extensions','Lens')){'Windows verification and vault-to-form fill'}),$(if($SkipUi -or $Checks -notin @('All','UiAndLens')){'Native UI and browser restart'}),$(if($Checks -notin @('All','Extensions','Affected')){'Extension APIs and restart'}))|Where-Object{$_}
    scope='Synthetic workspace data only. No personal profiles opened. Only checks explicitly recorded below are verified. User-observed Lens acceptance applies only to that provider/session. Native file-picker interaction, full browser password prompt UI, other live providers and physical ARM64 execution remain separate acceptance. Skipped checks are not accepted.'
    results=$results;evidence=$evidence
}
$json=$summary|ConvertTo-Json -Depth 16;[IO.File]::WriteAllText((Join-Path $evidence 'summary.json'),$json);$json
$rootReport=Join-Path $project ('stride-acceptance-'+[guid]::NewGuid().ToString('N')+'.json');[IO.File]::WriteAllText($rootReport,$json)
Write-Host ('Report also saved in the project root: '+$rootReport)
if(-not $summary.passed){Write-Warning 'Acceptance contains failures. Keep this report; no personal profile or release package was modified.'}
