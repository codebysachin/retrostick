#!/bin/sh
# Runs in a 32-bit Alpine container: makes the bootable disk image.
set -eu
apk add -q --no-progress syslinux dosfstools mtools sfdisk
B=/out/boot-files; IMG=$(mktemp)
# Always the same size, so that a new version can be written over the first partition of any drive that
# already has RetroStick. Drives made with 0.1.4 have exactly 256 MB there, older ones a little more.
mb=256; used=$(($(cat $B/* | wc -c) / 1048576 + 1))
[ $((used + 8)) -le $mb ] || { echo "ERROR: the system needs $used MB and no longer fits its $mb MB partition"; exit 1; }
echo "system: $used of $mb MB"
truncate -s $((mb + 1))M $IMG
printf 'label: dos\nlabel-id: 0x52535449\nstart=2048, size=%s, type=c, bootable\n' $((mb * 2048)) | sfdisk -q $IMG
dd if=/usr/share/syslinux/mbr.bin of=$IMG bs=440 count=1 conv=notrunc 2>/dev/null
mkfs.vfat -F 32 -n RETROSTICK -h 2048 --offset 2048 $IMG $((mb * 1024)) >/dev/null
export MTOOLS_SKIP_CHECK=1; I="-i $IMG@@1M"
mmd $I ::/retrostick ::/syslinux
mcopy $I $B/vmlinuz $B/initrd.gz $B/system.sqfs ::/retrostick/
mcopy $I /boot-cfg/syslinux.cfg /boot-cfg/splash.png /usr/share/syslinux/vesamenu.c32 /usr/share/syslinux/libcom32.c32 /usr/share/syslinux/libutil.c32 ::/syslinux/
syslinux --install --directory syslinux --offset 1048576 $IMG
cp $IMG /dist/retrostick.img; ls -la /dist; sfdisk -l $IMG
