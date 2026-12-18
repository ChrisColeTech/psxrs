# All mutation is confined to explicit owned children. Reparse points are never traversed.
Set-StrictMode -Version Latest

function Test-Within([string]$Root, [string]$Path) {
    $parent = [IO.Path]::GetFullPath($Root).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    return [IO.Path]::GetFullPath($Path).StartsWith($parent, [StringComparison]::OrdinalIgnoreCase)
}

function Assert-NoLinks([string]$Path) {
    $cursor = [IO.Path]::GetFullPath($Path)
    while ($cursor) {
        $item = Get-Item -LiteralPath $cursor -Force -ErrorAction SilentlyContinue
        if ($item -and ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "linked path refused: $cursor"
        }
        $cursor = [IO.Path]::GetDirectoryName($cursor)
    }
}

function Assert-OwnedPath([string]$Root, [string]$Path) {
    if (-not (Test-Within $Root $Path)) { throw "path is not a child of ${Root}: $Path" }
    Assert-NoLinks $Root
    Assert-NoLinks $Path
}

function Get-TreeFiles([string]$Path, [switch]$Measure) {
    Assert-NoLinks $Path
    $pending = [Collections.Generic.Stack[IO.DirectoryInfo]]::new()
    $dir = [IO.DirectoryInfo]::new([IO.Path]::GetFullPath($Path))
    $pending.Push($dir)
    $latest = $dir.LastWriteTimeUtc
    $bytes = 0L
    while ($pending.Count) {
        # Walk one level at a time so a link is rejected before descent. In measure
        # mode even a large incremental tree never becomes an array of FileInfos.
        foreach ($item in $pending.Pop().EnumerateFileSystemInfos()) {
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw "linked entry refused: $($item.FullName)"
            }
            if ($item -is [IO.DirectoryInfo]) { $pending.Push($item) }
            elseif ($Measure) {
                $bytes += $item.Length
                if ($item.LastWriteTimeUtc -gt $latest) { $latest = $item.LastWriteTimeUtc }
            } else { $item }
        }
    }
    if ($Measure) { [pscustomobject]@{ Bytes=$bytes; Time=$latest } }
}

function Remove-OwnedTree([string]$Root, [string]$Path) {
    Assert-OwnedPath $Root $Path
    if (Test-Path -LiteralPath $Path) {
        $null = Get-TreeFiles $Path -Measure
        if ($IsMacOS) {
            try { [IO.Directory]::Delete($Path, $true) }
            catch [IO.IOException] {
                # Finder can recreate .DS_Store during removal. Never retry over new build data.
                foreach ($file in Get-TreeFiles $Path) {
                    if ($file.Name -cne '.DS_Store') { throw }
                }
                [IO.Directory]::Delete($Path, $true)
            }
        } else {
            Remove-Item -LiteralPath $Path -Recurse -Force
        }
    }
}

function Copy-VerifiedFile([string]$Source, [string]$Destination) {
    Assert-NoLinks $Source
    Assert-NoLinks $Destination
    $null = New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($Destination))
    $hash = (Get-FileHash -LiteralPath $Source -Algorithm SHA256).Hash
    Copy-Item -LiteralPath $Source -Destination $Destination
    if ((Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash -ne $hash) {
        throw "copied hash mismatch: $Destination"
    }
}

function Copy-VerifiedTree([string]$Source, [string]$Destination) {
    foreach ($file in Get-TreeFiles $Source) {
        Copy-VerifiedFile $file.FullName (Join-Path $Destination (
            [IO.Path]::GetRelativePath($Source, $file.FullName)))
    }
}
