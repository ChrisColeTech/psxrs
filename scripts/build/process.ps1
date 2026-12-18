Set-StrictMode -Version Latest
$script:BuildEnvironment = '^(PSXRS_|VK_|CARGO_TARGET_|CARGO_BUILD_|CARGO_PROFILE_|CARGO_INCREMENTAL$|CARGO_ENCODED_RUSTFLAGS$|RUSTFLAGS$|RUSTC($|_)|RUSTDOC($|_))'

function Get-ReleaseProcesses {
    if ($IsWindows) { return Get-CimInstance Win32_Process }
    if (-not $IsMacOS) { throw 'release process checks require Windows or macOS' }

    # ps can report a short command name. Use the executable path from the process instead.
    foreach ($item in Get-Process -ErrorAction Stop) {
        $path = $item.Path
        $name = if ($path) { [IO.Path]::GetFileName($path) } else { $item.ProcessName }
        [pscustomobject]@{ Name=$name; ProcessId=$item.Id; ExecutablePath=$path }
    }
}

function Assert-NoReleaseUsers([string]$Root) {
    foreach ($process in Get-ReleaseProcesses) {
        $compiler = $process.Name -match '^(cargo|rustc|cl|clang(-cl|-[0-9]+)?|link|lld(-link)?|ld\.lld)\.exe$'
        if ($IsMacOS) {
            $compiler = $compiler -or $process.Name -match '^(cargo|rustc|rustdoc|clippy-driver|clang(\+\+|-[0-9]+)?|cc|ld|lld|ld\.lld|xcodebuild)$'
        }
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
        $null = Get-TreeFiles $path -Measure
    }
    foreach ($process in Get-ReleaseProcesses) {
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
    # Keep a stable lock even when a lean Mac build removes its empty target directory.
    $folder = if ($IsMacOS) { 'build' } else { 'target' }
    $directory = Join-Path $Root $folder
    Assert-OwnedPath $Root $directory
    $null = New-Item -ItemType Directory -Force -Path $directory
    $path = Join-Path $directory '.psxrs-release.lock'
    Assert-NoLinks $path
    return [IO.File]::Open($path, 'OpenOrCreate', 'ReadWrite', 'None')
}
