# Building on Linux

`scripts/build-release.sh` builds the Windows installer on Linux. It needs Docker, a network connection, about 25 GB of disk and about an hour the first time.

```bash
scripts/build-release.sh
```

The result is `installers/Halo-Setup.exe` with its SHA-256. Everything runs in the image described by `scripts/build-release.Dockerfile`: nothing is installed on the machine. The installer is not signed, and the update manifest is not made: that is the job of `server/release/publish.py`.

Downloads and build output stay in `.cache/linux`. Set `HALO_CACHE` to put them elsewhere, and `HALO_CPUS` or `HALO_MEMORY` to change the limits of the container (4 processors and 12 GB).

## What it does

These are the steps `halo`, `notes`, `translation` and `installer`. Name one or more to run only those: `scripts/build-release.sh installer`.

1. Compiles `Halo.exe` and `uninstall.exe` with [cargo-xwin](https://github.com/rust-cross/cargo-xwin), which downloads Microsoft's headers and libraries. Using them means accepting the [Visual Studio licence](https://go.microsoft.com/fwlink/?LinkId=2086102).
2. Compiles `halo-note.exe` with its `dist` profile.
3. Compiles the translation engine, `VNotch.Translation.dll`, with clang-cl.
4. Puts together the files of the installer in `release`, then runs NSIS.

The versions, the checksums and the list of files are read from `Stage-ReleasePayload.ps1`, `Stage-MlRuntime.ps1` and `Build-TranslationRuntime.ps1`. Change them there and both builds follow.

## Two Windows tools

Halo notes needs two programs of the Windows SDK that do not exist on Linux.

- **fxc.exe** compiles its Direct3D shaders. The script takes it from the NuGet package `Microsoft.Windows.SDK.CPP`, with the `d3dcompiler_47.dll` it needs, and runs it under Wine. The shaders go to `GPUI_SHADERS_DIR`, and are compiled again only when `shaders.hlsl` changes.
- **rc.exe** adds the icon and the version. The image has a two-line script with that name which calls `llvm-rc`.

The Visual C++ runtime (`vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll`, `msvcp140_1.dll`) comes from the `msvc-runtime` package on PyPI, which repackages Microsoft's files.

## Differences from the Windows build

- `b.ps1` packs the files with 7-Zip when it is installed. Here NSIS compresses them itself.
- `halo-note.exe` uses thin LTO and has no debug information. The full LTO of its `dist` profile needs more than 13 GB of memory here.
- `b.ps1` can sign the programs with a certificate. This script cannot.

Try the installer on a real Windows PC before publishing it. Wine is enough to check that it installs and uninstalls, not that Halo works.
