# Toolbox that cross-builds everything for 32-bit x86 (works on Apple Silicon and x86 hosts).
FROM rust:1-alpine3.23
RUN apk add --no-cache bash build-base clang21 lld21 llvm21 git make perl python3 \
      squashfs-tools kmod cpio gzip xz qemu-system-i386 qemu-img socat imagemagick \
      font-dejavu file
RUN rustup target add i586-unknown-linux-musl
# 32-bit headers and libraries used to cross-compile the emulator cores.
RUN mkdir -p /sysroot/etc/apk/keys && cp /usr/share/apk/keys/x86/* /sysroot/etc/apk/keys/ \
 && apk add --no-cache --root /sysroot --arch x86 --initdb --no-scripts \
      -X https://dl-cdn.alpinelinux.org/alpine/v3.23/main \
      musl-dev gcc g++ linux-headers zlib-dev
