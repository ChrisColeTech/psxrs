Set-StrictMode -Version Latest

function Test-ReleasePackage([string]$Package, [string]$Scratch) {
    $verification = Join-Path $Scratch 'verification'
    $null = New-Item -ItemType Directory -Force -Path $verification, $Scratch
    $executable = Join-Path $Package 'psxrs-build.exe'
    $compiler = Join-Path $Package 'toolchain/llvm-mingw/bin/clang.exe'
    $savedPath = $env:PATH
    $savedOverride = $env:PSXRS_LLVM_MINGW
    $savedBuild = $env:PSXRS_BUILD
    try {
        $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
        Remove-Item Env:PSXRS_LLVM_MINGW -ErrorAction SilentlyContinue
        Remove-Item Env:PSXRS_BUILD -ErrorAction SilentlyContinue
        $contract = Invoke-ReleaseTool $executable @('contract') $Scratch 10
        foreach ($verb in 'info ', 'build ', 'relink ', 'doctor', 'play: ') {
            if (-not ($contract -split '\r?\n' | Where-Object { $_.StartsWith($verb) })) {
                throw "contract missing verb '$verb': $contract"
            }
        }
        $doctor = Invoke-ReleaseTool $executable @('doctor') $Scratch 30
        if ($doctor -match '(?m)^FAIL' -or $doctor -notmatch '(?m)^ok   compiler \(lift builds\):' -or
            $doctor -notmatch '(?m)^ok   free memory for compilers:') { throw "invalid doctor: $doctor" }
        if (-not $doctor.Replace('\','/').Contains($compiler.Replace('\','/'))) {
            throw "doctor did not resolve the relocated bundled compiler: $doctor"
        }
        $source = Join-Path $Scratch 'smoke with spaces.c'
        @'
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
int main(void) {
    volatile uint64_t a = 21;
    if (a * 2 != 42 || GetCurrentProcessId() == 0) return 7;
    puts("psxrs bundled compiler smoke: 42");
    return 0;
}
'@ | Set-Content -LiteralPath $source
        $smoke = Join-Path $Scratch 'smoke with spaces.exe'
        $compile = Invoke-ReleaseTool $compiler @('-O2', '-fno-vectorize', '-fno-slp-vectorize',
            '-Wl,--no-insert-timestamp', $source, '-o', $smoke) $Scratch 120
        $reader = Join-Path $Package 'toolchain/llvm-mingw/bin/llvm-readobj.exe'
        $null = Complete-PeDependencies $reader @($smoke) @(
            (Join-Path $Package 'toolchain/llvm-mingw/bin'), $Package)
        $answer = Invoke-ReleaseTool $smoke @() $Scratch 15
        if ($answer.Trim() -ne 'psxrs bundled compiler smoke: 42') { throw "invalid C smoke: $answer" }
        # the launcher answers and finds psxrs-build beside itself (a library of its own, in scratch)
        $launcher = Join-Path $Package 'psxrs.exe'
        $version = Invoke-ReleaseTool $launcher @('--version') $Scratch 30
        if ($version -notmatch '^psxrs \d') { throw "invalid launcher version: $version" }
        $library = Join-Path $Scratch 'launcher/library.json'
        $found = Invoke-ReleaseTool $launcher @('--library', $library, '--doctor') $Scratch 60
        if ($found -notmatch 'compiler \(lift builds\)') { throw "launcher did not find psxrs-build: $found" }
        $contract | Set-Content -LiteralPath (Join-Path $verification 'contract.txt')
        $doctor | Set-Content -LiteralPath (Join-Path $verification 'doctor.txt')
        ($compile + $answer) | Set-Content -LiteralPath (Join-Path $verification 'smoke.txt')
        Write-Host $contract
        Write-Host $doctor
        Write-Host $answer
    } finally {
        $env:PATH = $savedPath
        [Environment]::SetEnvironmentVariable('PSXRS_LLVM_MINGW', $savedOverride, 'Process')
        [Environment]::SetEnvironmentVariable('PSXRS_BUILD', $savedBuild, 'Process')
    }
}
