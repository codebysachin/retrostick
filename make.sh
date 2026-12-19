#!/bin/bash
# Builds dist/retrostick.img. Needs only Docker. ./make.sh [cores|launcher|rootfs|image|all]
# ./make.sh test [a b safe mute keys pad ds4 net wired drivers] boots the image in virtual PCs and checks it; pictures land in out/shots.
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p out/cores dist
# Up to 7 processor cores, or as many as Docker has.
CPUS=${CPUS:-$(docker info --format '{{.NCPU}}' | awk '{print ($1 < 7) ? $1 : 7}')}
tool() { docker run --rm --cpus "$CPUS" "$@"; }
toolbox() { docker build -q -t retrostick-build build >/dev/null; }
cores() { tool -v retrostick-src:/src -v "$PWD/out/cores:/out" -v "$PWD/build:/build:ro" retrostick-build /build/cores.sh; }
launcher() { tool -v "$PWD/launcher:/src-ro:ro" -v "$PWD/out:/out" -v retrostick-cargo:/work -v "$PWD/build:/build:ro" retrostick-build /build/launcher.sh; }
rootfs() { tool -v "$PWD/out:/out" -v "$PWD/overlay:/overlay:ro" -v "$PWD/initramfs:/initramfs:ro" -v "$PWD/build:/build:ro" -v retrostick-apk:/apkcache retrostick-build /build/rootfs.sh; }
image() { tool --platform linux/386 -v "$PWD/out:/out:ro" -v "$PWD/dist:/dist" -v "$PWD/boot:/boot-cfg:ro" -v "$PWD/build:/build:ro" alpine:3.23 sh /build/image.sh; }
test_() { python3 tests/make_roms.py out/testroms
  tool --memory 5g -v "$PWD:/p" -v retrostick-src:/vm retrostick-build sh -c 'apk add -q coreutils mtools dosfstools sfdisk && exec bash /p/tests/run.sh "$@"' sh "$@"; }
toolbox
case ${1:-all} in all) cores; launcher; rootfs; image ;; cores|launcher|rootfs|image) $1 ;; test) shift
  if [ $# -gt 0 ]; then test_ "$@"; else # two rounds, to fit in memory
    rc=0; test_ a b safe mute drivers || rc=1; test_ keys pad ds4 net wired || rc=1; exit $rc; fi ;; *) echo "unknown step $1"; exit 2 ;; esac
