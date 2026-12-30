# Tools of scripts/build-release.sh: Rust for Windows, LLVM, Wine, CMake and NSIS.
FROM messense/cargo-xwin@sha256:f6767984464ce67e6647fa159194c302985bb82516f722576349b65a9d106e53
RUN apt-get update -qq \
    && apt-get install -y -qq --no-install-recommends jq nasm nsis unzip >/dev/null \
    && rm -rf /var/lib/apt/lists/*
RUN rustup toolchain install 1.100.1 --profile minimal -t x86_64-pc-windows-msvc \
    && rustup default 1.100.1
# halo-note's build script calls the Windows SDK's rc.exe as `rc.exe /nologo /fo OUT IN`.
RUN printf '#!/bin/sh\nexec llvm-rc /fo "$3" -- "$4"\n' > /usr/local/bin/rc.exe \
    && chmod +x /usr/local/bin/rc.exe
