Set-StrictMode -Version Latest

function Get-CrtDirectory {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    if (-not (Test-Path -LiteralPath $vswhere)) { throw "missing MSVC discovery: $vswhere" }
    $vs = (Invoke-ReleaseTool $vswhere @('-latest', '-products', '*', '-requires',
        'Microsoft.VisualStudio.Component.VC.Tools.x86.x64', '-property', 'installationPath') $PWD).Trim()
    if (-not $vs) { throw 'MSVC x64 build tools are required; nothing is installed by this script' }
    $found = @(Get-ChildItem -Path (Join-Path $vs 'VC/Redist/MSVC/*/x64/Microsoft.VC14*.CRT') |
        Where-Object PSIsContainer | Sort-Object FullName -Descending)
    if (-not $found.Count) { throw "missing redistributable runtime under $vs" }
    return $found[0].FullName
}

function Test-SystemDll([string]$Name) {
    if ($Name -match '^(api-ms-win-|ext-ms-win-)') { return $true }
    return $Name.ToLowerInvariant() -in @('kernel32.dll','ntdll.dll','user32.dll','gdi32.dll',
        'gdi32full.dll','advapi32.dll','bcrypt.dll','crypt32.dll','ole32.dll','oleaut32.dll',
        'shell32.dll','shlwapi.dll','ws2_32.dll','userenv.dll','ucrtbase.dll','secur32.dll',
        'version.dll','winmm.dll','winspool.drv','comdlg32.dll','setupapi.dll','imm32.dll',
        'combase.dll','msvcrt.dll','dbghelp.dll','psapi.dll','rpcrt4.dll','normaliz.dll',
        'propsys.dll','cfgmgr32.dll','iphlpapi.dll','shcore.dll','winhttp.dll','netapi32.dll',
        'wsock32.dll','powrprof.dll','hid.dll','wintrust.dll','dwmapi.dll','uxtheme.dll',
        'bcryptprimitives.dll','mfplat.dll','mfreadwrite.dll',
        # the launcher's window (egui on wgpu, AccessKit, the file dialogs)
        'comctl32.dll','dxgi.dll','opengl32.dll','uiautomationcore.dll')
}

function Complete-PeDependencies([string]$Reader, [string[]]$Seeds, [string[]]$Search) {
    $pending = [Collections.Generic.Queue[string]]::new()
    foreach ($seed in $Seeds) { $pending.Enqueue($seed) }
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $audit = [Collections.Generic.List[object]]::new()
    while ($pending.Count) {
        $file = $pending.Dequeue()
        if (-not $seen.Add($file)) { continue }
        $text = Invoke-ReleaseTool $Reader @('--coff-imports', $file) ([IO.Path]::GetDirectoryName($file))
        if ($text -notmatch 'Arch: x86_64') { throw "not an x64 PE: $file" }
        foreach ($match in [regex]::Matches($text, '(?m)^\s*Name: ([^\r\n]+\.dll)\r?$')) {
            $name = $match.Groups[1].Value
            if ([IO.Path]::GetFileName($name) -ne $name) { throw "invalid DLL import: $name" }
            $system = Test-SystemDll $name
            $audit.Add([ordered]@{ file=$file; import=$name; system=$system })
            if ($system) { continue }
            $destination = Join-Path ([IO.Path]::GetDirectoryName($file)) $name
            if (-not (Test-Path -LiteralPath $destination)) {
                $source = $null
                foreach ($directory in $Search) {
                    $candidate = Join-Path $directory $name
                    if (Test-Path -LiteralPath $candidate) { $source = $candidate; break }
                }
                if (-not $source) { throw "unresolved non-system import ${name}: $file" }
                Copy-VerifiedFile $source $destination
            }
            $pending.Enqueue($destination)
        }
    }
    return $audit.ToArray()
}
