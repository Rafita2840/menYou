<#
.SYNOPSIS
    Measures a running MenYou's idle memory and CPU (task T07, decision D6).

.DESCRIPTION
    Finds menyou.exe and its watchdog, waits for MenYou to settle, then samples
    for the given time. Prints the private working set (what Task Manager shows
    as "Memory") and the average CPU as a percent of the whole machine, as a
    table you can paste into a pull request.

    Leave the mouse and keyboard alone while it runs.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools/perf.ps1
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools/perf.ps1 -Seconds 120 -Settle 5
#>
param(
    [int]$Seconds = 60,
    [int]$Settle = 10
)

$ErrorActionPreference = 'Stop'

function Get-MenYou {
    Get-CimInstance Win32_Process -Filter "Name = 'menyou.exe'" |
        ForEach-Object {
            [pscustomobject]@{
                Id       = [int]$_.ProcessId
                Role     = if ($_.CommandLine -match '--watchdog') { 'watchdog' } else { 'menyou' }
            }
        }
}

# Private working set in bytes. The CIM class name is the same in every Windows language,
# unlike the performance counter names.
function Get-PrivateWorkingSet([int]$Id) {
    $row = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess = $Id"
    if ($row) { [double]$row.WorkingSetPrivate } else { [double]::NaN }
}

$found = @(Get-MenYou)
if ($found.Count -eq 0) {
    Write-Error 'menyou.exe is not running. Start it first (cargo run --release -p menyou).'
}

Write-Host "Found $($found.Count) process(es). Settling for $Settle s, then sampling for $Seconds s..."
Start-Sleep -Seconds $Settle

$cores = [Environment]::ProcessorCount
$start = @{}
foreach ($p in $found) {
    $start[$p.Id] = (Get-Process -Id $p.Id).TotalProcessorTime
}
$clock = [Diagnostics.Stopwatch]::StartNew()

# Sample memory every 5 s and keep the highest value.
$peak = @{}
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    foreach ($p in $found) {
        $ws = Get-PrivateWorkingSet $p.Id
        if (-not $peak.ContainsKey($p.Id) -or $ws -gt $peak[$p.Id]) { $peak[$p.Id] = $ws }
    }
    Start-Sleep -Seconds 5
}
$elapsed = $clock.Elapsed.TotalSeconds

$rows = foreach ($p in $found) {
    $proc = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
    if (-not $proc) { continue }
    $cpu = ($proc.TotalProcessorTime - $start[$p.Id]).TotalSeconds / ($elapsed * $cores) * 100
    [pscustomobject]@{
        Process = "$($p.Role) ($($p.Id))"
        MB      = $peak[$p.Id] / 1MB
        CPU     = $cpu
    }
}

$totalMb = ($rows | Measure-Object MB -Sum).Sum
$totalCpu = ($rows | Measure-Object CPU -Sum).Sum

Write-Host ''
Write-Host '| Process | Idle private memory | Idle CPU |'
Write-Host '|---|---|---|'
foreach ($r in $rows) {
    Write-Host ('| {0} | {1:N1} MB | {2:N3}% |' -f $r.Process, $r.MB, $r.CPU)
}
Write-Host ('| **Total** | **{0:N1} MB** | **{1:N3}%** |' -f $totalMb, $totalCpu)
Write-Host ''
Write-Host ("Measured over {0:N0} s on {1} logical processors. Budget (D6): under 30 MB and 0.1%; Phase 0 gate: under 15 MB." -f $elapsed, $cores)
