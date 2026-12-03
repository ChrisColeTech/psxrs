Set-StrictMode -Version Latest

# The callbacks are also the fixture seam: tests inject failed compile/package/validation steps.
function Invoke-ReleaseTransaction([string]$Root, [scriptblock]$Compile,
    [scriptblock]$Assemble, [scriptblock]$Verify) {
    $dist = Join-Path $Root 'dist'
    Assert-OwnedPath $Root $dist
    $final = Join-Path $dist 'psxrs'
    Assert-OwnedPath $dist $final
    & $Compile
    $null = New-Item -ItemType Directory -Force -Path $dist
    $stage = Join-Path $dist ('.psxrs-stage-' + [guid]::NewGuid().ToString('N'))
    $null = New-Item -ItemType Directory -Path $stage
    [ordered]@{ schema=1; kind='psxrs-release-stage'; root=[IO.Path]::GetFullPath($Root)
        name=[IO.Path]::GetFileName($stage); pid=$PID; created=[datetime]::UtcNow.ToString('o') } |
        ConvertTo-Json | Set-Content -LiteralPath (Join-Path $stage '.psxrs-stage.json')
    $previous = Join-Path $stage 'previous'
    try {
        $payload = Join-Path $stage 'payload'
        & $Assemble $payload
        # Validate after an actual relocation to a path containing spaces.
        $relocated = Join-Path $stage 'relocated release'
        Move-Item -LiteralPath $payload -Destination $relocated
        & $Verify $relocated (Join-Path $stage 'smoke work')
        Assert-NoReleaseUsers $Root
        Assert-NoLinks $final
        if (Test-Path -LiteralPath $final) {
            $null = @(Get-TreeFiles $final)
            Move-Item -LiteralPath $final -Destination $previous
        }
        try { Move-Item -LiteralPath $relocated -Destination $final }
        catch {
            if (Test-Path -LiteralPath $previous) {
                Move-Item -LiteralPath $previous -Destination $final
            }
            throw
        }
        # Publication succeeded. The previous distribution is no longer the active release.
        if (Test-Path -LiteralPath $previous) {
            try { Remove-OwnedTree $stage $previous }
            catch { Write-Warning "published successfully; previous release cleanup deferred: $_" }
        }
        return $final
    } finally {
        if (-not (Test-Path -LiteralPath $previous) -and (Test-StageOwner $Root $stage)) {
            try { Remove-OwnedTree $dist $stage }
            catch { Write-Warning "stage cleanup deferred: $_" }
        } else {
            Write-Warning "retained rollback distribution at $previous; inspect before removal"
        }
    }
}
