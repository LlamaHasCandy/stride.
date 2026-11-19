param(
    [Parameter(Mandatory=$true)][int]$RootPid,
    [Parameter(Mandatory=$true)][string]$OutputCsv,
    [int]$Seconds = 60,
    [int]$IntervalSeconds = 1
)

# Captures the Stride app process and descendants (including msedgewebview2.exe).
# Run once per workload phase and preserve the CSV for the benchmark report.
$ErrorActionPreference = 'Stop'
$samples = [System.Collections.Generic.List[object]]::new()
$begin = Get-Date

for ($i = 0; $i -lt [Math]::Ceiling($Seconds / $IntervalSeconds); $i++) {
    $all = @(Get-CimInstance Win32_Process)
    $children = @{}
    foreach ($p in $all) {
        $parent = [int]$p.ParentProcessId
        if (-not $children.ContainsKey($parent)) { $children[$parent] = [System.Collections.Generic.List[int]]::new() }
        $children[$parent].Add([int]$p.ProcessId)
    }
    $pids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$pids.Add($RootPid)
    $queue = [System.Collections.Generic.Queue[int]]::new()
    $queue.Enqueue($RootPid)
    while ($queue.Count -gt 0) {
        $parent = $queue.Dequeue()
        if ($children.ContainsKey($parent)) {
            foreach ($child in $children[$parent]) { if ($pids.Add($child)) { $queue.Enqueue($child) } }
        }
    }

    $now = Get-Date
    foreach ($pidValue in $pids) {
        $p = Get-Process -Id $pidValue -ErrorAction SilentlyContinue
        if ($null -ne $p) {
            $cim = $all | Where-Object { [int]$_.ProcessId -eq $pidValue } | Select-Object -First 1
            $samples.Add([pscustomobject]@{
                Timestamp = $now.ToString('o')
                ElapsedSeconds = [Math]::Round(($now - $begin).TotalSeconds, 2)
                PID = $pidValue
                Name = $p.ProcessName
                ParentPID = if ($null -ne $cim) { [int]$cim.ParentProcessId } else { $null }
                WorkingSetBytes = [int64]$p.WorkingSet64
                PrivateBytes = [int64]$p.PrivateMemorySize64
                CpuSeconds = [double]$p.TotalProcessorTime.TotalSeconds
            })
        }
    }
    Start-Sleep -Seconds $IntervalSeconds
}

$samples | Export-Csv -NoTypeInformation -Path $OutputCsv
Write-Host "Wrote $($samples.Count) process samples to $OutputCsv"
Write-Host 'For CPU utilization, compare each process CpuSeconds delta against wall-clock delta and logical CPU count.'
