<#
.SYNOPSIS
Prune recognized Cargo caches and marked stale release stages; preserve games and unknown paths.
.EXAMPLE
pwsh -File scripts/build/prune.ps1 -BudgetGB 5 -KeepDays 14 -WhatIf
#>
[CmdletBinding(SupportsShouldProcess)]
param(
    [ValidateRange(0, 100000)][double]$BudgetGB = 5,
    [ValidateRange(0, 36500)][int]$KeepDays = 14,
    [string]$Root = (Join-Path $PSScriptRoot '..\..')
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/paths.ps1"
. "$PSScriptRoot/process.ps1"
. "$PSScriptRoot/cache.ps1"
$Root = [IO.Path]::GetFullPath($Root)
Assert-NoLinks $Root
Assert-NoReleaseUsers $Root
$lock = $null
try {
    # A dry run must not even create a lock file or directory.
    if (-not $WhatIfPreference) { $lock = Open-ReleaseLock $Root }
    $plan = @(Get-PrunePlan $Root $BudgetGB $KeepDays)
    foreach ($entry in $plan) {
        Write-Host ("{0}: {1} ({2:N1} MiB)" -f $entry.Kind, $entry.Path, ($entry.Bytes / 1MB))
        if ($PSCmdlet.ShouldProcess($entry.Path, 'Remove recognized cache/stage')) {
            Remove-OwnedTree $Root $entry.Path
        }
    }
    Write-Host "Selected $($plan.Count) cache/stage directories; packages and unknown paths preserved."
} finally { if ($lock) { $lock.Dispose() } }
