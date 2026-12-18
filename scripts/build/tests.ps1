# CPU-only generated fixtures. No existing package, compiler build, device or window is used.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
foreach ($module in 'paths','process','cache','cleanup','dependencies','package','publish') { . "$PSScriptRoot/$module.ps1" }
. "$PSScriptRoot/cleanup_tests.ps1"
function Assert([bool]$Condition, [string]$Message) { if (-not $Condition) { throw $Message } }
function Refuses([scriptblock]$Call) {
    $refused = $false
    try { & $Call } catch { $refused = $true }
    Assert $refused 'operation should have refused'
}
function Put([string]$Path, [string]$Text = 'fixture') {
    $null = New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($Path))
    [IO.File]::WriteAllText($Path, $Text)
}
function Snapshot([string]$Path) {
    return (@(Get-TreeFiles $Path | Sort-Object FullName | ForEach-Object {
        $_.FullName + ':' + (Get-FileHash -LiteralPath $_.FullName).Hash
    }) -join "`n")
}
$temp = [IO.Path]::GetTempPath()
# macOS normally gives /var/folders/... via the system /var -> private/var link.
if ($IsMacOS -and $temp.StartsWith('/var/')) { $temp = "/private$temp" }
$root = Join-Path $temp ('psxrs release tests spaces ' + [guid]::NewGuid().ToString('N'))
$outside = "$root-neighbor"
$link = Join-Path $root 'target/debug/deps/escape'
try {
    Assert (@(Get-PrunePlan $root 0 0).Count -eq 0) 'empty checkout has prune candidates'
    Put (Join-Path $root 'games/FirstLight/FirstLight_data/objects/chunk.o')
    & "$PSScriptRoot/prune.ps1" -Root $root
    Assert (-not (Test-Path (Join-Path $root 'target'))) 'empty prune created target'
    Assert (Test-SystemDll 'mfplat.dll') 'Media Foundation system dependency misclassified'
    Assert (Test-SystemDll 'mfreadwrite.dll') 'Media Foundation reader dependency misclassified'
    foreach ($dll in 'vcruntime140.dll','libLLVM-23.dll','unknown-plugin.dll') {
        Assert (-not (Test-SystemDll $dll)) "non-system DLL would be omitted: $dll"
    }
    Put (Join-Path $root 'target/debug/.cargo-lock')
    Put (Join-Path $root 'target/debug/deps/compiler.rlib')
    Put (Join-Path $root 'target/debug/incremental/cache.bin')
    foreach ($path in 'target/packages/game/lift-image.exe', 'target/game-build/objects/chunk.o',
        'target/debug/user-data/save.bin', 'target/tools/tool.exe', '.git/keep') { Put (Join-Path $root $path) }
    Put (Join-Path $outside 'keep.bin')
    $before = Snapshot $root
    & "$PSScriptRoot/prune.ps1" -Root $root -BudgetGB 0 -KeepDays 0 -WhatIf
    Assert ((Snapshot $root) -eq $before) 'WhatIf mutated the fixture'
    Refuses { Remove-OwnedTree $root $outside }
    Refuses { Remove-OwnedTree $root (Join-Path $root '../outside') }
    $linkType = if ($IsMacOS) { 'SymbolicLink' } else { 'Junction' }
    $null = New-Item -ItemType $linkType -Path $link -Target $outside
    Refuses { Get-TreeFiles (Join-Path $root 'target/debug/deps') }
    Refuses { Copy-VerifiedTree (Join-Path $root 'target/debug/deps') (Join-Path $root 'copied') }
    $plan = @(Get-PrunePlan $root 0 0)
    Assert (-not ($plan.Path -contains (Join-Path $root 'target/debug/deps'))) 'linked cache selected'
    Remove-Item -LiteralPath $link -Force
    foreach ($entry in @(Get-PrunePlan $root 0 0)) { Remove-OwnedTree $root $entry.Path }
    Assert (Test-Path -LiteralPath (Join-Path $outside 'keep.bin')) 'sibling/link target damaged'
    foreach ($path in 'target/packages/game/lift-image.exe', 'target/game-build/objects/chunk.o',
        'target/debug/user-data/save.bin', 'target/tools/tool.exe', '.git/keep') {
        Assert (Test-Path -LiteralPath (Join-Path $root $path)) "protected file removed: $path"
    }
    Put (Join-Path $root 'target/release/.cargo-lock')
    $null = New-Item -ItemType Directory -Force -Path (Join-Path $root 'target/release/incremental')
    Assert (@(Get-PrunePlan $root 0 0).Count -eq 1) 'empty cache is not safely recognized'
    Remove-OwnedTree $root (Join-Path $root 'target/release/incremental')
    Put (Join-Path $root 'target/release/deps/new.rlib')
    Assert (@(Get-PrunePlan $root 100 14).Count -eq 0) 'fresh cache pruned under budget'
    Assert (@(Get-PrunePlan $root 0 14).Count -eq 1) 'budget did not select fresh cache'
    (Get-Item -LiteralPath (Join-Path $root 'target/release/deps/new.rlib')).LastWriteTimeUtc = [datetime]::UtcNow.AddDays(-30)
    (Get-Item -LiteralPath (Join-Path $root 'target/release/deps')).LastWriteTimeUtc = [datetime]::UtcNow.AddDays(-30)
    Assert (@(Get-PrunePlan $root 100 14).Count -eq 1) 'age did not select old cache'
    $stage = Join-Path $root ('dist/.psxrs-stage-' + ('a' * 32))
    Put (Join-Path $stage 'orphan')
    Assert (-not (Test-StageOwner $root $stage)) 'unmarked stage accepted'
    $owner = @{ schema=1; kind='psxrs-release-stage'; root=$outside; name=[IO.Path]::GetFileName($stage)
        pid=2147483647; created=[datetime]::UtcNow.AddDays(-30).ToString('o') }
    Put (Join-Path $stage '.psxrs-stage.json') ($owner | ConvertTo-Json)
    Assert (-not (Test-StageOwner $root $stage)) 'foreign owner accepted'
    $owner.root = $root
    Put (Join-Path $stage '.psxrs-stage.json') ($owner | ConvertTo-Json)
    Assert (@(Get-PrunePlan $root 100 14 | Where-Object Kind -eq 'owned stale stage').Count -eq 1) 'stale stage missed'
    Put (Join-Path $stage 'previous/keep')
    Assert (@(Get-PrunePlan $root 100 14 | Where-Object Kind -eq 'owned stale stage').Count -eq 0) 'rollback data selected'
    $old = Join-Path $root 'dist/psxrs/old.exe'
    Put $old 'previous validated release'
    $compile = { }
    $assemble = { param($at) Put (Join-Path $at 'psxrs-build.exe') 'mock lift host'
        Put (Join-Path $at 'native-run.exe') 'mock native host'
        Put (Join-Path $at 'toolchain/llvm-mingw/bin/clang.exe') 'mock compiler' }
    $verify = { param($at, $scratch)
        foreach ($file in 'psxrs-build.exe','native-run.exe','toolchain/llvm-mingw/bin/clang.exe') {
            Assert (Test-Path -LiteralPath (Join-Path $at $file)) "mock release missing $file"
        }
        Assert ($at.Contains('relocated release')) 'validation was not relocated'
    }
    Refuses { Invoke-ReleaseTransaction $root { throw 'injected build failure' } $assemble $verify }
    Assert ((Get-Content -LiteralPath $old -Raw) -eq 'previous validated release') 'build failure lost old release'
    Refuses { Invoke-ReleaseTransaction $root $compile { throw 'injected packaging failure' } $verify }
    Assert (Test-Path -LiteralPath $old) 'package failure lost old release'
    Refuses { Invoke-ReleaseTransaction $root $compile $assemble { throw 'injected verification failure' } }
    Assert (Test-Path -LiteralPath $old) 'verification failure lost old release'
    $published = Invoke-ReleaseTransaction $root $compile $assemble $verify
    Assert ($published -eq (Join-Path $root 'dist/psxrs')) 'wrong publication destination'
    Assert (-not (Test-Path -LiteralPath $old)) 'successful mock release was not replaced'
    & {
        function Get-ReleaseProcesses {
            $name = if ($IsMacOS) { 'cargo' } else { 'cargo.exe' }
            [pscustomobject]@{ Name=$name; ProcessId=123; ExecutablePath='elsewhere' }
        }
        Refuses { Assert-NoReleaseUsers $root }
    }
    & {
        function Get-ReleaseProcesses {
            [pscustomobject]@{ Name='renamed-player'; ProcessId=123; ExecutablePath=(Join-Path $root 'dist/psxrs/game') }
        }
        Refuses { Assert-NoReleaseUsers $root }
    }
    & {
        function Get-ReleaseProcesses {
            [pscustomobject]@{ Name='unrelated'; ProcessId=123; ExecutablePath=(Join-Path $root 'dist-neighbor/tool') }
        }
        Assert-NoReleaseUsers $root
    }
    Put (Join-Path $root 'source with spaces') 'verified bytes'
    Copy-VerifiedFile (Join-Path $root 'source with spaces') (Join-Path $root 'copy with spaces')
    Assert ((Get-FileHash (Join-Path $root 'source with spaces')).Hash -eq
        (Get-FileHash (Join-Path $root 'copy with spaces')).Hash) 'copy differed'
    $original = [Environment]::GetEnvironmentVariable('CARGO_TARGET_DIR', 'Process')
    try {
        $env:CARGO_TARGET_DIR = 'old redirect with spaces'
        $saved = Save-ReleaseEnvironment
        Assert (-not $env:CARGO_TARGET_DIR) 'stale redirect was retained'
        Refuses {
            try { $env:CARGO_TARGET_DIR = 'injected'; $env:PSXRS_LLVM_MINGW = 'injected'; throw 'failure' }
            finally { Restore-ReleaseEnvironment $saved }
        }
        Assert ($env:CARGO_TARGET_DIR -eq 'old redirect with spaces') 'original environment was not restored'
    } finally { [Environment]::SetEnvironmentVariable('CARGO_TARGET_DIR', $original, 'Process') }
    Test-ReleaseCleanup $root
    if ($IsMacOS) {
        Test-MacPrune $root
        . "$PSScriptRoot/macos.ps1"
        . "$PSScriptRoot/macos_tests.ps1"
        Test-MacPackage $root
    }
    Write-Host 'PASS: dry-run, spaces, protected games, link/escape guards, age/budget, stage ownership, rollback, contents, hashes, environment'
} finally {
    if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link -Force }
    if (Test-Path -LiteralPath $root) { Remove-OwnedTree $temp $root }
    if (Test-Path -LiteralPath $outside) { Remove-OwnedTree $temp $outside }
}
