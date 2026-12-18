#!/bin/bash
# Cross-compiles the emulator cores Alpine does not package. Output: /out/*.so
set -euo pipefail
J=${JOBS:-6}
T="--target=i586-alpine-linux-musl --sysroot=/sysroot --gcc-toolchain=/sysroot/usr"
BIN=$(ls -d /usr/lib/llvm21/bin)
# Pentium 4 / Pentium M / Atom and newer; SSE2 is also what Mesa's software renderer needs.
TUNE="-march=pentium4 -mtune=generic -mfpmath=sse"
mkdir -p /tmp/tc /out
for c in clang clang++; do
  printf '#!/bin/sh\nexec %s/%s %s %s -fuse-ld=lld -Wl,-z,defs -Wno-unused-command-line-argument -Wno-error -Wno-implicit-function-declaration -Wno-incompatible-function-pointer-types -Wno-int-conversion "$@"\n' "$BIN" $c "$T" "$TUNE" > /tmp/tc/$c
  chmod +x /tmp/tc/$c
done
build() { # name repo commit makefile extra-args...
  local name=$1 repo=$2 commit=$3 mk=$4; shift 4
  [ -s /out/${name}_libretro.so ] && [ "$(cat /out/$name.commit 2>/dev/null)" = "$commit" ] && { echo "have $name"; return; }
  mkdir -p /src/$name; cd /src/$name; [ -d .git ] || { git init -q; git remote add origin https://github.com/libretro/$repo; }
  git cat-file -e "$commit^{commit}" 2>/dev/null || git fetch -q --depth 1 origin "$commit"
  git checkout -q -f "$commit"; git submodule -q update --init --recursive --depth 1
  # Upstream leaves out two files its CD-ROM code needs in this configuration.
  if [ $name = pcsx_rearmed ] && ! grep -q lists/dir_list.o Makefile; then
    sed -i 's|^OBJS += deps/libretro-common/compat/compat_posix_string.o|&\nOBJS += deps/libretro-common/lists/dir_list.o deps/libretro-common/compat/compat_strcasestr.o|' Makefile
  fi
  make -f $mk -j$J platform=unix CC=/tmp/tc/clang CXX=/tmp/tc/clang++ LD=/tmp/tc/clang++ AR=$BIN/llvm-ar "$@" > /out/$name.log 2>&1 \
    || { echo "FAILED $name"; grep -iE 'error|undefined' /out/$name.log | head -15; tail -5 /out/$name.log; return 1; }
  local so; so=$(find . -name "*_libretro.so" | head -1)
  $BIN/llvm-strip -o /out/${name}_libretro.so "$so"
  echo "$commit" > /out/$name.commit
  echo "built $name $(stat -c %s /out/${name}_libretro.so)"
}
rc=0
# Exact versions, so a rebuild gives the same cores. pcsx_rearmed is deliberately older: its
# late-2026 versions crash on 32-bit PCs as soon as a game talks to the graphics chip.
build genesis_plus_gx Genesis-Plus-GX 51348f65738b0c75f4b8b4488fbc67645e3769af Makefile.libretro || rc=1
build snes9x2010 snes9x2010 7ed573616f6d2048634d9408d73b201fe51c0cb7 Makefile.libretro || rc=1
build pcsx_rearmed pcsx_rearmed 05c4dbfa8e4d994820b278345316ce8cbed4209f Makefile.libretro ARCH=x86 || rc=1
build mame2003_plus mame2003-plus-libretro d2231edba07c03c502f131241aa6a7d5138767b2 Makefile ARCH=x86 || rc=1
exit $rc
