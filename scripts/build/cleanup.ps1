Set-StrictMode -Version Latest

function Assert-OwnedCargoTarget([string]$Root) {
    $target = Join-Path $Root 'target/cargo-release'
    Assert-OwnedPath (Join-Path $Root 'target') $target
    $marker = Join-Path $target '.psxrs-cargo.json'
    Assert-NoLinks $marker
    if (-not (Test-Path -LiteralPath $marker -PathType Leaf)) {
        throw "unowned build directory: $target"
    }
    $owner = Get-Content -LiteralPath $marker -Raw | ConvertFrom-Json
    if ($owner.schema -ne 1 -or $owner.root -ne [IO.Path]::GetFullPath($Root)) {
        throw "build-directory owner mismatch: $target"
    }
    return $target
}

function Invoke-DeletionPlan {
    [CmdletBinding(SupportsShouldProcess)]
    param([string]$Root, [object[]]$Plan)
    Assert-NoReleaseUsers $Root
    Assert-DeletionPlanIdle $Root @($Plan | ForEach-Object { $_.Path })
    foreach ($entry in $Plan) {
        Write-Host "$($entry.Kind): $($entry.Path)"
        if ($PSCmdlet.ShouldProcess($entry.Path, 'Remove validated idle tree')) {
            Remove-OwnedTree $Root $entry.Path
        }
    }
}

# Called only after Invoke-ReleaseTransaction returns a validated, published distribution.
function Invoke-ReleaseCleanup([string]$Root, [switch]$KeepCache) {
    if ($KeepCache) { return }
    $owned = Assert-OwnedCargoTarget $Root
    $plan = @([pscustomobject]@{ Path=$owned; Kind='owned Cargo target' })
    $plan += @(Get-PrunePlan $Root 0 0 | Where-Object {
        $_.Path -ne $owned -and -not (Test-Within $owned $_.Path)
    })
    Invoke-DeletionPlan -Root $Root -Plan $plan
}
