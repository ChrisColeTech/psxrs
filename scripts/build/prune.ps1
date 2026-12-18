<#
.SYNOPSIS
Prune recognized Windows and macOS Cargo caches and marked stale release stages.
The budget covers all selected profiles together; games, executables and unknown paths stay.
.EXAMPLE
pwsh -File scripts/build/prune.ps1 -BudgetGB 5 -KeepDays 14 -WhatIf
.EXAMPLE
pwsh -File scripts/build/prune.ps1 -BudgetGB 0 -KeepDays 0
#>
[CmdletBinding(SupportsShouldProcess)]
param(
    [ValidateRange(0, 100000)][double]$BudgetGB = 5,
    [ValidateRange(0, 36500)][int]$KeepDays = 14,
    [string]$Root = (Join-Path $PSScriptRoot '../..')
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/paths.ps1"
. "$PSScriptRoot/process.ps1"
. "$PSScriptRoot/cache.ps1"
. "$PSScriptRoot/cleanup.ps1"
$Root = [IO.Path]::GetFullPath($Root)
Assert-NoLinks $Root
if (-not (Test-Path -LiteralPath (Join-Path $Root 'target')) -and
    -not @(Get-PrunePlan $Root $BudgetGB $KeepDays).Count) {
    Write-Host 'No cache or stale stage to prune.'
    return
}
Assert-NoReleaseUsers $Root
$lock = $null
try {
    # A dry run must not even create a lock file or directory.
    if (-not $WhatIfPreference) { $lock = Open-ReleaseLock $Root }
    $plan = @(Get-PrunePlan $Root $BudgetGB $KeepDays)
    $bytes = 0L
    foreach ($entry in $plan) { $bytes += $entry.Bytes }
    Invoke-DeletionPlan -Root $Root -Plan $plan -WhatIf:$WhatIfPreference
    Write-Host ('Selected {0} cache/stage directories ({1:N2} GiB logical); packages and unknown paths preserved.' -f
        $plan.Count, ($bytes / 1GB))
} finally { if ($lock) { $lock.Dispose() } }
