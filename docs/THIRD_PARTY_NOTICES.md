# Third-party notices

Halo is distributed under the [Apache License 2.0](../LICENSE). It is built on other people's work, listed here with its licences. Each licence applies to the part it covers.

This is an inventory, not legal advice.

## V-Notch

The notch, its design and its settings come from [V-Notch](https://github.com/w0otdev/V-Notch), version 2.7.1 (unreleased source), Copyright 2026 w0otdev, with viper1aa, under the [Apache License 2.0](../LICENSE). V-Notch had no NOTICE file.

Halo changes V-Notch. The name, the logo, the settings, the installer and the updates differ, the notch can sit on every edge of the screen, and the tools of Halo are added. Files under `rust/crates/vnotch-*`, `Assets`, `Locales`, `Shaders`, `Tests`, `Tools`, `docs` and `scripts` may have been modified. Halo is not affiliated with the authors of V-Notch, and they do not endorse it.

## Quiet

Halo notes, in the `notes` folder, is a modified copy of [Quiet](https://github.com/s1dashu/quiet-md), Copyright (c) 2026 s1dashu, under the MIT licence in [notes/LICENSE](../notes/LICENSE). Its name, its look and its update path were changed. It has its own list of third-party parts: [notes/THIRD_PARTY.md](../notes/THIRD_PARTY.md). Both files are installed in `licenses/halo-note`.

Halo is not affiliated with the authors of Quiet, and they do not endorse it.

## Lucide

The icons of Halo's tools (`rust/crates/vnotch-app/src/halo/icons.png`) come from [Lucide](https://lucide.dev), Copyright (c) Lucide Icons and Contributors, under the ISC licence. Part of them derives from Feather, Copyright (c) Cole Bemis, under the MIT licence. Both texts are in [licenses/Lucide-ISC.txt](licenses/Lucide-ISC.txt).

## Phosphor Icons

Spotlight's file, folder, application fallback and calculator vectors in
`rust/crates/vnotch-app/src/spotlight_solid_icons.rs` use the filled paths from
[Phosphor Icons](https://github.com/phosphor-icons/core/tree/2b75f3ad12b420c9504ef05df8d2564a28f8500e/assets/fill)
at revision `2b75f3ad12b420c9504ef05df8d2564a28f8500e`, retrieved December 10, 2026:
`file`, `file-code`, `file-text`, `file-zip`, `file-pdf`, `file-image`, `file-audio`,
`file-video`, `folder`, `app-window` and `calculator` (each `*-fill.svg`). The SVG
paths are unchanged, scaled from a 256-unit viewport to a 24-unit icon canvas
and rendered in the active foreground color. Copyright (c) 2023 Phosphor Icons,
MIT; the complete license ships as `licenses/PhosphorIcons-MIT.txt`.
These are open-source alternatives, not Apple's SF Symbols.

Lucide icons also stand in the clipboard tray (`tray-app-icons.png`) and in some cells of `mixer-icons.png` and `settings-icons.png`, and give five outlines of `settings-header.json`, in the same folder. `Tools/Icons/build_icons.py` places them.

## Inter

`Fonts/HaloRounded-Heavy.ttf`, the font of the interface, is a modified version of [Inter](https://github.com/rsms/inter), Copyright 2020 The Inter Project Authors, under the SIL Open Font License 1.1 in [licenses/Inter-OFL.txt](licenses/Inter-OFL.txt). It is heavier, its corners are round, its spacing and vertical metrics differ, and seven signs were added. It has its own name, and stays under the same licence. `Tools/Fonts/build_halo_rounded.py` makes it from the [variable font](https://github.com/google/fonts/tree/main/ofl/inter). The authors of Inter do not endorse it.

The words kept as pictures in `rust/crates/vnotch-app/src/icons.png` are set in Inter Bold.

The icon fonts Segoe Fluent Icons and Segoe MDL2 Assets are those of Windows. Halo asks Windows for them and does not contain them.

## flag-icons

The flags in `Assets/Flags` are made from [flag-icons](https://github.com/lipis/flag-icons) 7.10.0, Copyright (c) 2013 Panayiotis Lipiridis, under the MIT licence in [licenses/FlagIcons-MIT.txt](licenses/FlagIcons-MIT.txt). The wave was added.

## Brand marks

The licences below cover the drawings. The names and marks still belong to their owners, and the licence of Halo gives no right to them. Halo shows a mark only to name the service it stands for.

The marks of Claude, GitHub, Facebook and Discord come from [Simple Icons](https://github.com/simple-icons/simple-icons) 16.42.0, under CC0 1.0. Claude is a trademark of Anthropic.

`Assets/Brands/codex.svg` is the Codex cloud-terminal mark distributed by
[Lobe Icons](https://github.com/lobehub/lobe-icons/blob/63c800e3db6427b3f156f7b88d426ccb3f7277a1/packages/static-svg/icons/codex.svg)
under MIT. Its full upstream license is bundled as `licenses/LobeIcons-MIT.txt`.
Codex and its mark remain trademarks of OpenAI. Source URLs, retrieval date, and
SHA-256 hashes are recorded in `Assets/Brands/sources.json`. The marks identify
the connected services; no sponsorship or endorsement is implied.

Spotlight also bundles the unmodified monochrome `openai.svg`, `gemini.svg`,
and `deepseek.svg` marks from the same pinned Lobe Icons revision under MIT.
The existing `licenses/LobeIcons-MIT.txt` covers these assets. Their source URLs,
retrieval dates and SHA-256 hashes are recorded in `Assets/Brands/sources.json`.
OpenAI, Gemini and DeepSeek remain trademarks of their respective owners.

## Thinking Orbs

The native Rust Thinking Orb renderer in `rust/crates/vnotch-app` and
`rust/crates/vnotch-core` adapts the Working, Composing, Searching,
Listening, Shaping and Solving particle geometry, presets and transitions from
[Thinking Orbs by Jakub Antalik](https://github.com/Jakubantalik/thinking-orbs/tree/de85557ca220332586d070d8788c0e1d6e877a0d),
as demonstrated in [Details.so Orb 01](https://www.details.so/vault/orb-01),
with visibility-aware scheduling and reduced motion support. Chat uses the
Details demo's interpolated 40px presets and 480ms blur/fade transition; its
golden vectors are recorded in `Tests/Fixtures/agent-orb-details-golden.json`.
Copyright (c) 2026 Jakub Antalik, MIT; the full license is bundled
as `licenses/ThinkingOrbs-MIT.txt`.

## OverShifted/LiquidGlass - MIT

Copyright (c) 2026 Sepehr Kalanaki (OverShifted). The adapted refraction formulas and noise in Shaders/LiquidGlassRefraction.hlsl are based on this project. Halo contains a modified HLSL adaptation for its Direct3D 11 rendering pipeline. License reference commit: 3797fa541c1f026c521a75885ee271f03bdf9f0f; the original adaptation commit is not recorded.

Complete upstream license: <https://raw.githubusercontent.com/OverShifted/LiquidGlass/3797fa541c1f026c521a75885ee271f03bdf9f0f/LICENSE>

~~~text
MIT License

Copyright (c) 2026 Sepehr Kalanaki

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
~~~

## YOLOX-Nano ONNX model

`Models/yolox_nano.onnx` is the unmodified YOLOX-Nano asset published by
Megvii-BaseDetection in [YOLOX release 0.1.1rc0](https://github.com/Megvii-BaseDetection/YOLOX/releases/tag/0.1.1rc0).
YOLOX is published under [Apache-2.0](https://github.com/Megvii-BaseDetection/YOLOX/blob/6ddff4824372906469a7fae2dc3206c7aa4bbaee/LICENSE),
Copyright (c) 2021–2022 Megvii Inc. The complete upstream license/copyright is
distributed as `Models/YOLOX-LICENSE.txt`. `Models/model-provenance.json` records
the upstream download, reference commit, exact SHA-256 and inference contract.
Installer builds reject unreviewed or modified model bytes.

## ONNX Runtime, DirectML and llama.cpp

| Library | Licence | Source |
| --- | --- | --- |
| Microsoft.ML.OnnxRuntime.DirectML 1.24.4 (`onnxruntime.dll`) | MIT, in `licenses/OnnxRuntime-1.24.4.txt` | <https://github.com/microsoft/onnxruntime> |
| Microsoft.AI.DirectML 1.15.4 (`DirectML.dll`) | Microsoft Software License, in `licenses/DirectML-1.15.4.txt` | <https://github.com/microsoft/DirectML> |
| LLamaSharp.Backend.Cpu 0.27.0 (native files) | MIT, with the notices in `Assets/Translation/Licenses` | <https://github.com/SciSharp/LLamaSharp/tree/v0.27.0> |
| LLamaSharp.Backend.Vulkan.Windows 0.27.0 | Same. Not in the installer: downloaded from NuGet for translation on the graphics card | <https://github.com/SciSharp/LLamaSharp/tree/v0.27.0> |

## Offline translation runtime and optional model

The default model is SMaLL-100 INT8, from [solavr/small100-ctranslate2-int8](https://huggingface.co/solavr/small100-ctranslate2-int8). It is downloaded from Hugging Face when you ask for it, with its own licence and notice. See [TRANSLATION_LITE.md](TRANSLATION_LITE.md).

A larger model on offer is [Qwen3-4B-Instruct-2507](https://huggingface.co/Qwen/Qwen3-4B-Instruct-2507), quantized as Q4_K_M by [Unsloth](https://huggingface.co/unsloth/Qwen3-4B-Instruct-2507-GGUF) (Apache-2.0). The download is pinned to revision `a06e946bb6b655725eafa393f4a9745d460374c9`; exact filename, size, SHA-256, original model revision and provenance limits are in `Assets/Translation/model-provenance.json` and `rust/crates/vnotch-core/src/translation/policy.rs`. Model weights are downloaded or imported only on the user's explicit action and are excluded from the installer. The unchanged upstream Apache-2.0 text is distributed in `Assets/Translation/Licenses/Qwen-Apache-2.0.txt`.

Native `llama.cpp` / `ggml` binaries from `LLamaSharp.Backend.Cpu` and optional `LLamaSharp.Backend.Vulkan.Windows` 0.27.0 are loaded dynamically as runtime dependencies. Full collected license/copyright notices are distributed in `Assets/Translation/Licenses/LLamaSharp-Native-CPU.txt` and `LLamaSharp-Native-Vulkan.txt`. These include the SciSharp/llama.cpp/ggml MIT notices and applicable bundled vendor texts. The package-declared llama.cpp revision differs from the tag's submodule reference; this is documented in the collected notices. The upstream backend packages do not provide an exact binary build SBOM; conversion and binary builds were not independently reproduced.

The light translation runtime, in the `translation` folder, is made of `VNotch.Translation.dll` (Halo's own bridge, from V-Notch), [CTranslate2](https://github.com/OpenNMT/CTranslate2) 4.9.0 (MIT), [SentencePiece](https://github.com/google/sentencepiece) (Apache-2.0) with Abseil, Protobuf, FlatBuffers, utf8_range, darts-clone and libsais, Intel's OpenMP runtime `libiomp5md.dll` as shipped in the official CTranslate2 package, and Microsoft's Visual C++ runtime files. `scripts/Build-TranslationRuntime.ps1` copies the licence of each into `translation/licenses`.

### Additional optional translation models

The selectable catalog also includes TranslateGemma 4B/12B (Gemma terms), Hunyuan-MT 7B (Tencent Hunyuan terms), Qwen2.5 14B, Qwen3 14B, Qwen3.5 27B and Gemma 4 26B A4B/31B (Apache-2.0). Weights are not bundled. Community GGUF conversions are identified separately from the original publishers. Pinned revisions, asset sizes and SHA-256 values are in `rust/crates/vnotch-core/src/translation/policy.rs`. The source button in Settings opens the selected repository and its license information before download.

## 7-Zip installer extraction module

Installers built with 7-Zip use its console self-extraction module, copyright
Igor Pavlov, under the GNU LGPL. The corresponding distribution notice ships
in `licenses/7-Zip.txt`. [7-Zip source releases](https://www.7-zip.org/download.html)

## hidapi-rs

Halo uses the native Windows backend of hidapi 2.6.7 for USB battery reports. [hidapi-rs](https://github.com/ruabmbua/hidapi-rs)

Copyright 2017 The hidapi-rs Developers

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES
OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Fonts of the website

`server/site/static/fonts` holds [Inter](https://github.com/rsms/inter) and [Manrope](https://github.com/sharanda/manrope), both under the SIL Open Font License 1.1. They are used by the site only.

## WinDivert

[WinDivert](https://github.com/basil00/WinDivert) (LGPL-3.0 or GPL-2.0) is not part of Halo. The network limiter uses it only if you put it on the PC yourself.

## Online services

Halo can ask online services for weather, lyrics, covers, subtitles, exchange rates and AI answers. They are listed in the [privacy policy](PRIVACY_POLICY.md). None is part of Halo. What they return stays under their terms and the rights of its owners, and the licence of Halo gives no right to it.

## Rust crates

These crates are linked into `Halo.exe` or `uninstall.exe`. Their licence texts are in [licenses/Rust-crates.txt](licenses/Rust-crates.txt). The symphonia crates are under MPL-2.0, are used unmodified, and their source is at the address below.

| Crate | Version | Licence |
| --- | --- | --- |
| [adler2](https://github.com/oyvindln/adler2) | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| [aead](https://github.com/RustCrypto/traits) | 0.6.1 | MIT OR Apache-2.0 |
| [aes](https://github.com/RustCrypto/block-ciphers) | 0.9.4 | MIT OR Apache-2.0 |
| [aes-gcm](https://github.com/RustCrypto/AEADs) | 0.11.1 | Apache-2.0 OR MIT |
| [aho-corasick](https://github.com/BurntSushi/aho-corasick) | 1.1.5 | Unlicense OR MIT |
| [aligned](https://github.com/rust-embedded-community/aligned) | 0.4.3 | MIT OR Apache-2.0 |
| [aligned-vec](https://github.com/sarah-ek/aligned-vec/) | 0.6.4 | MIT |
| [allocator-api2](https://github.com/zakarumych/allocator-api2) | 0.2.22 | MIT OR Apache-2.0 |
| [anyhow](https://github.com/dtolnay/anyhow) | 1.0.105 | MIT OR Apache-2.0 |
| [arboard](https://github.com/1Password/arboard) | 3.7.0 | MIT OR Apache-2.0 |
| [arg_enum_proc_macro](https://github.com/lu-zero/arg_enum_proc_macro) | 0.3.4 | MIT |
| [argon2](https://github.com/RustCrypto/password-hashes) | 0.6.0 | MIT OR Apache-2.0 |
| [arrayvec](https://github.com/bluss/arrayvec) | 0.7.9 | MIT OR Apache-2.0 |
| [as-slice](https://github.com/japaric/as-slice) | 0.2.1 | MIT OR Apache-2.0 |
| [atomic-waker](https://github.com/smol-rs/atomic-waker) | 1.1.2 | Apache-2.0 OR MIT |
| [av-scenechange](https://github.com/rust-av/av-scenechange) | 0.14.1 | MIT |
| [av1-grain](https://github.com/rust-av/av1-grain) | 0.2.5 | BSD-2-Clause |
| [avif-serialize](https://github.com/kornelski/avif-serialize) | 0.8.9 | BSD-3-Clause |
| [base16ct](https://github.com/RustCrypto/formats) | 1.0.0 | Apache-2.0 OR MIT |
| [base64](https://github.com/marshallpierce/rust-base64) | 0.23.1 | MIT OR Apache-2.0 |
| [base64ct](https://github.com/RustCrypto/formats) | 1.8.3 | Apache-2.0 OR MIT |
| [bitflags](https://github.com/bitflags/bitflags) | 1.3.2 | MIT/Apache-2.0 |
| [bitflags](https://github.com/bitflags/bitflags) | 2.13.2 | MIT OR Apache-2.0 |
| [bitstream-io](https://github.com/tuffy/bitstream-io) | 4.11.0 | MIT/Apache-2.0 |
| [blake2](https://github.com/RustCrypto/hashes) | 0.11.0 | MIT OR Apache-2.0 |
| [block-buffer](https://github.com/RustCrypto/utils) | 0.10.4 | MIT OR Apache-2.0 |
| [block-buffer](https://github.com/RustCrypto/utils) | 0.12.1 | MIT OR Apache-2.0 |
| [bumpalo](https://github.com/fitzgen/bumpalo) | 3.20.4 | MIT OR Apache-2.0 |
| [bytemuck](https://github.com/Lokathor/bytemuck) | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| [byteorder](https://github.com/BurntSushi/byteorder) | 1.5.1 | Unlicense OR MIT |
| [byteorder-lite](https://github.com/image-rs/byteorder-lite) | 0.1.0 | Unlicense OR MIT |
| [bytes](https://github.com/tokio-rs/bytes) | 1.12.2 | MIT |
| [cfg-if](https://github.com/rust-lang/cfg-if) | 1.0.5 | MIT OR Apache-2.0 |
| [chacha20](https://github.com/RustCrypto/stream-ciphers) | 0.10.2 | MIT OR Apache-2.0 |
| [chacha20poly1305](https://github.com/RustCrypto/AEADs) | 0.11.0 | Apache-2.0 OR MIT |
| [chrono](https://github.com/chronotope/chrono) | 0.4.46 | MIT OR Apache-2.0 |
| [chrono-tz](https://github.com/chronotope/chrono-tz) | 0.10.4 | MIT OR Apache-2.0 |
| [cipher](https://github.com/RustCrypto/traits) | 0.5.2 | MIT OR Apache-2.0 |
| [clipboard-win](https://github.com/DoumanAsh/clipboard-win) | 5.5.1 | BSL-1.0 |
| [cmov](https://github.com/RustCrypto/utils) | 0.5.4 | Apache-2.0 OR MIT |
| [cobs](https://github.com/jamesmunns/cobs.rs) | 0.3.0 | MIT OR Apache-2.0 |
| [color_quant](https://github.com/image-rs/color_quant.git) | 1.1.0 | MIT |
| [const-oid](https://github.com/RustCrypto/formats) | 0.10.3 | Apache-2.0 OR MIT |
| [constant_time_eq](https://codeberg.org/cesarb/constant_time_eq) | 0.6.2 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| [core_detect](https://github.com/thomcc/core_detect) | 1.0.0 | MIT/Apache-2.0 |
| [cpal](https://github.com/RustAudio/cpal) | 0.18.2 | Apache-2.0 |
| [cpubits](https://github.com/RustCrypto/utils) | 0.1.1 | MIT OR Apache-2.0 |
| [cpufeatures](https://github.com/RustCrypto/utils) | 0.3.1 | MIT OR Apache-2.0 |
| [crc](https://github.com/mrhooray/crc-rs.git) | 3.4.0 | MIT OR Apache-2.0 |
| [crc-catalog](https://github.com/akhilles/crc-catalog.git) | 2.5.0 | MIT OR Apache-2.0 |
| [crc32fast](https://github.com/srijs/rust-crc32fast) | 1.5.6 | MIT OR Apache-2.0 |
| [crossbeam-channel](https://github.com/crossbeam-rs/crossbeam) | 0.5.17 | MIT OR Apache-2.0 |
| [crossbeam-deque](https://github.com/crossbeam-rs/crossbeam) | 0.8.8 | MIT OR Apache-2.0 |
| [crossbeam-epoch](https://github.com/crossbeam-rs/crossbeam) | 0.9.21 | MIT OR Apache-2.0 |
| [crossbeam-utils](https://github.com/crossbeam-rs/crossbeam) | 0.8.23 | MIT OR Apache-2.0 |
| [crypto-bigint](https://github.com/RustCrypto/crypto-bigint) | 0.7.11 | Apache-2.0 OR MIT |
| [crypto-common](https://github.com/RustCrypto/traits) | 0.1.7 | MIT OR Apache-2.0 |
| [crypto-common](https://github.com/RustCrypto/traits) | 0.2.2 | MIT OR Apache-2.0 |
| [ctr](https://github.com/RustCrypto/block-modes) | 0.10.1 | MIT OR Apache-2.0 |
| [ctutils](https://github.com/RustCrypto/utils) | 0.4.8 | Apache-2.0 OR MIT |
| [dasp_sample](https://github.com/rustaudio/sample.git) | 0.11.0 | MIT OR Apache-2.0 |
| [data-encoding](https://github.com/ia0/data-encoding) | 2.12.0 | MIT |
| [der](https://github.com/RustCrypto/formats) | 0.8.3 | Apache-2.0 OR MIT |
| [digest](https://github.com/RustCrypto/traits) | 0.10.7 | MIT OR Apache-2.0 |
| [digest](https://github.com/RustCrypto/traits) | 0.11.3 | MIT OR Apache-2.0 |
| [displaydoc](https://github.com/yaahc/displaydoc) | 0.2.7 | MIT OR Apache-2.0 |
| [document-features](https://github.com/slint-ui/document-features) | 0.2.12 | MIT OR Apache-2.0 |
| [ecdsa](https://github.com/RustCrypto/signatures) | 0.17.1 | Apache-2.0 OR MIT |
| [either](https://github.com/rayon-rs/either) | 1.19.0 | MIT OR Apache-2.0 |
| [elliptic-curve](https://github.com/RustCrypto/traits) | 0.14.3 | Apache-2.0 OR MIT |
| [embedded-io](https://github.com/embassy-rs/embedded-io) | 0.4.0 | MIT OR Apache-2.0 |
| [embedded-io](https://github.com/rust-embedded/embedded-hal) | 0.6.1 | MIT OR Apache-2.0 |
| [encoding_rs](https://github.com/hsivonen/encoding_rs) | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| [equator](https://github.com/sarah-ek/equator/) | 0.4.2 | MIT |
| [equator-macro](https://github.com/sarah-ek/equator/) | 0.4.2 | MIT |
| [equivalent](https://github.com/indexmap-rs/equivalent) | 1.0.3 | Apache-2.0 OR MIT |
| [error-code](https://github.com/DoumanAsh/error-code) | 3.4.1 | BSL-1.0 |
| [extended](https://github.com/depp/extended-rs) | 0.1.0 | MIT |
| [fallible-iterator](https://github.com/sfackler/rust-fallible-iterator) | 0.3.0 | MIT/Apache-2.0 |
| [fallible-streaming-iterator](https://github.com/sfackler/fallible-streaming-iterator) | 0.1.9 | MIT/Apache-2.0 |
| [fast_image_resize](https://github.com/cykooz/fast_image_resize) | 6.2.0 | MIT OR Apache-2.0 |
| [fax](https://github.com/pdf-rs/fax) | 0.2.7 | MIT |
| [fdeflate](https://github.com/image-rs/fdeflate) | 0.3.7 | MIT OR Apache-2.0 |
| [ff](https://github.com/zkcrypto/ff) | 0.14.0 | MIT/Apache-2.0 |
| [flacenc](https://github.com/yotarok/flacenc-rs/) | 0.5.1 | Apache-2.0 |
| [flate2](https://github.com/rust-lang/flate2-rs) | 1.1.11 | MIT OR Apache-2.0 |
| [fnv](https://github.com/servo/rust-fnv) | 1.0.7 | Apache-2.0 / MIT |
| [foldhash](https://github.com/orlp/foldhash) | 0.1.5 | Zlib |
| [foldhash](https://github.com/orlp/foldhash) | 0.2.0 | Zlib |
| [form_urlencoded](https://github.com/servo/rust-url) | 1.2.3 | MIT OR Apache-2.0 |
| [futures-channel](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-core](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-sink](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-task](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 |
| [futures-util](https://github.com/rust-lang/futures-rs) | 0.3.34 | MIT OR Apache-2.0 |
| [generic-array](https://github.com/fizyk20/generic-array.git) | 0.14.7 | MIT |
| [getrandom](https://github.com/rust-random/getrandom) | 0.2.17 | MIT OR Apache-2.0 |
| [getrandom](https://github.com/rust-random/getrandom) | 0.4.3 | MIT OR Apache-2.0 |
| [ghash](https://github.com/RustCrypto/universal-hashes) | 0.6.0 | Apache-2.0 OR MIT |
| [gif](https://github.com/image-rs/image-gif) | 0.14.2 | MIT OR Apache-2.0 |
| [group](https://github.com/zkcrypto/group) | 0.14.0 | MIT/Apache-2.0 |
| [h2](https://github.com/hyperium/h2) | 0.4.21 | MIT |
| [half](https://github.com/VoidStarKat/half-rs) | 2.7.1 | MIT OR Apache-2.0 |
| [hash32](https://github.com/japaric/hash32) | 0.3.1 | MIT OR Apache-2.0 |
| [hashbrown](https://github.com/rust-lang/hashbrown) | 0.15.5 | MIT OR Apache-2.0 |
| [hashbrown](https://github.com/rust-lang/hashbrown) | 0.17.2 | MIT OR Apache-2.0 |
| [hashlink](https://github.com/djc/hashlink) | 0.12.3 | MIT OR Apache-2.0 |
| [heapless](https://github.com/rust-embedded/heapless) | 0.8.0 | MIT OR Apache-2.0 |
| [hmac](https://github.com/RustCrypto/MACs) | 0.13.0 | MIT OR Apache-2.0 |
| [hound](https://github.com/ruuda/hound) | 3.5.1 | Apache-2.0 |
| [http](https://github.com/hyperium/http) | 1.5.0 | MIT OR Apache-2.0 |
| [http-body](https://github.com/hyperium/http-body) | 1.1.0 | MIT |
| [http-body-util](https://github.com/hyperium/http-body) | 0.1.5 | MIT |
| [httparse](https://github.com/seanmonstar/httparse) | 1.10.1 | MIT OR Apache-2.0 |
| [hybrid-array](https://github.com/RustCrypto/hybrid-array) | 0.4.15 | MIT OR Apache-2.0 |
| [hyper](https://github.com/hyperium/hyper) | 1.13.0 | MIT |
| [hyper-rustls](https://github.com/rustls/hyper-rustls) | 0.27.10 | Apache-2.0 OR ISC OR MIT |
| [hyper-tls](https://github.com/hyperium/hyper-tls) | 0.6.0 | MIT/Apache-2.0 |
| [hyper-util](https://github.com/hyperium/hyper-util) | 0.1.21 | MIT |
| [icu_collections](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 |
| [icu_locale_core](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 |
| [icu_normalizer](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 |
| [icu_normalizer_data](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 |
| [icu_properties](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 |
| [icu_properties_data](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 |
| [icu_provider](https://github.com/unicode-org/icu4x) | 2.4.0 | Unicode-3.0 |
| [idna](https://github.com/servo/rust-url/) | 1.1.0 | MIT OR Apache-2.0 |
| [idna_adapter](https://github.com/hsivonen/idna_adapter) | 1.2.2 | Apache-2.0 OR MIT |
| [image](https://github.com/image-rs/image) | 0.25.10 | MIT OR Apache-2.0 |
| [image-webp](https://github.com/image-rs/image-webp) | 0.2.4 | MIT OR Apache-2.0 |
| [imgref](https://github.com/kornelski/imgref) | 1.12.3 | CC0-1.0 OR Apache-2.0 |
| [indexmap](https://github.com/indexmap-rs/indexmap) | 2.14.2 | Apache-2.0 OR MIT |
| [inout](https://github.com/RustCrypto/utils) | 0.2.6 | MIT OR Apache-2.0 |
| [ipnet](https://github.com/krisprice/ipnet) | 2.12.2 | MIT OR Apache-2.0 |
| [itertools](https://github.com/rust-itertools/itertools) | 0.14.0 | MIT OR Apache-2.0 |
| [itoa](https://github.com/dtolnay/itoa) | 1.0.19 | MIT OR Apache-2.0 |
| [lazy_static](https://github.com/rust-lang-nursery/lazy-static.rs) | 1.5.1 | MIT OR Apache-2.0 |
| [libc](https://github.com/rust-lang/libc) | 0.2.191 | MIT OR Apache-2.0 |
| [libloading](https://github.com/nagisa/rust_libloading/) | 0.9.1 | ISC |
| [libsqlite3-sys](https://github.com/rusqlite/rusqlite) | 0.40.0 | MIT |
| [libwebp-sys](https://github.com/NoXF/libwebp-sys) | 0.9.6 | MIT |
| [litemap](https://github.com/unicode-org/icu4x) | 0.8.3 | Unicode-3.0 |
| [litrs](https://github.com/LukasKalbertodt/litrs) | 1.1.0 | MIT OR Apache-2.0 |
| [lock_api](https://github.com/Amanieu/parking_lot) | 0.5.0 | MIT OR Apache-2.0 |
| [lofty](https://github.com/Serial-ATA/lofty-rs) | 0.25.5 | MIT OR Apache-2.0 |
| [lofty_attr](https://github.com/Serial-ATA/lofty-rs) | 0.13.0 | MIT OR Apache-2.0 |
| [log](https://github.com/rust-lang/log) | 0.4.35 | MIT OR Apache-2.0 |
| [loop9](https://gitlab.com/kornelski/loop9.git) | 0.1.5 | MIT |
| [maybe-rayon](https://github.com/shssoichiro/maybe-rayon) | 0.1.1 | MIT |
| [md-5](https://github.com/RustCrypto/hashes) | 0.10.6 | MIT OR Apache-2.0 |
| [memchr](https://github.com/BurntSushi/memchr) | 2.8.3 | Unlicense OR MIT |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| [miniz_oxide](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| [mio](https://github.com/tokio-rs/mio) | 1.2.5 | MIT |
| [moxcms](https://github.com/awxkee/moxcms.git) | 0.8.1 | BSD-3-Clause OR Apache-2.0 |
| [multiversion_no_op](https://github.com/hsivonen/multiversion_no_op) | 1.0.0 | Apache-2.0 OR MIT |
| [native-tls](https://github.com/rust-native-tls/rust-native-tls) | 0.2.18 | MIT OR Apache-2.0 |
| [new_debug_unreachable](https://github.com/mbrubeck/rust-debug-unreachable) | 1.0.6 | MIT |
| [no_std_io2](https://github.com/wcampbell0x2a/no-std-io2) | 0.9.4 | Apache-2.0 OR MIT |
| [nom](https://github.com/rust-bakery/nom) | 8.0.0 | MIT |
| [noop_proc_macro](https://github.com/lu-zero/noop_proc_macro) | 0.3.0 | MIT |
| [ntapi](https://github.com/MSxDOS/ntapi) | 0.4.3 | Apache-2.0 OR MIT |
| [num-bigint](https://github.com/rust-num/num-bigint) | 0.4.8 | MIT OR Apache-2.0 |
| [num-derive](https://github.com/rust-num/num-derive) | 0.4.2 | MIT OR Apache-2.0 |
| [num-integer](https://github.com/rust-num/num-integer) | 0.1.47 | MIT OR Apache-2.0 |
| [num-rational](https://github.com/rust-num/num-rational) | 0.4.2 | MIT OR Apache-2.0 |
| [num-traits](https://github.com/rust-num/num-traits) | 0.2.19 | MIT OR Apache-2.0 |
| [ogg_pager](https://github.com/Serial-ATA/lofty-rs) | 0.8.0 | MIT OR Apache-2.0 |
| [once_cell](https://github.com/matklad/once_cell) | 1.21.4 | MIT OR Apache-2.0 |
| [p256](https://github.com/RustCrypto/elliptic-curves) | 0.14.0 | Apache-2.0 OR MIT |
| [parking_lot](https://github.com/Amanieu/parking_lot) | 0.13.0 | MIT OR Apache-2.0 |
| [parking_lot_core](https://github.com/Amanieu/parking_lot) | 0.10.0 | MIT OR Apache-2.0 |
| [password-hash](https://github.com/RustCrypto/traits) | 0.6.1 | MIT OR Apache-2.0 |
| [paste](https://github.com/dtolnay/paste) | 1.0.15 | MIT OR Apache-2.0 |
| [pastey](https://github.com/as1100k/pastey) | 0.1.1 | MIT OR Apache-2.0 |
| [pbkdf2](https://github.com/RustCrypto/password-hashes) | 0.13.0 | MIT OR Apache-2.0 |
| [pem-rfc7468](https://github.com/RustCrypto/formats) | 1.0.0 | Apache-2.0 OR MIT |
| [percent-encoding](https://github.com/servo/rust-url/) | 2.3.2 | MIT OR Apache-2.0 |
| [phc](https://github.com/RustCrypto/formats) | 0.6.1 | Apache-2.0 OR MIT |
| [phf](https://github.com/rust-phf/rust-phf) | 0.12.1 | MIT |
| [phf_shared](https://github.com/rust-phf/rust-phf) | 0.12.1 | MIT |
| [pin-project-lite](https://github.com/taiki-e/pin-project-lite) | 0.2.19 | Apache-2.0 OR MIT |
| [pkcs8](https://github.com/RustCrypto/formats) | 0.11.0 | Apache-2.0 OR MIT |
| [png](https://github.com/image-rs/image-png) | 0.18.1 | MIT OR Apache-2.0 |
| [poly1305](https://github.com/RustCrypto/universal-hashes) | 0.9.1 | Apache-2.0 OR MIT |
| [polyval](https://github.com/RustCrypto/universal-hashes) | 0.7.3 | Apache-2.0 OR MIT |
| [postcard](https://github.com/jamesmunns/postcard) | 1.2.0 | MIT OR Apache-2.0 |
| [potential_utf](https://github.com/unicode-org/icu4x) | 0.1.6 | Unicode-3.0 |
| [primefield](https://github.com/RustCrypto/elliptic-curves) | 0.14.0 | Apache-2.0 OR MIT |
| [primeorder](https://github.com/RustCrypto/elliptic-curves) | 0.14.0 | Apache-2.0 OR MIT |
| [proc-macro2](https://github.com/dtolnay/proc-macro2) | 1.0.107 | MIT OR Apache-2.0 |
| [profiling](https://github.com/aclysma/profiling) | 1.0.18 | MIT OR Apache-2.0 |
| [profiling-procmacros](https://github.com/aclysma/profiling) | 1.0.18 | MIT OR Apache-2.0 |
| [pulldown-cmark](https://github.com/raphlinus/pulldown-cmark) | 0.13.6 | MIT |
| [pure-rust-locales](https://github.com/cecton/pure-rust-locales) | 0.8.2 | MIT OR Apache-2.0 |
| [pxfm](https://github.com/awxkee/pxfm) | 0.1.30 | BSD-3-Clause OR Apache-2.0 |
| [quick-error](http://github.com/tailhook/quick-error) | 2.0.1 | MIT/Apache-2.0 |
| [quick-xml](https://github.com/tafia/quick-xml) | 0.41.0 | MIT |
| [quote](https://github.com/dtolnay/quote) | 1.0.47 | MIT OR Apache-2.0 |
| [rand](https://github.com/rust-random/rand) | 0.10.4 | MIT OR Apache-2.0 |
| [rand_core](https://github.com/rust-random/rand_core) | 0.10.1 | MIT OR Apache-2.0 |
| [rav1e](https://github.com/xiph/rav1e/) | 0.8.1 | BSD-2-Clause |
| [ravif](https://github.com/kornelski/cavif-rs) | 0.13.0 | BSD-3-Clause |
| [rayon](https://github.com/rayon-rs/rayon) | 1.12.0 | MIT OR Apache-2.0 |
| [rayon-core](https://github.com/rayon-rs/rayon) | 1.13.0 | MIT OR Apache-2.0 |
| [reqwest](https://github.com/seanmonstar/reqwest) | 0.13.5 | MIT OR Apache-2.0 |
| [rfc6979](https://github.com/RustCrypto/signatures) | 0.6.0 | Apache-2.0 OR MIT |
| [rgb](https://github.com/kornelski/rust-rgb) | 0.8.53 | MIT |
| [ring](https://github.com/briansmith/ring) | 0.17.14 | Apache-2.0 AND ISC |
| [rodio](https://github.com/RustAudio/rodio) | 0.23.0 | MIT OR Apache-2.0 |
| [rusqlite](https://github.com/rusqlite/rusqlite) | 0.43.0 | MIT |
| [rustls](https://github.com/rustls/rustls) | 0.23.46 | Apache-2.0 OR ISC OR MIT |
| [rustls-pki-types](https://github.com/rustls/pki-types) | 1.16.0 | MIT OR Apache-2.0 |
| [rustls-webpki](https://github.com/rustls/webpki) | 0.103.17 | ISC |
| [rustversion](https://github.com/dtolnay/rustversion) | 1.0.23 | MIT OR Apache-2.0 |
| [schannel](https://github.com/steffengy/schannel-rs) | 0.1.30 | MIT |
| [scopeguard](https://github.com/bluss/scopeguard) | 1.2.0 | MIT OR Apache-2.0 |
| [sec1](https://github.com/RustCrypto/formats) | 0.8.1 | Apache-2.0 OR MIT |
| [seq-macro](https://github.com/dtolnay/seq-macro) | 0.3.6 | MIT OR Apache-2.0 |
| [serde](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_core](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_derive](https://github.com/serde-rs/serde) | 1.0.230 | MIT OR Apache-2.0 |
| [serde_json](https://github.com/serde-rs/json) | 1.0.157 | MIT OR Apache-2.0 |
| [serde_spanned](https://github.com/toml-rs/toml) | 0.6.9 | MIT OR Apache-2.0 |
| [serdect](https://github.com/RustCrypto/formats) | 0.4.3 | Apache-2.0 OR MIT |
| [sha1](https://github.com/RustCrypto/hashes) | 0.11.0 | MIT OR Apache-2.0 |
| [sha2](https://github.com/RustCrypto/hashes) | 0.11.3 | MIT OR Apache-2.0 |
| [signature](https://github.com/RustCrypto/traits) | 3.0.0 | Apache-2.0 OR MIT |
| [simd-adler32](https://github.com/mcountryman/simd-adler32) | 0.3.10 | MIT |
| [simd_helpers](https://github.com/lu-zero/simd_helpers) | 0.1.1 | MIT |
| [simdutf8](https://github.com/rusticstuff/simdutf8) | 0.1.5 | MIT OR Apache-2.0 |
| [siphasher](https://github.com/jedisct1/rust-siphash) | 1.0.6 | MIT OR Apache-2.0 |
| [slab](https://github.com/tokio-rs/slab) | 0.4.12 | MIT |
| [smallvec](https://github.com/smallvec/smallvec) | 1.16.6 | MIT OR Apache-2.0 |
| [socket2](https://github.com/rust-lang/socket2) | 0.6.5 | MIT OR Apache-2.0 |
| [spki](https://github.com/RustCrypto/formats) | 0.8.1 | Apache-2.0 OR MIT |
| [stable_deref_trait](https://github.com/storyyeller/stable_deref_trait) | 1.2.1 | MIT OR Apache-2.0 |
| [subtle](https://github.com/dalek-cryptography/subtle) | 2.6.1 | BSD-3-Clause |
| [symphonia](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-bundle-flac](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-bundle-mp3](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-codec-aac](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-codec-pcm](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-codec-vorbis](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-core](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-format-isomp4](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-format-ogg](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-format-riff](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-metadata](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [symphonia-utils-xiph](https://github.com/pdeljanov/Symphonia) | 0.5.5 | MPL-2.0 |
| [syn](https://github.com/dtolnay/syn) | 2.0.119 | MIT OR Apache-2.0 |
| [syn](https://github.com/dtolnay/syn) | 3.0.10 | MIT OR Apache-2.0 |
| [sync_wrapper](https://github.com/Actyx/sync_wrapper) | 1.0.2 | Apache-2.0 |
| [synstructure](https://github.com/mystor/synstructure) | 0.14.0 | MIT |
| [sysinfo](https://github.com/GuillaumeGomez/sysinfo) | 0.40.5 | MIT |
| [thiserror](https://github.com/dtolnay/thiserror) | 2.0.21 | MIT OR Apache-2.0 |
| [thiserror-impl](https://github.com/dtolnay/thiserror) | 2.0.21 | MIT OR Apache-2.0 |
| [tiff](https://github.com/image-rs/image-tiff) | 0.11.3 | MIT |
| [tinystr](https://github.com/unicode-org/icu4x) | 0.8.5 | Unicode-3.0 |
| [tinyvec](https://github.com/Lokathor/tinyvec) | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| [tokio](https://github.com/tokio-rs/tokio) | 1.54.1 | MIT |
| [tokio-macros](https://github.com/tokio-rs/tokio) | 2.7.2 | MIT |
| [tokio-native-tls](https://github.com/tokio-rs/tls) | 0.3.1 | MIT |
| [tokio-rustls](https://github.com/rustls/tokio-rustls) | 0.26.6 | MIT OR Apache-2.0 |
| [tokio-util](https://github.com/tokio-rs/tokio) | 0.7.20 | MIT |
| [toml](https://github.com/toml-rs/toml) | 0.8.23 | MIT OR Apache-2.0 |
| [toml_datetime](https://github.com/toml-rs/toml) | 0.6.11 | MIT OR Apache-2.0 |
| [toml_edit](https://github.com/toml-rs/toml) | 0.22.27 | MIT OR Apache-2.0 |
| [toml_write](https://github.com/toml-rs/toml) | 0.1.2 | MIT OR Apache-2.0 |
| [tower](https://github.com/tower-rs/tower) | 0.5.3 | MIT |
| [tower-http](https://github.com/tower-rs/tower-http) | 0.6.11 | MIT |
| [tower-layer](https://github.com/tower-rs/tower) | 0.3.3 | MIT |
| [tower-service](https://github.com/tower-rs/tower) | 0.3.3 | MIT |
| [tracing](https://github.com/tokio-rs/tracing) | 0.1.44 | MIT |
| [tracing-core](https://github.com/tokio-rs/tracing) | 0.1.36 | MIT |
| [try-lock](https://github.com/seanmonstar/try-lock) | 0.2.5 | MIT |
| [typed-path](https://github.com/chipsenkbeil/typed-path) | 0.13.0 | MIT OR Apache-2.0 |
| [typenum](https://github.com/paholg/typenum) | 1.20.1 | MIT OR Apache-2.0 |
| [unicase](https://github.com/seanmonstar/unicase) | 2.10.0 | MIT OR Apache-2.0 |
| [unicode-ident](https://github.com/dtolnay/unicode-ident) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [unicode-normalization](https://github.com/unicode-rs/unicode-normalization) | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [universal-hash](https://github.com/RustCrypto/traits) | 0.6.1 | MIT OR Apache-2.0 |
| [untrusted](https://github.com/briansmith/untrusted) | 0.9.0 | ISC |
| [url](https://github.com/servo/rust-url) | 2.5.9 | MIT OR Apache-2.0 |
| [utf8_iter](https://github.com/hsivonen/utf8_iter) | 1.1.0 | Apache-2.0 OR MIT |
| [utf_types](https://github.com/hsivonen/utf_types) | 1.0.0 | Apache-2.0 OR MIT |
| [v_frame](https://github.com/rust-av/v_frame) | 0.3.9 | BSD-2-Clause |
| [want](https://github.com/seanmonstar/want) | 0.3.2 | MIT |
| [wasm-bindgen](https://github.com/wasm-bindgen/wasm-bindgen) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-macro](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-macro-support](https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support) | 0.2.130 | MIT OR Apache-2.0 |
| [wasm-bindgen-shared](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared) | 0.2.130 | MIT OR Apache-2.0 |
| [webp](https://github.com/jaredforth/webp.git) | 0.3.1 | MIT OR Apache-2.0 |
| [weezl](https://github.com/image-rs/weezl) | 0.1.12 | MIT OR Apache-2.0 |
| [whatlang](https://github.com/greyblake/whatlang-rs) | 0.18.0 | MIT |
| [winapi](https://github.com/retep998/winapi-rs) | 0.3.9 | MIT/Apache-2.0 |
| [windows](https://github.com/microsoft/windows-rs) | 0.61.3 | MIT OR Apache-2.0 |
| [windows](https://github.com/microsoft/windows-rs) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-collections](https://github.com/microsoft/windows-rs) | 0.2.0 | MIT OR Apache-2.0 |
| [windows-collections](https://github.com/microsoft/windows-rs) | 0.3.2 | MIT OR Apache-2.0 |
| [windows-core](https://github.com/microsoft/windows-rs) | 0.61.2 | MIT OR Apache-2.0 |
| [windows-core](https://github.com/microsoft/windows-rs) | 0.62.2 | MIT OR Apache-2.0 |
| [windows-future](https://github.com/microsoft/windows-rs) | 0.2.1 | MIT OR Apache-2.0 |
| [windows-future](https://github.com/microsoft/windows-rs) | 0.3.2 | MIT OR Apache-2.0 |
| [windows-implement](https://github.com/microsoft/windows-rs) | 0.60.2 | MIT OR Apache-2.0 |
| [windows-interface](https://github.com/microsoft/windows-rs) | 0.59.3 | MIT OR Apache-2.0 |
| [windows-link](https://github.com/microsoft/windows-rs) | 0.1.3 | MIT OR Apache-2.0 |
| [windows-link](https://github.com/microsoft/windows-rs) | 0.2.1 | MIT OR Apache-2.0 |
| [windows-numerics](https://github.com/microsoft/windows-rs) | 0.2.0 | MIT OR Apache-2.0 |
| [windows-numerics](https://github.com/microsoft/windows-rs) | 0.3.1 | MIT OR Apache-2.0 |
| [windows-registry](https://github.com/microsoft/windows-rs) | 0.6.1 | MIT OR Apache-2.0 |
| [windows-result](https://github.com/microsoft/windows-rs) | 0.3.4 | MIT OR Apache-2.0 |
| [windows-result](https://github.com/microsoft/windows-rs) | 0.4.1 | MIT OR Apache-2.0 |
| [windows-strings](https://github.com/microsoft/windows-rs) | 0.4.2 | MIT OR Apache-2.0 |
| [windows-strings](https://github.com/microsoft/windows-rs) | 0.5.1 | MIT OR Apache-2.0 |
| [windows-sys](https://github.com/microsoft/windows-rs) | 0.61.2 | MIT OR Apache-2.0 |
| [windows-threading](https://github.com/microsoft/windows-rs) | 0.1.0 | MIT OR Apache-2.0 |
| [windows-threading](https://github.com/microsoft/windows-rs) | 0.2.1 | MIT OR Apache-2.0 |
| [winnow](https://github.com/winnow-rs/winnow) | 0.7.15 | MIT |
| [wnaf](https://github.com/RustCrypto/elliptic-curves) | 0.14.1 | Apache-2.0 OR MIT |
| [writeable](https://github.com/unicode-org/icu4x) | 0.6.4 | Unicode-3.0 |
| [y4m](https://github.com/image-rs/y4m.git) | 0.8.0 | MIT |
| [yoke](https://github.com/unicode-org/icu4x) | 0.8.4 | Unicode-3.0 |
| [yoke-derive](https://github.com/unicode-org/icu4x) | 0.8.4 | Unicode-3.0 |
| [zerocopy](https://github.com/google/zerocopy) | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| [zerocopy-derive](https://github.com/google/zerocopy) | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| [zerofrom](https://github.com/unicode-org/icu4x) | 0.1.8 | Unicode-3.0 |
| [zerofrom-derive](https://github.com/unicode-org/icu4x) | 0.1.8 | Unicode-3.0 |
| [zeroize](https://github.com/RustCrypto/utils) | 1.9.2 | Apache-2.0 OR MIT |
| [zeroize_derive](https://github.com/RustCrypto/utils) | 1.5.0 | Apache-2.0 OR MIT |
| [zerotrie](https://github.com/unicode-org/icu4x) | 0.2.5 | Unicode-3.0 |
| [zerovec](https://github.com/unicode-org/icu4x) | 0.11.9 | Unicode-3.0 |
| [zerovec-derive](https://github.com/unicode-org/icu4x) | 0.11.7 | Unicode-3.0 |
| [zip](https://github.com/zip-rs/zip2) | 9.9.0 | MIT |
| [zlib-rs](https://github.com/trifectatechfoundation/zlib-rs) | 0.6.9 | Zlib |
| [zmij](https://github.com/dtolnay/zmij) | 1.0.23 | MIT |
| [zune-core](https://github.com/etemesi254/zune-image) | 0.5.3 | MIT OR Apache-2.0 OR Zlib |
| [zune-jpeg](https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg) | 0.5.15 | MIT OR Apache-2.0 OR Zlib |
