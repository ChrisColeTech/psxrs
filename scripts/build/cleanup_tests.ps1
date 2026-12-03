# Temporary fixtures only; the finite ping child exercises actual executable-path enumeration.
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
    function Get-CimInstance {
        [pscustomobject]@{ Name='tool.exe'; ProcessId=123; ExecutablePath=$duplicate }
    }
    try { Refuses { Invoke-ReleaseCleanup $case } } finally { Remove-Item Function:Get-CimInstance }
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
    Copy-VerifiedFile (Join-Path $env:SystemRoot 'System32/ping.exe') $helper
    $lock = Open-ReleaseLock $case
    $lock.Dispose()
    $start = [Diagnostics.ProcessStartInfo]::new($helper)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($arg in '-n','10','-w','1000','127.0.0.1') { $start.ArgumentList.Add($arg) }
    $child = [Diagnostics.Process]::Start($start)
    try {
        $out = $child.StandardOutput.ReadToEndAsync()
        $err = $child.StandardError.ReadToEndAsync()
        $before = Snapshot $case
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
    function Get-CimInstance {
        [pscustomobject]@{ Name='native-run.exe'; ProcessId=123; ExecutablePath=$package }
        [pscustomobject]@{ Name='other-test.exe'; ProcessId=124; ExecutablePath="$busy-neighbor/tool.exe" }
    }
    try {
        & "$PSScriptRoot/prune.ps1" -Root $case -BudgetGB 0 -KeepDays 0
    } finally { Remove-Item Function:Get-CimInstance }
    Assert (-not (Test-Path -LiteralPath $first)) 'protected-package process blocked cache cleanup'
    Assert (-not (Test-Path -LiteralPath $busy)) 'sibling-prefix process blocked cache cleanup'
    Assert (Test-Path -LiteralPath $package) 'protected package touched by prune'
    Write-Host 'PASS: lean-owned-target/KeepCache/failed-publication, whole-plan live-process refusal, protected/sibling processes'
}
