# A disposable SDK with the same versioned symlink layout as LunarG's installation.
function Test-MacPackage([string]$Parent) {
    $root = Join-Path $Parent 'Mac package'
    $sdk = Join-Path $root 'SDK/macOS'
    $output = Join-Path $root 'relocated package'
    $patched = Join-Path $root 'build/moltenvk'
    $oldSdk = $env:VULKAN_SDK
    try {
        Put "$root/SDK/Licenses/LICENSE.txt"
        Put "$sdk/lib/libvulkan.1.2.dylib" 'loader'
        Put "$sdk/lib/libMoltenVK.dylib" 'SDK driver'
        $icd = @{ICD=@{library_path='../../../lib/libMoltenVK.dylib';is_portability_driver=$true}}
        Put "$sdk/share/vulkan/icd.d/MoltenVK_icd.json" ($icd | ConvertTo-Json)
        $null = New-Item -ItemType SymbolicLink -Path "$sdk/lib/libvulkan.dylib" -Target 'libvulkan.1.2.dylib'
        $env:VULKAN_SDK = $sdk
        $runtime = Get-MacRuntime $root
        Assert ($runtime.Driver -eq "$sdk/lib/libMoltenVK.dylib") 'SDK driver not found'
        foreach ($file in 'psxrs','psxrs-build','native-run') { Put "$root/bin/$file" }
        foreach ($file in 'LICENSE','README.md','Cargo.lock','LICENSES/test','launcher/Cargo.lock',
            'launcher/VERSION') { Put "$root/$file" }
        New-MacReleasePackage $root "$root/bin" $runtime $output
        $manifest = Get-Content -LiteralPath "$output/MoltenVK_icd.json" -Raw | ConvertFrom-Json
        Assert ($manifest.ICD.library_path -ceq './lib/libMoltenVK.dylib') 'ICD not relocated'
        Assert ((Get-Content "$output/lib/libvulkan.dylib" -Raw) -ceq 'loader') 'wrong loader'
        Assert-NoLinks "$output/lib/libvulkan.dylib"
        $env:VULKAN_SDK = "$root/SDK"
        Put "$patched/src/LICENSE"
        Refuses { Get-MacRuntime $root }
        Put "$patched/lib/libMoltenVK.dylib" 'patched driver'
        Put "$patched/MoltenVK_icd.json" ($icd | ConvertTo-Json)
        $runtime = Get-MacRuntime $root
        Assert ($runtime.Driver -eq "$patched/lib/libMoltenVK.dylib") 'patched driver not preferred'
        $null = New-Item -ItemType SymbolicLink -Path "$sdk/lib/escape" -Target "$root/LICENSE"
        Refuses { Get-MacLibrary "$sdk/lib" 'escape' }
        Write-Host 'PASS: Mac SDK fallback, linked loader, containment, relative ICD, patched driver'
    } finally {
        foreach ($name in 'escape','libvulkan.dylib') {
            [IO.File]::Delete("$sdk/lib/$name")
        }
        [Environment]::SetEnvironmentVariable('VULKAN_SDK', $oldSdk, 'Process')
    }
}
