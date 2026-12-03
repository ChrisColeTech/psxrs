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

function Get-TreeFiles([string]$Path) {
    Assert-NoLinks $Path
    $pending = [Collections.Generic.Stack[string]]::new()
    $pending.Push([IO.Path]::GetFullPath($Path))
    while ($pending.Count) {
        foreach ($item in Get-ChildItem -LiteralPath $pending.Pop() -Force) {
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw "linked entry refused: $($item.FullName)"
            }
            if ($item.PSIsContainer) { $pending.Push($item.FullName) } else { $item }
        }
    }
}

function Remove-OwnedTree([string]$Root, [string]$Path) {
    Assert-OwnedPath $Root $Path
    if (Test-Path -LiteralPath $Path) {
        $null = @(Get-TreeFiles $Path) # Check the whole tree before deleting a single file.
        Remove-Item -LiteralPath $Path -Recurse -Force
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
