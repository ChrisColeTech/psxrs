<#
.SYNOPSIS
Build and validate dist/psxrs for Windows x64 or Apple silicon; prune Cargo caches by default.
.EXAMPLE
pwsh -File scripts/build/build.ps1 -KeepCache
#>
[CmdletBinding()]
param(
    [switch]$KeepCache,
    [ValidateRange(1, 4096)][int]$Jobs = [Environment]::ProcessorCount,
    [string]$LlvmMingw = 'D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw'
)
$ErrorActionPreference = 'Stop'
foreach ($module in 'paths', 'process', 'cache', 'cleanup', 'dependencies', 'package', 'verify', 'publish') {
    . (Join-Path $PSScriptRoot "$module.ps1")
}
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
Assert-NoLinks $root
if ($IsMacOS) {
    . "$PSScriptRoot/macos.ps1"
    $triple = 'aarch64-apple-darwin'
} elseif ($IsWindows) {
    $triple = 'x86_64-pc-windows-msvc'
    $llvm = [IO.Path]::GetFullPath($LlvmMingw)
    Assert-NoLinks $llvm
} else { throw 'release packaging requires Windows x64 or Apple silicon' }
Assert-NoReleaseUsers $root
foreach ($program in 'cargo', 'rustc', 'git') { $null = Get-Command $program -ErrorAction Stop }
$saved = Save-ReleaseEnvironment
$lock = $null
try {
    $rust = Invoke-ReleaseTool 'rustc' @('-vV') $root
    if ($rust -notmatch "(?m)^host: $triple\r?$") { throw "unsupported release Rust host: $rust" }
    if ($IsMacOS) {
        if ([Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -ne 'Arm64') {
            throw 'use native arm64 PowerShell for Apple silicon releases'
        }
        $runtime = Get-MacRuntime $root
        $version = Invoke-ReleaseTool '/usr/bin/xcrun' @('clang','--version') $root
        $env:PSXRS_HOST_REVISION = (Invoke-ReleaseTool 'git' @('rev-parse','HEAD') $root).Trim()
        $dirty = Invoke-ReleaseTool 'git' @('status','--porcelain=v1') $root
        $env:PSXRS_HOST_DIRTY = ([bool]$dirty.Trim()).ToString().ToLowerInvariant()
    } else {
        $crt = Get-CrtDirectory
        foreach ($file in @(Get-ToolchainFiles $llvm) + @((Join-Path $crt 'vcruntime140.dll'))) {
            Assert-NoLinks $file
            if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "missing prerequisite: $file" }
        }
        $version = Invoke-ReleaseTool (Join-Path $llvm 'bin/clang.exe') @('--version') $root
    }
    $lock = Open-ReleaseLock $root
    $target = Join-Path $root 'target/cargo-release'
    Assert-OwnedPath $root $target
    $marker = Join-Path $target '.psxrs-cargo.json'
    if (Test-Path -LiteralPath $target) {
        $null = Assert-OwnedCargoTarget $root
    } else {
        $null = New-Item -ItemType Directory -Path $target
        @{ schema=1; root=$root } | ConvertTo-Json | Set-Content -LiteralPath $marker
    }
    $artifacts = Join-Path $target "$triple/release"
    $env:CARGO_INCREMENTAL = '0'
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL = '3'
    $env:CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS = 'false'
    $compile = {
        $common = @('build', '--release', '--locked', '--offline', '--jobs', "$Jobs",
            '--target-dir', $target, '--target', $triple)
        $arguments = $common + @('-p', 'cli', '-p', 'runtime_native', '--bin', 'psxrs-build', '--bin', 'native-run')
        Write-Host "cargo $($arguments -join ' ')"
        $output = Invoke-ReleaseTool 'cargo' $arguments $root 1800
        # Separate launcher workspace and lock file; same output directory.
        $launcher = $common + @('--manifest-path', (Join-Path $root 'launcher/Cargo.toml'), '--bin', 'psxrs')
        Write-Host "cargo $($launcher -join ' ')"
        $output += Invoke-ReleaseTool 'cargo' $launcher $root 1800
        $output | Set-Content -LiteralPath (Join-Path $target 'release-build.log')
        Write-Host $output
    }
    $assemble = { param($destination)
        if ($IsMacOS) { New-MacReleasePackage $root $artifacts $runtime $destination }
        else { New-ReleasePackage $root $artifacts $llvm $crt $destination }
    }
    $verify = { param($package, $scratch)
        if ($IsMacOS) { Test-MacReleasePackage $package $scratch }
        else { Test-ReleasePackage $package $scratch }
        Write-ReleaseManifest $root $package ($version + $rust) $triple
        Test-ReleaseHashes $package
        if ($IsMacOS) {
            $manifest = Get-Content -LiteralPath "$package/release.json" -Raw | ConvertFrom-Json
            if ($manifest.commit -ne $env:PSXRS_HOST_REVISION -or
                $manifest.dirty.ToString() -ne $env:PSXRS_HOST_DIRTY) {
                throw 'checkout revision or dirty state changed during build'
            }
        }
    }
    $published = Invoke-ReleaseTransaction $root $compile $assemble $verify
    Write-Host "Validated release: $published"
    Invoke-ReleaseCleanup -Root $root -KeepCache:$KeepCache
    if ($IsMacOS -and -not $KeepCache) {
        $parent = Join-Path $root 'target'
        Assert-OwnedPath $root $parent
        if (-not (Get-ChildItem -LiteralPath $parent -Force | Select-Object -First 1)) {
            [IO.Directory]::Delete($parent, $false)
        }
    }
} finally {
    if ($lock) { $lock.Dispose() }
    Restore-ReleaseEnvironment $saved
}
