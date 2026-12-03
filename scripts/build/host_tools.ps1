Set-StrictMode -Version Latest
. "$PSScriptRoot/paths.ps1"
. "$PSScriptRoot/process.ps1"

function Get-HostPackage([string]$Path) {
    $root = [IO.Path]::GetFullPath($Path)
    Assert-NoLinks $root
    $manifestPath = Join-Path $root 'manifest.json'
    $manifest = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json
    if ($manifest.backend -ne 'lift') { throw "$root : host play requires backend lift" }
    $files = @(Get-TreeFiles $root | Sort-Object FullName)
    $rows = @()
    $images = [ordered]@{}
    foreach ($file in $files) {
        $name = [IO.Path]::GetRelativePath($root, $file.FullName)
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $file.FullName).Hash.ToLowerInvariant()
        $rows += "$name`t$hash"
        if ($name -eq 'manifest.json' -or $name -eq 'lift-image.exe' -or
            $name -match '^lift-part-.*\.dll$' -or $name -eq 'psxrs-lift-run.exe') {
            $images[$name] = $hash
        }
    }
    if ($images['lift-image.exe'] -ne $manifest.output_sha256) {
        throw "$root : lift-image.exe output SHA256 mismatch"
    }
    $inventory = $rows -join "`n"
    $digest = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData(
        [Text.Encoding]::UTF8.GetBytes($inventory))).ToLowerInvariant()
    return [pscustomobject]@{
        Inventory=$inventory
        Evidence=[ordered]@{
            path=$root; backend=$manifest.backend; title_id=$manifest.title_id
            protocol=$manifest.link.protocol; code=$manifest.link.code
            files=$files.Count; inventory_sha256=$digest; images=$images
            compatibility='image/hash and protocol/code only; no kept-object relink performed'
        }
    }
}

function Invoke-HostBuild([string]$Root, [string[]]$Packages,
                          [scriptblock]$BuildStep, [scriptblock]$InspectStep) {
    $Root = [IO.Path]::GetFullPath($Root)
    $target = Join-Path $Root 'target'
    $artifact = Join-Path $target 'x86_64-pc-windows-msvc/release/psxrs-build.exe'
    Assert-NoLinks $target
    $before = @($Packages | ForEach-Object { Get-HostPackage $_ })
    $clock = [Diagnostics.Stopwatch]::StartNew()
    try {
        & $BuildStep $target $artifact
        if (-not (Test-Path -LiteralPath $artifact -PathType Leaf)) {
            throw "Cargo did not produce the explicit host artifact: $artifact"
        }
        $identity = & $InspectStep $artifact
        $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $artifact).Hash.ToLowerInvariant()
        if ($identity.host_sha256 -ne $hash -or
            [IO.Path]::GetFullPath($identity.host_path) -ne $artifact) {
            throw 'selected executable identity does not match the explicit Cargo output'
        }
        foreach ($package in $before) {
            if ($package.Evidence.protocol -ne $identity.protocol -or
                $package.Evidence.code -ne $identity.code) {
                throw "$($package.Evidence.path): incompatible protocol/code"
            }
        }
        [ordered]@{
            artifact=$artifact; sha256=$hash; identity=$identity
            seconds=$clock.Elapsed.TotalSeconds
            packages=@($before | ForEach-Object { $_.Evidence })
        }
    } finally {
        foreach ($package in $before) {
            $after = Get-HostPackage $package.Evidence.path
            if ($after.Inventory -cne $package.Inventory) {
                throw "$($package.Evidence.path): package changed during host-only build"
            }
        }
    }
}
