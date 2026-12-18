Set-StrictMode -Version Latest

function Get-ToolchainFiles([string]$Llvm) {
    $names = @('clang.exe', 'ld.lld.exe', 'llvm-dlltool.exe', 'llvm-readobj.exe',
        'llvm-objcopy.exe', 'llvm-nm.exe', 'mingw32-common.cfg',
        'x86_64-pc-windows-gnu.cfg', 'x86_64-w64-windows-gnu.cfg')
    foreach ($name in $names) { Join-Path $Llvm "bin/$name" }
    foreach ($file in Get-ChildItem -LiteralPath (Join-Path $Llvm 'bin') -File) {
        if ($file.Name -match '^clang-[0-9]+\.exe$') { $file.FullName }
    }
    Join-Path $Llvm 'LICENSE.TXT'
    foreach ($directory in 'include', 'x86_64-w64-mingw32', 'lib/clang') {
        foreach ($file in Get-TreeFiles (Join-Path $Llvm $directory)) {
            if ($file.FullName -notmatch '([\\/]linux[\\/]|-(i386|aarch64|armv7)|[.]pdb$|[.]?asan|[.]?tsan|[.]?msan|fuzzer|memprof)') {
                $file.FullName
            }
        }
    }
}

function Copy-ReleasePayload([string]$Root, [string]$Artifacts, [string]$Destination, [string]$Suffix) {
    $null = New-Item -ItemType Directory -Force -Path $Destination
    foreach ($name in 'psxrs', 'psxrs-build', 'native-run') {
        Copy-VerifiedFile (Join-Path $Artifacts "$name$Suffix") (Join-Path $Destination "$name$Suffix")
    }
    foreach ($name in 'LICENSE', 'README.md', 'Cargo.lock') {
        Copy-VerifiedFile (Join-Path $Root $name) (Join-Path $Destination $name)
    }
    Copy-VerifiedTree (Join-Path $Root 'LICENSES') (Join-Path $Destination 'LICENSES')
}

function New-ReleasePackage([string]$Root, [string]$Artifacts, [string]$Llvm,
                           [string]$Crt, [string]$Destination) {
    Copy-ReleasePayload $Root $Artifacts $Destination '.exe'
    $bundled = Join-Path $Destination 'toolchain/llvm-mingw'
    foreach ($file in Get-ToolchainFiles $Llvm) {
        Copy-VerifiedFile $file (Join-Path $bundled ([IO.Path]::GetRelativePath($Llvm, $file)))
    }
    $reader = Join-Path $Llvm 'bin/llvm-readobj.exe'
    $seeds = @(Get-TreeFiles $Destination | Where-Object { $_.Extension -in '.exe', '.dll' } |
        ForEach-Object FullName)
    $audit = @(Complete-PeDependencies $reader $seeds @((Join-Path $Llvm 'bin'), $Crt))
    foreach ($entry in $audit) { $entry.file = [IO.Path]::GetRelativePath($Destination, $entry.file) }
    $audit | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $Destination 'imports.json')
}

function Write-ReleaseManifest([string]$Root, [string]$Package, [string]$CompilerVersion,
                               [string]$Triple) {
    $commit = (Invoke-ReleaseTool 'git' @('-C', $Root, 'rev-parse', 'HEAD') $Root).Trim()
    $dirty = (Invoke-ReleaseTool 'git' @('-C', $Root, 'status', '--porcelain=v1') $Root).TrimEnd()
    $files = @(Get-TreeFiles $Package | Sort-Object FullName | ForEach-Object {
        [ordered]@{ path=[IO.Path]::GetRelativePath($Package, $_.FullName)
            sha256=(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
            bytes=$_.Length }
    })
    $metadata = [ordered]@{ schema=1; project='psxrs'; commit=$commit; dirty=([bool]$dirty)
        dirty_paths=$dirty; built_utc=[datetime]::UtcNow.ToString('o'); profile='release'
        target=$Triple; compiler=$CompilerVersion; files=$files }
    $metadata | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $Package 'release.json')
}

function Test-ReleaseHashes([string]$Package) {
    $metadata = Get-Content -LiteralPath (Join-Path $Package 'release.json') -Raw | ConvertFrom-Json
    foreach ($record in $metadata.files) {
        $file = Join-Path $Package $record.path
        Assert-OwnedPath $Package $file
        if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $record.sha256) {
            throw "distribution hash mismatch: $($record.path)"
        }
    }
}
