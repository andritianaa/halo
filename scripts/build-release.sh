#!/bin/bash
# Builds installers/Halo-Setup.exe on Linux, inside a Docker image: see docs/BUILD_ON_LINUX.md.
# What goes in the installer is read from Stage-ReleasePayload.ps1 and the scripts it calls, so
# both builds ship the same files. The installer is not signed.
#
#   scripts/build-release.sh [halo] [notes] [translation] [installer]    (default: all, in order)
#
#   HALO_CACHE  downloads and build output, kept between runs (default: .cache/linux)
#   HALO_CPUS, HALO_MEMORY  limits of the container (default: 4 and 12g)
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -z "${IN_HALO_IMAGE:-}" ]; then
  cache=$(realpath -m "${HALO_CACHE:-.cache/linux}")
  mkdir -p "$cache"
  docker build -t halo-release - < scripts/build-release.Dockerfile
  exec docker run --rm --cpus "${HALO_CPUS:-4}" --memory "${HALO_MEMORY:-12g}" \
    -v "$PWD:/halo" -v "$cache:/cache" -w /halo -e IN_HALO_IMAGE=1 \
    -v "$cache/registry:/usr/local/cargo/registry" -v "$cache/git:/usr/local/cargo/git" \
    halo-release nice scripts/build-release.sh "$@"
fi

target=x86_64-pc-windows-msvc
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' rust/Cargo.toml)
work=$(mktemp -d)
export XWIN_CACHE_DIR=/cache/xwin XWIN_ACCEPT_LICENSE=1 CARGO_TERM_COLOR=never
export WINEDEBUG=-all WINEDLLOVERRIDES='d3dcompiler_47=n;mscoree,mshtml='
# clang-cl rejects the SSE4.1 intrinsics of a C dependency that MSVC always accepts.
export CL=-msse4.1

# fetch NAME URL SHA256: downloads once and prints the file's path.
fetch() {
  local file=/cache/downloads/$1
  if ! echo "$3  $file" | sha256sum --check --status 2>/dev/null; then
    mkdir -p /cache/downloads
    curl --fail --silent --show-error --location --retry 3 --output "$file.part" "$2"
    echo "$3  $file.part" | sha256sum --check --status || { echo "Checksum mismatch: $1" >&2; exit 1; }
    mv "$file.part" "$file"
  fi
  echo "$file"
}

nuget() { fetch "$1.$2.nupkg" "https://api.nuget.org/v3-flatcontainer/$1/$2/$1.$2.nupkg" "$3"; }

# The Direct3D shaders of halo-note, compiled by Microsoft's fxc under Wine.
shaders() {
  local hlsl=notes/vendor/gpui/crates/gpui_renderer_d3d11/src/shaders.hlsl module stage sdk
  shaders=/cache/shaders/$(sha256sum "$hlsl" | cut -c1-16)
  [ -d "$shaders" ] && return
  sdk=$(nuget microsoft.windows.sdk.cpp 10.0.22621.3233 \
    e4efe1768ea61f4f999dbef61b09895320629f975f9ceed8290a9633e0c31623)
  mkdir "$work/fxc"
  unzip -qj "$sdk" 'c/bin/*/x64/fxc.exe' 'c/bin/*/x64/d3dcompiler_47.dll' -d "$work/fxc"
  cp "$hlsl" "$work/fxc/shaders.hlsl"
  for module in quad opaque_quad shadow path_tile underline \
    monochrome_sprite subpixel_sprite polychrome_sprite; do
    for stage in vertex:vs fragment:ps; do
      (cd "$work/fxc" && wine fxc.exe /nologo /O3 /T "${stage#*:}_4_1" /E "${module}_${stage%:*}" \
        /Fo "${module}_${stage#*:}.cso" shaders.hlsl > fxc.log 2>&1) || { cat "$work/fxc/fxc.log"; exit 1; }
    done
  done
  mkdir -p "$shaders.part"
  cp "$work"/fxc/*.cso "$shaders.part"
  mv "$shaders.part" "$shaders"
}

# The translation engine, as Build-TranslationRuntime.ps1 makes it.
translation() {
  local inputs=(Tools/TranslationRuntime/{CMakeLists.txt,sentencepiece.json,LiteTranslation*}
    scripts/Build-TranslationRuntime.ps1 scripts/build-release.sh)
  translation=/cache/translation/$(cat "${inputs[@]}" | sha256sum | cut -c1-16)
  [ -d "$translation" ] && return
  local sources=$work/translation out=$translation.part name url hash archive spm_version spm ct2
  mkdir -p "$sources"
  rm -rf "$out"
  mkdir -p "$out/licenses"
  while read -r name url hash; do
    archive=$(fetch "$name" "$url" "$hash")
    unzip -q "$archive" -d "$sources"
  done < <(awk -F"'" '/^Get-PinnedArchive \047/ {print $2, $4, $6}' scripts/Build-TranslationRuntime.ps1)
  spm_version=$(jq -r .version Tools/TranslationRuntime/sentencepiece.json)
  archive=$(fetch "sentencepiece-$spm_version.zip" \
    "https://github.com/google/sentencepiece/archive/refs/tags/v$spm_version.zip" \
    "$(jq -r .sha256 Tools/TranslationRuntime/sentencepiece.json)")
  unzip -q "$archive" -d "$sources"
  spm=$sources/sentencepiece-$spm_version
  ct2=$(echo "$sources"/CTranslate2-*)

  { echo 'LIBRARY ctranslate2.dll'; echo EXPORTS
    llvm-readobj --coff-exports "$sources/ctranslate2/ctranslate2.dll" | sed -n 's/^ *Name: //p'
  } > "$sources/ctranslate2.def"
  llvm-lib "/def:$sources/ctranslate2.def" /machine:x64 "/out:$sources/ctranslate2.lib"
  (
    eval "$(cargo xwin env --target "$target" --manifest-path rust/Cargo.toml)"
    cmake -S Tools/TranslationRuntime -B "$sources/build" -G Ninja -DCMAKE_BUILD_TYPE=Release \
      -DCMAKE_TOOLCHAIN_FILE="$CMAKE_TOOLCHAIN_FILE_x86_64_pc_windows_msvc" \
      -DCT2_SOURCE="$ct2" -DSPM_SOURCE="$spm" -DCT2_IMPORT_LIB="$sources/ctranslate2.lib" \
      -DRUNTIME_OUTPUT="$out"
    cmake --build "$sources/build" --target VNotchTranslation
  )
  cp "$sources"/ctranslate2/{ctranslate2,libiomp5md}.dll "$out"
  # The C++ runtime that Visual Studio lets programs ship, from the package Python uses.
  archive=$(fetch msvc_runtime-14.51.36231.whl \
    https://files.pythonhosted.org/packages/98/33/be9ef68901200813fc174a06758b4ae48ca4eb58fa783280dd879d5fd048/msvc_runtime-14.51.36231-cp312-cp312-win_amd64.whl \
    89f70d1a37bb64164cdb09d02dd82d6b1400e1310be2995b4ed5a9f23efe2222)
  unzip -qjo "$archive" '*/msvcp140.dll' '*/msvcp140_1.dll' '*/vcruntime140.dll' \
    '*/vcruntime140_1.dll' -d "$out"

  local deps=$sources/build/_deps
  cp "$ct2/LICENSE" "$out/licenses/CTranslate2.txt"
  cp "$spm/LICENSE" "$out/licenses/SentencePiece.txt"
  for name in abseil-cpp protobuf flatbuffers; do
    cp "$deps/$name-src/LICENSE" "$out/licenses/$name.txt"
  done
  cp "$deps/protobuf-src/third_party/utf8_range/LICENSE" "$out/licenses/utf8_range.txt"
  for name in darts_clone libsais; do
    cp "$spm/third_party/$name/LICENSE" "$out/licenses/$name.txt"
  done
  find "$sources" -path '*/ctranslate2-*.dist-info/licenses/*' -type f -exec cp {} "$out/licenses/" \;
  mv "$out" "$translation"
}

# Every file is checked against the hash in Stage-MlRuntime.ps1.
ml_runtime() {
  local id version archived output hash package
  while read -r id version archived output hash; do
    package=/cache/downloads/$id.$version.nupkg
    if [ ! -f "$package" ]; then
      curl --fail --silent --show-error --location --retry 3 --create-dirs --output "$package.part" \
        "https://api.nuget.org/v3-flatcontainer/$id/$version/$id.$version.nupkg"
      mv "$package.part" "$package"
    fi
    mkdir -p "release/$(dirname "$output")"
    unzip -qp "$package" "$archived" > "release/$output"
    echo "$hash  release/$output" | sha256sum --check --quiet
  done < <(awk -F"'" '/ LowerId /{id=$2} / Version /{v=$2} /ArchivePath/{a=$2} /OutputPath/{o=$2}
    /Sha256 +=/{print id, v, a, o, tolower($2)}' scripts/Stage-MlRuntime.ps1)
}

payload() {
  local source dest
  rm -rf release
  mkdir release
  cp "$CARGO_TARGET_DIR/$target/release/Halo.exe" release/
  cp "$CARGO_TARGET_DIR/$target/release/vnotch-uninstall.exe" release/uninstall.exe
  cp "$CARGO_TARGET_DIR/$target/dist/halo-note.exe" release/
  cp Assets/icons/logo.ico release/
  cp -r "$translation" release/translation
  # halo-note.exe and onnxruntime.dll look for the C++ runtime beside themselves.
  cp "$translation"/{msvcp,vcruntime}140{,_1}.dll release/
  ml_runtime
  mkdir release/Assets
  cp -r Assets/Translation release/Assets/
  [ ! -f Assets/SPL_CLICK_SFX.m4a ] || cp Assets/SPL_CLICK_SFX.m4a release/Assets/
  while read -r source; do
    install -Dm644 "$source" "release/$source"
  done < <(awk -F"'" "/^    'Models\//{print \$2}" scripts/Stage-ReleasePayload.ps1)
  while read -r source dest; do
    install -Dm644 "$source" "release/$dest"
  done < <(awk -F"'" '/@{ Source = /{print $2, $4}' scripts/Stage-ReleasePayload.ps1)
  cp -r docs/licenses/. release/licenses/
}

halo() {
  cd rust
  # The .pdb beside each program stays here: it names the places in the crash reports.
  CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_DEBUG=line-tables-only \
    VNOTCH_FILE_VERSION=$version.0 VNOTCH_PRODUCT_VERSION=$version \
    cargo xwin build --locked --release --target "$target" -p vnotch-app -p vnotch-uninstall
}

notes() {
  shaders
  cd notes
  # The profile's fat LTO, with line tables that are not shipped, runs out of memory at 13 GB.
  HALO_VERSION=$version CARGO_PROFILE_DIST_LTO=thin CARGO_PROFILE_DIST_DEBUG=false CARGO_PROFILE_DIST_STRIP=none CARGO_PROFILE_DIST_CODEGEN_UNITS=16 \
    GPUI_SHADERS_DIR=$shaders \
    cargo xwin build --locked --profile dist --target "$target" --bin halo-note
}

symbols() {
  local out=installers/symbols name
  rm -rf "$out"
  mkdir -p "$out"
  for name in release/Halo.exe release/Halo.pdb dist/halo-note.exe dist/halo_note.pdb; do
    cp "$CARGO_TARGET_DIR/$target/$name" "$out"
  done
}

installer() {
  translation
  payload
  symbols
  mkdir -p installers
  makensis -V2 -INPUTCHARSET UTF8 "-DAPP_VERSION_FULL=$version.0" "-DAPP_VERSION=$version" \
    Halo-Setup.nsi
  cd installers
  sha256sum Halo-Setup.exe | tee Halo-Setup.exe.sha256
}

export CARGO_TARGET_DIR=/cache/target
[ $# -gt 0 ] || set -- halo notes translation installer
for name in "$@"; do
  printf '\n== %s %s\n' "$name" "$version"
  ("$name")
done
rm -rf "$work"
