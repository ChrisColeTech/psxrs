Set-StrictMode -Version Latest
$script:BuildEnvironment = '^(PSXRS_|VK_|CARGO_TARGET_|CARGO_BUILD_|CARGO_PROFILE_|CARGO_INCREMENTAL$|CARGO_ENCODED_RUSTFLAGS$|RUSTFLAGS$|RUSTC($|_)|RUSTDOC($|_))'

function Assert-NoReleaseUsers([string]$Root) {
    foreach ($process in Get-CimInstance Win32_Process) {
        $compiler = $process.Name -match '^(cargo|rustc|cl|clang(-cl|-[0-9]+)?|link|lld(-link)?|ld\.lld)\.exe$'
        $distribution = $process.ExecutablePath -and
            (Test-Within (Join-Path $Root 'dist') $process.ExecutablePath)
        if ($compiler -or $distribution) {
            throw "conflicting process $($process.ProcessId): $($process.Name); close it first"
        }
    }
}

function Assert-DeletionPlanIdle([string]$Root, [string[]]$Paths) {
    # Validate every tree and take one process snapshot before the first candidate is removed.
    foreach ($path in $Paths) {
        Assert-OwnedPath $Root $path
        $null = @(Get-TreeFiles $path)
    }
    foreach ($process in Get-CimInstance Win32_Process) {
        if (-not $process.ExecutablePath) { continue }
        foreach ($path in $Paths) {
            if (Test-Within $path $process.ExecutablePath) {
                throw "deletion plan in use by PID $($process.ProcessId): $($process.ExecutablePath); nothing removed"
            }
        }
    }
}

function Save-ReleaseEnvironment {
    $saved = @{}
    foreach ($entry in Get-ChildItem Env:) {
        if ($entry.Name -match $script:BuildEnvironment) {
            $saved[$entry.Name] = $entry.Value
            [Environment]::SetEnvironmentVariable($entry.Name, $null, 'Process')
        }
    }
    $saved['PATH'] = $env:PATH
    return $saved
}

function Restore-ReleaseEnvironment([hashtable]$Saved) {
    foreach ($entry in Get-ChildItem Env:) {
        if ($entry.Name -match $script:BuildEnvironment) {
            [Environment]::SetEnvironmentVariable($entry.Name, $null, 'Process')
        }
    }
    foreach ($name in $Saved.Keys) {
        [Environment]::SetEnvironmentVariable($name, $Saved[$name], 'Process')
    }
}

function Invoke-ReleaseTool([string]$Program, [string[]]$Arguments, [string]$Directory,
                            [int]$TimeoutSeconds = 120) {
    $start = [Diagnostics.ProcessStartInfo]::new($Program)
    $start.WorkingDirectory = $Directory
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
            $process.Kill($true) # Only this owned child and its descendants, never image-name killing.
            $process.WaitForExit()
            throw "owned tool timed out after ${TimeoutSeconds}s: $Program"
        }
        $text = $stdout.GetAwaiter().GetResult() + $stderr.GetAwaiter().GetResult()
        if ($process.ExitCode -ne 0) {
            throw "$Program exited $($process.ExitCode): $text"
        }
        return $text
    } finally { $process.Dispose() }
}

function Open-ReleaseLock([string]$Root) {
    $target = Join-Path $Root 'target'
    Assert-OwnedPath $Root $target
    $null = New-Item -ItemType Directory -Force -Path $target
    $path = Join-Path $target '.psxrs-release.lock'
    Assert-NoLinks $path
    return [IO.File]::Open($path, 'OpenOrCreate', 'ReadWrite', 'None')
}
