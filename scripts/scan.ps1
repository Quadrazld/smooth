# Lists what others have repaired since the last look: in the Smooth this one comes from, and in programs that do similar things.
#   powershell -ExecutionPolicy Bypass -File scripts\scan.ps1 [-Days 7] [-Full]
# It only reads public pages of GitHub, sends nothing about this computer, and starts nothing. What is found still has to be judged by somebody.
param([int]$Days = 7, [switch]$Full)
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$places = [ordered]@{
    'fursonek/smooth' = '.'                     # every repair counts, it is the same code
    'unchihugo/FluentFlyout' = 'media|flyout|volume|taskbar|cpu|memory|leak|crash|notif'
    'glzr-io/zebar' = 'cpu|memory|leak|crash|media|tray|battery|network'
    'amnweb/yasb' = 'cpu|memory|leak|crash|media|tray|battery|notif|taskbar'
    'TranslucentTB/TranslucentTB' = 'taskbar|crash|leak|explorer'
    'grapedjuice/aeri' = 'api|lyrics|queue|cache|server'
}
$since = (Get-Date).ToUniversalTime().AddDays(-$Days).ToString('yyyy-MM-ddTHH:mm:ssZ'); $all = 0
foreach ($p in $places.Keys) {
    $found = @()
    try {
        for ($page = 1; $page -le 8; $page++) {
            $c = @(Invoke-RestMethod "https://api.github.com/repos/$p/commits?since=$since&per_page=100&page=$page" -Headers @{ 'User-Agent' = 'scan' } -TimeoutSec 15 | ForEach-Object { $_ })
            $found += $c; if ($c.Count -lt 100) { break }
        }
    } catch { "${p}: could not be read ($($_.Exception.Message))"; continue }
    $repairs = @($found | ForEach-Object { [pscustomobject]@{ Id = $_.sha.Substring(0, 8); Text = ($_.commit.message -split "`n")[0] } } |
        Where-Object { $_.Text -match '\b(fix|fixes|fixed|bug|crash|leak|hang|freeze|slow|prevent|avoid|stop|wrong|broken|security|no longer|without|only)' -and $_.Text -match $places[$p] -and $_.Text -notmatch '^(Merge|chore|docs|build\(deps)' })
    $all += $repairs.Count
    "${p}: $($found.Count) changes, $($repairs.Count) that may matter"
    if ($Full) { $repairs | ForEach-Object { "  $($_.Id) $($_.Text)" } }
}
"Together: $all"
