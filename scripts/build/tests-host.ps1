# CPU-only host identity fixtures, with no device, title, relink or distribution publication.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/host_tools.ps1"
function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }
function Refuses([scriptblock]$Call) {
    $failed = $false
    try { & $Call | Out-Null } catch { $failed = $true }
    Assert $failed 'expected refusal'
}
function Put([string]$Path, [string]$Text) {
    $null = New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($Path))
    [IO.File]::WriteAllText($Path, $Text)
}
$root = Join-Path ([IO.Path]::GetTempPath()) ('psxrs host fixture ' + [guid]::NewGuid().ToString('N'))
try {
    $package = Join-Path $root 'target/packages/game'
    Put (Join-Path $package 'lift-image.exe') 'kept generated game'
    Put (Join-Path $package 'lift-part-00.dll') 'kept part'
    Put (Join-Path $package 'objects/chunk.o') 'kept object'
    Put (Join-Path $package 'generated/chunk.c') 'kept source'
    $hash = (Get-FileHash -LiteralPath (Join-Path $package 'lift-image.exe')).Hash.ToLowerInvariant()
    $manifest = @{backend='lift'; title_id='fixture'; output_sha256=$hash; link=@{protocol=2; code=2}}
    Put (Join-Path $package 'manifest.json') ($manifest | ConvertTo-Json)
    $dist = Join-Path $root 'dist/psxrs/psxrs-build.exe'
    $player = Join-Path $root 'player.exe'
    Put $dist 'old distribution'
    Put $player 'old named player'
    $before = Get-HostPackage $package
    $compile = { param($target, $artifact)
        Assert ($target -eq (Join-Path $root 'target')) 'wrong target'
        Put $artifact 'new host fixture'
    }
    $identify = { param($artifact)
        [pscustomobject]@{ host_path=$artifact; host_sha256=(Get-FileHash $artifact).Hash
            protocol=2; code=2 }
    }
    $result = Invoke-HostBuild $root @($package) $compile $identify
    Assert ($result.artifact -like '*x86_64-pc-windows-msvc*') 'ambiguous artifact path'
    Assert ($result.sha256 -ne (Get-FileHash $dist).Hash) 'dist mistaken for new host'
    Assert ($result.sha256 -ne (Get-FileHash $player).Hash) 'player mistaken for new host'
    Assert ((Get-HostPackage $package).Inventory -ceq $before.Inventory) 'package changed'
    Refuses { Invoke-HostBuild $root @($package) { throw 'compiler failed' } $identify }
    Refuses { Invoke-HostBuild $root @($package) $compile { param($at) & $identify $dist } }
    $manifest.link.protocol = 9
    Put (Join-Path $package 'manifest.json') ($manifest | ConvertTo-Json)
    Refuses { Invoke-HostBuild $root @($package) $compile $identify }
    $manifest.link.protocol = 2
    Put (Join-Path $package 'manifest.json') ($manifest | ConvertTo-Json)
    Refuses { Invoke-HostBuild $root @($package) {
        param($target, $artifact)
        Put (Join-Path $package 'lift-part-00.dll') 'unexpected mutation'
        & $compile $target $artifact
    } $identify }
    Assert ([IO.File]::ReadAllText($dist) -eq 'old distribution') 'dist mutated'
    Assert ([IO.File]::ReadAllText($player) -eq 'old named player') 'player mutated'
    $saved = Save-ReleaseEnvironment
    try {
        $env:CARGO_TARGET_DIR = 'stale redirect'
        $environment = Save-ReleaseEnvironment
        try { Assert (-not $env:CARGO_TARGET_DIR) 'redirect not cleared' }
        finally { Restore-ReleaseEnvironment $environment }
        Assert ($env:CARGO_TARGET_DIR -eq 'stale redirect') 'redirect not restored'
    } finally { Restore-ReleaseEnvironment $saved }
    'host fixtures passed: explicit identity, retained package, failures, environment, no publication'
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
