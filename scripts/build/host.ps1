<#
.SYNOPSIS
Build only the development Win32 host in ordinary target; print exact image identity.
.EXAMPLE
pwsh -File scripts/build/host.ps1 -Packages target/packages/tetris-slots
#>
[CmdletBinding()]
param([string[]]$Packages = @())
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/host_tools.ps1"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if (-not (Test-Path -LiteralPath $root -PathType Container)) { throw "missing checkout: $root" }
$packages = @($Packages | ForEach-Object {
    if ([IO.Path]::IsPathRooted($_)) { $_ } else { Join-Path $root $_ }
})
$revision = (Invoke-ReleaseTool 'git' @('rev-parse', 'HEAD') $root).Trim()
$dirty = -not [string]::IsNullOrWhiteSpace((Invoke-ReleaseTool 'git' @('status', '--porcelain') $root))
$rust = (Invoke-ReleaseTool 'rustc' @('-vV') $root).Trim()
$saved = Save-ReleaseEnvironment
try {
    $env:PSXRS_HOST_REVISION = $revision
    $env:PSXRS_HOST_DIRTY = $dirty.ToString().ToLowerInvariant()
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL = '3'
    $env:CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS = 'false'
    $compile = { param($target, $artifact)
        $arguments = @('build', '--release', '--locked', '--offline', '--target-dir', $target,
            '--target', 'x86_64-pc-windows-msvc', '-p', 'cli', '--bin', 'psxrs-build')
        Write-Host "cargo $($arguments -join ' ')"
        Write-Host (Invoke-ReleaseTool 'cargo' $arguments $root 1800)
    }
    $identify = { param($artifact)
        Invoke-ReleaseTool $artifact @('identity') $root | ConvertFrom-Json
    }
    $result = Invoke-HostBuild $root $packages $compile $identify
    $result['rust_compiler'] = $rust
    $result | ConvertTo-Json -Depth 8
} finally {
    Restore-ReleaseEnvironment $saved
}
