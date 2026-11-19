param([Parameter(Mandatory=$true)][string]$Executable,[string]$ProjectDirectory=(Join-Path $PSScriptRoot '..'),[ValidateSet(0,1,5,10)][int[]]$TabCounts=@(0,5,10),[int]$SampleSeconds=20,[int]$WarmupSeconds=90)
$ErrorActionPreference='Stop'
$project=[IO.Path]::GetFullPath($ProjectDirectory);$exe=[IO.Path]::GetFullPath($Executable)
$root=Join-Path $project ('build-tools\benchmark-'+[guid]::NewGuid().ToString('N'));New-Item -ItemType Directory -Path $root|Out-Null
# Keep this exact site list, power state, machine, runtime and window state for comparisons.
$sites=@('https://example.com/','https://www.wikipedia.org/','https://www.rust-lang.org/','https://www.mozilla.org/','https://www.microsoft.com/','https://www.python.org/','https://www.w3.org/','https://www.gnu.org/','https://www.kernel.org/','https://www.chromium.org/')
$results=[Collections.Generic.List[object]]::new()
function Navigation-Succeeded($report,[int]$count){if($count -eq 0){return $true};if(-not $report.navigation){return $false};$rows=@($report.navigation.PSObject.Properties);return $rows.Count -ge $count -and @($rows|Where-Object { $_.Value[0] -ne $true }).Count -eq 0}
foreach($count in $TabCounts){
    $profile=Join-Path $root ('tabs-'+$count);New-Item -ItemType Directory -Path $profile|Out-Null
    $token=[guid]::NewGuid().ToString('N');[IO.File]::WriteAllText((Join-Path $profile '.stride-benchmark'),$token)
    $urls=@(if($count -eq 0){'stride://newtab'}else{$sites|Select-Object -First $count})
    $data=@{onboarding_complete=$true;restore=$true;session=$urls;privacy=@{local_diagnostics=$true};performance=@{memory_saver=$true;inactive_minutes=1};preferences=@{search_engine='google'}}|ConvertTo-Json -Depth 8
    [IO.File]::WriteAllText((Join-Path $profile 'profile.json'),$data,[Text.UTF8Encoding]::new($false))
    $start=[Diagnostics.ProcessStartInfo]::new();$start.FileName=$exe;$start.WorkingDirectory=$project;$start.Arguments='--benchmark-run';$start.UseShellExecute=$false;$start.WindowStyle=[Diagnostics.ProcessWindowStyle]::Hidden;$start.CreateNoWindow=$true
    $start.EnvironmentVariables['STRIDE_PROFILE_DIR']=$profile;$start.EnvironmentVariables['STRIDE_BENCHMARK_TOKEN']=$token;$start.EnvironmentVariables['STRIDE_STARTUP_LOG']=Join-Path $profile 'startup.log'
    $watch=[Diagnostics.Stopwatch]::StartNew();$process=[Diagnostics.Process]::Start($start);$reportPath=Join-Path $profile 'benchmark.json';$report=$null
    try{
        while($watch.Elapsed.TotalSeconds -lt $WarmupSeconds -and -not $process.HasExited){
            if(Test-Path -LiteralPath $reportPath){$report=Get-Content -Raw -LiteralPath $reportPath|ConvertFrom-Json;if($report.error -or ($report.warmupComplete -and (Navigation-Succeeded $report $count))){break}}
            Start-Sleep -Milliseconds 300
        }
        if(Test-Path -LiteralPath $reportPath){$report=Get-Content -Raw -LiteralPath $reportPath|ConvertFrom-Json}
        if(-not $report.ready -or -not $report.warmupComplete -or -not (Navigation-Succeeded $report $count)){$results.Add([pscustomobject]@{Tabs=$count;Measured=$false;Error=if($report.error){$report.error}else{'Warmup/navigation failed or timed out; no browser resource result is claimed.'};Profile=$profile});break}
        $elapsed=$watch.Elapsed.TotalMilliseconds
        & ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $project 'scripts\measure.ps1')))) -RootPid $process.Id -OutputCsv (Join-Path $profile 'processes.csv') -Seconds $SampleSeconds|Out-Null
        $results.Add([pscustomobject]@{Tabs=$count;Measured=$true;ParentObservedWarmupMs=$elapsed;Report=$report;Profile=$profile})
    }catch{$results.Add([pscustomobject]@{Tabs=$count;Measured=$false;Error=$_.Exception.Message;Profile=$profile});break}finally{if(-not $process.HasExited){[void]$process.CloseMainWindow();if(-not $process.WaitForExit(5000)){$process.Kill()}}$process.Dispose()}
}
$summary=[pscustomobject]@{Executable=$exe;OS=[Environment]::OSVersion.VersionString;CpuCount=[Environment]::ProcessorCount;WindowState='Hidden';Sites=$sites;SampleSeconds=$SampleSeconds;FreshProfilePerScenario=$true;Results=$results;Artifacts=$root}
$summary|ConvertTo-Json -Depth 12|Tee-Object -FilePath (Join-Path $root 'summary.json')
