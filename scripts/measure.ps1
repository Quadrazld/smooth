# Measures the copy of Smooth that is running, and the service of Windows that keeps notifications: what they write to the disk,
# Windows itself writes about 18 MB for every notification that comes, also without Smooth (measured 30 December 2026). So nothing
# may arrive while this runs; if it says that the service writes too much, look once more when it is quiet.
# how busy they are and whether they grow. Run it before a release, with an ordinary desktop and nobody using Smooth.
#   powershell -ExecutionPolicy Bypass -File scripts\measure.ps1 [-Seconds 45]
# It only reads, and ends with 1 if something is over its limit.
param([int]$Seconds = 45, [double]$WriteMB = 5, [double]$ServiceMB = 5, [double]$CpuPercent = 3, [double]$GrowMB = 15, [int]$GrowHandles = 100)
$ErrorActionPreference = 'Stop'
$cores = [Environment]::ProcessorCount
function Look {
    $service = (Get-CimInstance Win32_Service -Filter "Name LIKE 'WpnUserService%' AND State = 'Running'").ProcessId
    Get-CimInstance Win32_Process | Where-Object { $_.Name -eq 'smooth.exe' -or $service -contains $_.ProcessId } | ForEach-Object {
        [pscustomobject]@{ Id = $_.ProcessId; Name = $(if ($_.Name -eq 'smooth.exe') { 'Smooth' } else { 'Notification service' }); Write = [double]$_.WriteTransferCount
            Cpu = ([double]$_.KernelModeTime + [double]$_.UserModeTime) / 1e7; Memory = [double]$_.PrivatePageCount; Handles = [int]$_.HandleCount }
    }
}
$before = @(Look); $clock = [Diagnostics.Stopwatch]::StartNew()
if (-not ($before | Where-Object Name -eq 'Smooth')) { Write-Host 'Smooth is not running.'; exit 1 }
Start-Sleep $Seconds
$after = @(Look); $time = $clock.Elapsed.TotalSeconds; $bad = @()
foreach ($a in $after) {
    $b = $before | Where-Object Id -eq $a.Id
    if (-not $b) { continue }
    $write = ($a.Write - $b.Write) / 1MB * 60 / $time
    $cpu = ($a.Cpu - $b.Cpu) / $time / $cores * 100
    $grow = ($a.Memory - $b.Memory) / 1MB; $handles = $a.Handles - $b.Handles
    '{0} ({1}): writes {2:n2} MB a minute, processor {3:n2} %, memory {4:n0} MB ({5:+0.0;-0.0;0} MB), handles {6} ({7:+0;-0;0})' -f $a.Name, $a.Id, $write, $cpu, ($a.Memory / 1MB), $grow, $a.Handles, $handles
    $most = if ($a.Name -eq 'Smooth') { $WriteMB } else { $ServiceMB }
    if ($write -gt $most) { $bad += "$($a.Name) writes too much" }
    if ($a.Name -eq 'Smooth') {
        if ($cpu -gt $CpuPercent) { $bad += 'Smooth is too busy' }
        if ($grow -gt $GrowMB) { $bad += 'Smooth grows' }
        if ($handles -gt $GrowHandles) { $bad += 'Smooth leaves handles open' }
    }
}
# One that ended meanwhile is worth a look as well.
foreach ($b in $before) { if ($b.Name -eq 'Smooth' -and $after.Id -notcontains $b.Id) { $bad += "Smooth ($($b.Id)) ended" } }
if ($bad) { $bad | Select-Object -Unique | ForEach-Object { "TOO MUCH: $_" }; exit 1 }
'Everything is within its limits.'
