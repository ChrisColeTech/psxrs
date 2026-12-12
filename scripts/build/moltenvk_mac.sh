#!/bin/bash
# Builds psxrs's own MoltenVK (docs/waves/ISSREF.md, step M): MoltenVK v1.4.2 with the patches in
# scripts/build/moltenvk/, applied in name order, and an ICD json that selects it:
#
#   VK_DRIVER_FILES=$PWD/build/moltenvk/MoltenVK_icd.json target/release/psxrs-build ...
#
# Output under build/moltenvk/ (source in src/, the library in lib/). The SDK's MoltenVK stays the
# default and the fallback. Each patched behaviour is off unless psxrs turns it on, which it does
# only when the device reports this build (the patch `psxrs-driver-info` marks its driverInfo), so
# the SDK's driver and other platforms are unchanged. Needs Xcode; the first build fetches
# MoltenVK's own dependencies and takes about 15 minutes.
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
out=build/moltenvk
src=$out/src
version=v1.4.2
if [[ ! -d $src ]]; then
    mkdir -p "$out"
    git clone --depth 1 --branch "$version" https://github.com/KhronosGroup/MoltenVK.git "$src"
fi
# The patch set's hash is kept beside the source: when it changes, the source's tracked files
# go back to the release and every patch is applied again, in name order (later patches build
# on earlier ones). The fetched dependencies are untracked and stay.
patches=("$root"/scripts/build/moltenvk/*.patch)
stamp=$(cat "${patches[@]}" | shasum -a 256 | cut -d' ' -f1)
if [[ $(cat "$out/patches.sha256" 2>/dev/null) != "$stamp" ]]; then
    git -C "$src" reset --quiet --hard "$version"
    for patch in "${patches[@]}"; do
        git -C "$src" apply "$patch"
    done
    echo "$stamp" > "$out/patches.sha256"
fi
if [[ ! -d $src/External/build ]]; then
    (cd "$src" && ./fetchDependencies --macos)
fi
(cd "$src" && make macos)
mkdir -p "$out/lib"
cp "$src/Package/Release/MoltenVK/dynamic/dylib/macOS/libMoltenVK.dylib" "$out/lib/"
cat > "$out/MoltenVK_icd.json" <<'JSON'
{
    "file_format_version": "1.0.0",
    "ICD": {
        "library_path": "./lib/libMoltenVK.dylib",
        "api_version": "1.4.0",
        "is_portability_driver": true
    }
}
JSON
echo "psxrs's MoltenVK: $root/$out/lib/libMoltenVK.dylib"
echo "select it with VK_DRIVER_FILES=$root/$out/MoltenVK_icd.json"
