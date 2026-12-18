Set-StrictMode -Version Latest

# The SDK normally links libvulkan.dylib -> libvulkan.1.dylib -> a versioned file.
# Ship the file, not the link or anything outside the SDK library directory.
function Get-MacLibrary([string]$Directory, [string]$Name) {
    Assert-NoLinks $Directory
    $file = Get-Item -LiteralPath (Join-Path $Directory $Name) -Force -ErrorAction Stop
    $resolved = $file.ResolveLinkTarget($true)
    if ($resolved) { $file = $resolved }
    Assert-OwnedPath $Directory $file.FullName
    if (-not [IO.File]::Exists($file.FullName)) { throw "missing library: $Name" }
    return $file.FullName
}

function Get-MacRuntime([string]$Root) {
    $sdk = if ($env:VULKAN_SDK) { $env:VULKAN_SDK } else { Join-Path $HOME 'VulkanSDK' }
    $sdk = [IO.Path]::GetFullPath($sdk)
    if (Test-Path -LiteralPath "$sdk/macOS/lib" -PathType Container) { $sdk = Join-Path $sdk 'macOS' }
    $loader = Get-MacLibrary "$sdk/lib" 'libvulkan.dylib'
    $patched = Join-Path $Root 'build/moltenvk'
    if (Test-Path -LiteralPath $patched) {
        # Never silently substitute the SDK driver for an incomplete patched build.
        Assert-OwnedPath $Root $patched
        $driver = Get-MacLibrary "$patched/lib" 'libMoltenVK.dylib'
        $manifest = "$patched/MoltenVK_icd.json"
        $license = "$patched/src/LICENSE"
    } else {
        $driver = Get-MacLibrary "$sdk/lib" 'libMoltenVK.dylib'
        $manifest = "$sdk/share/vulkan/icd.d/MoltenVK_icd.json"
        $license = $null
    }
    $notice = Join-Path ([IO.Path]::GetDirectoryName($sdk)) 'Licenses/LICENSE.txt'
    foreach ($path in @($manifest,$notice,$license)) {
        if (-not $path) { continue }
        Assert-NoLinks $path
        if (-not [IO.File]::Exists($path)) { throw "missing Mac release prerequisite: $path" }
    }
    Write-Host "Vulkan loader: $loader`nMoltenVK: $driver"
    return @{ Loader=$loader; Driver=$driver; Manifest=$manifest; Notice=$notice; License=$license }
}

function New-MacReleasePackage([string]$Root, [string]$Artifacts, [hashtable]$Runtime,
                               [string]$Destination) {
    Copy-ReleasePayload $Root $Artifacts $Destination ''
    foreach ($name in 'Cargo.lock','VERSION') {
        Copy-VerifiedFile "$Root/launcher/$name" "$Destination/launcher/$name"
    }
    Copy-VerifiedFile $Runtime.Loader "$Destination/lib/libvulkan.dylib"
    Copy-VerifiedFile $Runtime.Driver "$Destination/lib/libMoltenVK.dylib"
    Copy-VerifiedFile $Runtime.Notice "$Destination/LICENSES/VulkanSDK.txt"
    if ($Runtime.License) {
        Copy-VerifiedFile $Runtime.License "$Destination/LICENSES/MoltenVK.txt"
    }
    $icd = Get-Content -LiteralPath $Runtime.Manifest -Raw | ConvertFrom-Json
    if (-not $icd.ICD.is_portability_driver -or
        [IO.Path]::GetFileName($icd.ICD.library_path) -cne 'libMoltenVK.dylib') {
        throw "unexpected MoltenVK ICD: $($Runtime.Manifest)"
    }
    $icd.ICD.library_path = './lib/libMoltenVK.dylib'
    $icd | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath "$Destination/MoltenVK_icd.json"
}

function Test-MacReleasePackage([string]$Package, [string]$Scratch) {
    $null = New-Item -ItemType Directory -Path $Scratch
    foreach ($name in 'psxrs','psxrs-build','native-run','lib/libvulkan.dylib','lib/libMoltenVK.dylib') {
        $file = Join-Path $Package $name
        $null = Invoke-ReleaseTool '/usr/bin/lipo' @('-verify_arch','arm64',$file) $Scratch
        if ($name -notlike 'lib/*') {
            $null = Invoke-ReleaseTool '/usr/bin/codesign' @('--verify','--strict',$file) $Scratch
        }
        $imports = Invoke-ReleaseTool '/usr/bin/otool' @('-arch','arm64','-L',$file) $Scratch
        foreach ($line in $imports -split '\r?\n') {
            if ($line -notmatch '^\s+(.+) \(compatibility version') { continue }
            $library = $Matches[1]
            if ($library -match '^/(System/Library|usr/lib)/') { continue }
            if ($name -like 'lib/*' -and $library -match '^@rpath/lib(vulkan\.1|MoltenVK)\.dylib$') { continue }
            throw "unexpected runtime dependency in ${name}: $library"
        }
    }
    $engine = "$Package/psxrs-build"
    $identity = Invoke-ReleaseTool $engine @('identity') $Scratch | ConvertFrom-Json
    if ($identity.host_sha256 -ne (Get-FileHash -LiteralPath $engine).Hash -or
        $identity.source_revision -ne $env:PSXRS_HOST_REVISION -or
        $identity.source_dirty -ne $env:PSXRS_HOST_DIRTY) { throw 'Mac engine identity mismatch' }
    $contract = Invoke-ReleaseTool $engine @('contract') $Scratch
    foreach ($verb in 'info ', 'build ', 'relink ', 'doctor', 'play: ') {
        if (-not ($contract -split '\r?\n' | Where-Object { $_.StartsWith($verb) })) {
            throw "contract missing verb '$verb'"
        }
    }
    $version = Invoke-ReleaseTool "$Package/psxrs" @('--version') $Scratch
    if ($version -notmatch '^psxrs \d') { throw "invalid launcher version: $version" }
    # Prove sibling discovery after relocation. The SDK must not mask a missing payload.
    $savedSdk = $env:VULKAN_SDK
    try {
        $env:VULKAN_SDK = Join-Path $Scratch 'no sdk here'
        $doctor = Invoke-ReleaseTool "$Package/psxrs" @('--library',"$Scratch/library.json",'--doctor') $Scratch 60
        if ($doctor -notmatch 'compiler \(lift builds\)' -or $doctor -notmatch 'Vulkan \(MoltenVK\)') {
            throw "launcher did not resolve the packaged toolchain: $doctor"
        }
        Write-Host $version.Trim()
        Write-Host $doctor.Trim()
    } finally {
        [Environment]::SetEnvironmentVariable('VULKAN_SDK', $savedSdk, 'Process')
    }
    $source = Join-Path $Scratch 'smoke with spaces.c'
    [IO.File]::WriteAllText($source, '#include <stdio.h>' + "`n" + 'int main(void){puts("psxrs arm64");}')
    $null = Invoke-ReleaseTool '/usr/bin/xcrun' @('clang','-arch','arm64',$source,'-o',"$Scratch/smoke") $Scratch
    $answer = Invoke-ReleaseTool "$Scratch/smoke" @() $Scratch
    if ($answer.Trim() -ne 'psxrs arm64') { throw "compiler smoke failed: $answer" }
}
