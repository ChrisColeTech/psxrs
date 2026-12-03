Set-StrictMode -Version Latest

function Test-StageOwner([string]$Root, [string]$Path) {
    try {
        Assert-OwnedPath (Join-Path $Root 'dist') $Path
        $marker = Join-Path $Path '.psxrs-stage.json'
        Assert-NoLinks $marker
        $owner = Get-Content -LiteralPath $marker -Raw | ConvertFrom-Json
        return $owner.schema -eq 1 -and $owner.kind -eq 'psxrs-release-stage' -and
            $owner.root -eq [IO.Path]::GetFullPath($Root) -and
            $owner.name -eq [IO.Path]::GetFileName($Path)
    } catch { return $false }
}

function Get-CacheCandidates([string]$Root) {
    $target = Join-Path $Root 'target'
    Assert-NoLinks $target
    $bases = @($target)
    $own = Join-Path $target 'cargo-release'
    Assert-NoLinks $own
    if (Test-Path -LiteralPath (Join-Path $own '.psxrs-cargo.json')) {
        Assert-NoLinks (Join-Path $own '.psxrs-cargo.json')
        $owner = Get-Content -LiteralPath (Join-Path $own '.psxrs-cargo.json') -Raw | ConvertFrom-Json
        if ($owner.root -eq [IO.Path]::GetFullPath($Root)) { $bases += $own }
    }
    $triples = @('', 'x86_64-pc-windows-msvc', 'x86_64-pc-windows-gnu',
        'x86_64-pc-windows-gnullvm', 'aarch64-pc-windows-msvc')
    foreach ($base in $bases) {
        foreach ($triple in $triples) {
            foreach ($profile in 'debug', 'release') {
                $path = Join-Path (Join-Path $base $triple) $profile
                try { Assert-NoLinks (Join-Path $path '.cargo-lock') }
                catch { Write-Warning "preserved linked profile: $path"; continue }
                if (-not (Test-Path -LiteralPath (Join-Path $path '.cargo-lock'))) { continue }
                foreach ($name in 'incremental', '.fingerprint', 'deps', 'build') {
                    $cache = Join-Path $path $name
                    if (-not (Test-Path -LiteralPath $cache)) { continue }
                    try {
                        Assert-OwnedPath $target $cache
                        $files = @(Get-TreeFiles $cache)
                        $bytes = 0L
                        $latest = (Get-Item -LiteralPath $cache).LastWriteTimeUtc
                        foreach ($file in $files) {
                            $bytes += $file.Length
                            if ($file.LastWriteTimeUtc -gt $latest) { $latest = $file.LastWriteTimeUtc }
                        }
                        [pscustomobject]@{ Path=$cache; Bytes=[long]$bytes; Time=$latest; Kind='cargo cache' }
                    } catch { Write-Warning "preserved ${cache}: $_" }
                }
            }
        }
    }
    $dist = Join-Path $Root 'dist'
    if (Test-Path -LiteralPath $dist) {
        Assert-NoLinks $dist
        foreach ($stage in Get-ChildItem -LiteralPath $dist -Directory -Force) {
            if ($stage.Name -notmatch '^\.psxrs-stage-[0-9a-f]{32}$' -or
                -not (Test-StageOwner $Root $stage.FullName)) { continue }
            $owner = Get-Content -LiteralPath (Join-Path $stage.FullName '.psxrs-stage.json') -Raw |
                ConvertFrom-Json
            if (Get-Process -Id $owner.pid -ErrorAction SilentlyContinue) { continue }
            if (Test-Path -LiteralPath (Join-Path $stage.FullName 'previous')) { continue }
            try {
                $files = @(Get-TreeFiles $stage.FullName)
                $bytes = 0L
                foreach ($file in $files) { $bytes += $file.Length }
                [pscustomobject]@{ Path=$stage.FullName; Bytes=$bytes
                    Time=[datetime]$owner.created; Kind='owned stale stage' }
            } catch { Write-Warning "preserved stage: $_" }
        }
    }
}

function Get-PrunePlan([string]$Root, [double]$BudgetGB, [int]$KeepDays) {
    $candidates = @(Get-CacheCandidates $Root | Sort-Object Time,Path)
    $remaining = 0L
    foreach ($candidate in $candidates) { $remaining += $candidate.Bytes }
    $cutoff = [datetime]::UtcNow.AddDays(-$KeepDays)
    foreach ($candidate in $candidates) {
        $old = $candidate.Time -lt $cutoff
        if ($old -or ($candidate.Kind -eq 'cargo cache' -and $remaining -gt $BudgetGB * 1GB)) {
            $remaining -= $candidate.Bytes
            $candidate
        }
    }
}
