# Temporary fixtures only; a finite child exercises actual executable-path enumeration.
function Test-ReleaseCleanup([string]$Parent) {
    $case = Join-Path $Parent 'cleanup cases'
    $owned = Join-Path $case 'target/cargo-release'
    $marker = Join-Path $owned '.psxrs-cargo.json'
    $duplicate = Join-Path $owned 'x86_64-pc-windows-msvc/release/psxrs-build.exe'
    $package = Join-Path $case 'target/packages/game/lift-image.exe'
    Put $duplicate 'duplicate executable'
    Put $package 'protected package'
    Refuses { Invoke-ReleaseCleanup $case }
    Assert (Test-Path -LiteralPath $duplicate) 'unmarked target removed'
    Put $marker (@{ schema=1; root="$case-neighbor" } | ConvertTo-Json)
    Refuses { Invoke-ReleaseCleanup $case }
    Assert (Test-Path -LiteralPath $duplicate) 'wrong-owner target removed'
    Put $marker (@{ schema=2; root=$case } | ConvertTo-Json)
    Refuses { Invoke-ReleaseCleanup $case }
    Put $marker (@{ schema=1; root=$case } | ConvertTo-Json)
    $before = Snapshot $case
    Invoke-ReleaseCleanup $case -KeepCache
    Assert ((Snapshot $case) -eq $before) 'KeepCache changed owned output'
    Refuses {
        Invoke-ReleaseTransaction $case {} { param($at) Put (Join-Path $at 'new.exe') } {
            throw 'injected failed publication validation'
        }
        Invoke-ReleaseCleanup $case
    }
    Assert (Test-Path -LiteralPath $duplicate) 'failed publication removed compiled cache'
    function Move-Item {
        param([string]$LiteralPath, [string]$Destination)
        if ($Destination -eq (Join-Path $case 'dist/psxrs')) { throw 'injected publication rename failure' }
        Microsoft.PowerShell.Management\Move-Item -LiteralPath $LiteralPath -Destination $Destination
    }
    try {
        Refuses {
            Invoke-ReleaseTransaction $case {} { param($at) Put (Join-Path $at 'new.exe') } {}
            Invoke-ReleaseCleanup $case
        }
    } finally { Remove-Item Function:Move-Item }
    Assert (Test-Path -LiteralPath $duplicate) 'publication rename failure removed compiled cache'
    $null = Invoke-ReleaseTransaction $case {} { param($at) Put (Join-Path $at 'new.exe') } {}
    & {
        function Get-ReleaseProcesses {
            [pscustomobject]@{ Name='tool.exe'; ProcessId=123; ExecutablePath=$duplicate }
        }
        Refuses { Invoke-ReleaseCleanup $case }
    }
    Assert (Test-Path -LiteralPath $duplicate) 'in-use owned target removed'
    Invoke-ReleaseCleanup $case
    Assert (-not (Test-Path -LiteralPath $owned)) 'lean left owned target/profile/duplicates'
    Assert (Test-Path -LiteralPath (Join-Path $case 'dist/psxrs/new.exe')) 'lean removed published release'
    Assert (Test-Path -LiteralPath $package) 'lean removed protected package'

    $first = Join-Path $case 'target/debug/incremental'
    $busy = Join-Path $case 'target/release/deps'
    Put (Join-Path $case 'target/debug/.cargo-lock')
    Put (Join-Path $first 'keep-until-entire-plan-is-validated')
    Put (Join-Path $case 'target/release/.cargo-lock')
    $helper = Join-Path $busy 'selected-test-tool.exe'
    if ($IsMacOS) {
        Copy-VerifiedFile '/bin/sleep' $helper
        # The system signature is not valid at the relocated fixture path.
        $null = Invoke-ReleaseTool '/usr/bin/codesign' @('--force','-s','-', $helper) $case
        $arguments = @('10')
    } else {
        Copy-VerifiedFile (Join-Path $env:SystemRoot 'System32/ping.exe') $helper
        $arguments = @('-n','10','-w','1000','127.0.0.1')
    }
    $lock = Open-ReleaseLock $case
    $lock.Dispose()
    $start = [Diagnostics.ProcessStartInfo]::new($helper)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($arg in $arguments) { $start.ArgumentList.Add($arg) }
    $child = [Diagnostics.Process]::Start($start)
    try {
        $out = $child.StandardOutput.ReadToEndAsync()
        $err = $child.StandardError.ReadToEndAsync()
        $before = Snapshot $case
        Assert (-not $child.HasExited) 'fixture process exited before the idle checks'
        foreach ($dry in $false, $true) {
            $failure = ''
            try { & "$PSScriptRoot/prune.ps1" -Root $case -BudgetGB 0 -KeepDays 0 -WhatIf:$dry }
            catch { $failure = $_.ToString() }
            Assert ($failure.Contains("PID $($child.Id)")) "selected running tool was not refused: $failure"
            Assert ((Snapshot $case) -eq $before) 'a candidate changed before full-plan validation'
            Assert (-not $child.HasExited) 'prune ended its conflicting process'
        }
    } finally {
        if (-not $child.WaitForExit(20000)) { throw "finite test child still running: $($child.Id)" }
        $null = $out.GetAwaiter().GetResult()
        $null = $err.GetAwaiter().GetResult()
        $child.Dispose()
    }
    & {
        function Get-ReleaseProcesses {
            [pscustomobject]@{ Name='native-run'; ProcessId=123; ExecutablePath=$package }
            [pscustomobject]@{ Name='other-test'; ProcessId=124; ExecutablePath="$busy-neighbor/tool" }
        }
        Assert-DeletionPlanIdle $case @($first,$busy)
    }
    & "$PSScriptRoot/prune.ps1" -Root $case -BudgetGB 0 -KeepDays 0
    Assert (-not (Test-Path -LiteralPath $first)) 'protected-package process blocked cache cleanup'
    Assert (-not (Test-Path -LiteralPath $busy)) 'sibling-prefix process blocked cache cleanup'
    Assert (Test-Path -LiteralPath $package) 'protected package touched by prune'
    Write-Host 'PASS: lean-owned-target/KeepCache/failed-publication, whole-plan live-process refusal, protected/sibling processes'
}

function Test-MacPrune([string]$Parent) {
    $case = Join-Path $Parent 'mac profiles'
    $profiles = 'debug','launcher/release','aarch64-apple-darwin/release',
        'launcher/aarch64-apple-darwin/debug','x86_64-apple-darwin/debug'
    foreach ($profile in $profiles) {
        Put "$case/target/$profile/.cargo-lock"
        Put "$case/target/$profile/build/compiler/out/cache.o" '12345678'
        Put "$case/target/$profile/psxrs-build"
    }
    $protected = 'games/FirstLight/FirstLight_data/objects/chunk.o','target/psxrs-lift-cache/chunk.o',
        'dist/psxrs/psxrs','build/moltenvk/lib/libMoltenVK.dylib','target/launcher/debug/build/no-marker'
    foreach ($path in $protected) { Put (Join-Path $case $path) }
    $plan = @(Get-PrunePlan $case (32 / 1GB) 14)
    Assert ($plan.Count -eq 1 -and $plan[0].Bytes -eq 8) 'profiles did not share one byte budget'
    $before = Snapshot $case
    & "$PSScriptRoot/prune.ps1" -Root $case -BudgetGB 0 -KeepDays 0 -WhatIf
    Assert ((Snapshot $case) -eq $before) 'Mac dry run changed files'
    & "$PSScriptRoot/prune.ps1" -Root $case -BudgetGB 0 -KeepDays 0
    foreach ($profile in $profiles) {
        Assert (-not (Test-Path "$case/target/$profile/build")) "cache remained: $profile"
        Assert (Test-Path "$case/target/$profile/psxrs-build") "binary removed: $profile"
    }
    foreach ($path in $protected) { Assert (Test-Path (Join-Path $case $path)) "removed: $path" }
    Write-Host 'PASS: native and Apple triples, launcher, shared budget and protected Mac artifacts'
}
