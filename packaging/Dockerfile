# Makes the programs for Windows and Linux on one computer, and tests the game on Linux.
# This file is the same in Glimmerdeep, Loose Threads, and Speeders. Change it in all three games.
# Usage: see build.sh and test.sh in this folder. They give the values PROGRAM and NAME from the file game.sh.

FROM rust:1-bookworm AS base
RUN dpkg --add-architecture amd64 && apt-get update && apt-get install -y --no-install-recommends \
    pkg-config gcc-x86-64-linux-gnu libc6-dev-amd64-cross gcc-mingw-w64-x86-64 \
    libasound2-dev libudev-dev libasound2-dev:amd64 libudev-dev:amd64 mesa-vulkan-drivers \
    xvfb xauth openbox xdotool imagemagick libx11-6 libx11-xcb1 libxcursor1 libxi6 libxrandr2 libxkbcommon-x11-0 xkb-data
RUN rustup target add x86_64-unknown-linux-gnu x86_64-pc-windows-gnu && rustup component add clippy
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
    PKG_CONFIG_ALLOW_CROSS=1 \
    PKG_CONFIG_LIBDIR_x86_64_unknown_linux_gnu=/usr/lib/x86_64-linux-gnu/pkgconfig:/usr/share/pkgconfig
WORKDIR /src
COPY . .
# Cargo compares the times of the files with its saved results. New times make sure that it uses the newest code.
RUN find crates -type f -exec touch {} +

FROM base AS build-linux
ARG PROGRAM
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,id=$PROGRAM-linux,target=/src/target,sharing=locked \
    cargo build --locked --release -p $PROGRAM --target x86_64-unknown-linux-gnu && mkdir /out && \
    cp target/x86_64-unknown-linux-gnu/release/$PROGRAM /out/

FROM base AS build-windows
ARG PROGRAM NAME
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,id=$PROGRAM-windows,target=/src/target,sharing=locked \
    cargo build --locked --release -p $PROGRAM --target x86_64-pc-windows-gnu && mkdir /out && \
    cp target/x86_64-pc-windows-gnu/release/$PROGRAM.exe "/out/$NAME.exe" && \
    x86_64-w64-mingw32-objdump -p "/out/$NAME.exe" | grep "DLL Name" | sort > /out/dlls.txt

# Runs the code checks and the tests, and starts the game in a real window. A step that fails stops the next steps.
# The script window-test.sh is different in each game, because it clicks through the game.
FROM base AS run-linux-tests
ARG PROGRAM
SHELL ["/bin/bash", "-o", "pipefail", "-c"]
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,id=$PROGRAM-tests,target=/src/target,sharing=locked \
    mkdir /out && { cargo clippy --locked --workspace --all-targets -- -D warnings && \
    cargo test --locked --workspace 2>&1 | tee /out/tests.txt && \
    cargo build --locked -p $PROGRAM && \
    bash packaging/linux/window-test.sh target/debug/$PROGRAM /out 2>&1 | tee /out/window.txt ; } ; \
    echo $? > /out/exit-code.txt

# Makes the tests as Windows programs. The script test.sh runs them with Wine. The three games share the saved results, because they use almost the same libraries.
FROM base AS build-windows-tests
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,id=family-games-windows-tests,target=/src/target,sharing=locked \
    mkdir /out && cargo test --locked --workspace --no-run --target x86_64-pc-windows-gnu --message-format=json > /tmp/build.json && \
    python3 packaging/windows/collect-tests.py /tmp/build.json /out

FROM scratch AS linux
COPY --from=build-linux /out/ /
FROM scratch AS windows
COPY --from=build-windows /out/ /
FROM scratch AS linux-tests
COPY --from=run-linux-tests /out/ /
FROM scratch AS windows-test-programs
COPY --from=build-windows-tests /out/ /
