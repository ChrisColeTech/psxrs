<#
.SYNOPSIS
Build an optimized, self-contained Windows-x64 psxrs distribution (psxrs.exe, the launcher, beside
psxrs-build.exe); prune Cargo caches by default.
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
$llvm = [IO.Path]::GetFullPath($LlvmMingw)
Assert-NoLinks $root
Assert-NoLinks $llvm
Assert-NoReleaseUsers $root
if (-not $IsWindows) { throw 'release packaging requires Windows x64 and installed MSVC/Rust tools' }
foreach ($program in 'cargo', 'rustc', 'git') { $null = Get-Command $program -ErrorAction Stop }
$saved = Save-ReleaseEnvironment
$lock = $null
try {
    $crt = Get-CrtDirectory
    foreach ($file in @(Get-ToolchainFiles $llvm) + @((Join-Path $crt 'vcruntime140.dll'))) {
        Assert-NoLinks $file
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "missing prerequisite: $file" }
    }
    $version = Invoke-ReleaseTool (Join-Path $llvm 'bin/clang.exe') @('--version') $root
    $rust = Invoke-ReleaseTool 'rustc' @('-vV') $root
    if ($rust -notmatch 'host: x86_64-pc-windows-msvc') { throw "unsupported release Rust host: $rust" }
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
    $artifacts = Join-Path $target 'x86_64-pc-windows-msvc/release'
    $env:CARGO_INCREMENTAL = '0'
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL = '3'
    $env:CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS = 'false'
    $compile = {
        $arguments = @('build', '--release', '--locked', '--offline', '--jobs', "$Jobs",
            '--target-dir', $target, '--target', 'x86_64-pc-windows-msvc',
            '-p', 'cli', '-p', 'runtime_native', '--bin', 'psxrs-build', '--bin', 'native-run')
        Write-Host "cargo $($arguments -join ' ')"
        $output = Invoke-ReleaseTool 'cargo' $arguments $root 1800
        # the launcher: its own workspace and lock file, built into the same target folder so
        # psxrs.exe lands beside psxrs-build.exe
        $launcher = @('build', '--release', '--locked', '--offline', '--jobs', "$Jobs",
            '--manifest-path', (Join-Path $root 'launcher/Cargo.toml'),
            '--target-dir', $target, '--target', 'x86_64-pc-windows-msvc', '--bin', 'psxrs')
        Write-Host "cargo $($launcher -join ' ')"
        $output += Invoke-ReleaseTool 'cargo' $launcher $root 1800
        $output | Set-Content -LiteralPath (Join-Path $target 'release-build.log')
        Write-Host $output
    }
    $assemble = { param($destination)
        New-ReleasePackage $root $artifacts $llvm $crt $destination
    }
    $verify = { param($package, $scratch)
        Test-ReleasePackage $package $scratch
        Write-ReleaseManifest $root $package ($version + $rust)
        Test-ReleaseHashes $package
    }
    $published = Invoke-ReleaseTransaction $root $compile $assemble $verify
    Write-Host "Validated release: $published"
    Invoke-ReleaseCleanup -Root $root -KeepCache:$KeepCache
} finally {
    if ($lock) { $lock.Dispose() }
    Restore-ReleaseEnvironment $saved
}
