#!/bin/bash
# Assembles the 32-bit system, kernel and initramfs into /out/boot-files.
# Runs in a throwaway container, so the work folders always start empty.
set -euo pipefail
R=$(mktemp -d); I=$(mktemp -d); chmod 755 "$R" "$I"
A=https://dl-cdn.alpinelinux.org/alpine/v3.23
mkdir -p "$R/etc/apk/keys" /out/boot-files /apkcache
cp /usr/share/apk/keys/x86/* "$R/etc/apk/keys/"
apk_() { apk --root "$R" --arch x86 --no-scripts --cache-dir /apkcache -X $A/main -X $A/community "$@"; }
# Empty stand-ins for ~800 MB of menu artwork and databases the simple menu does not use.
apk_ add --initdb -q -t retroarch-assets
apk_ add -q -t libretro-database
apk_ add -q alpine-baselayout busybox busybox-binsh busybox-static musl eudev kmod sfdisk partx blkid dosfstools \
  alsa-utils alsa-ucm-conf linux-lts linux-firmware-none linux-firmware-i915 linux-firmware-radeon linux-firmware-amdgpu \
  retroarch retroarch-joypad-autoconfig libretro-core-info mesa-dri-gallium mesa-egl mesa-gl mesa-gbm \
  libretro-fceumm libretro-gambatte libretro-mgba libretro-stella2014 libretro-prosystem libretro-handy \
  libretro-beetle-ngp libretro-beetle-wswan libretro-2048 libretro-mrboom
chroot "$R" /bin/busybox --install -s
chroot "$R" /bin/udevadm hwdb --update || echo "note: hwdb not built"

cp /out/cores/*_libretro.so "$R/usr/lib/libretro/"
cp -r /overlay/etc /overlay/usr "$R/"
install -Dm755 /out/launcher "$R/usr/bin/launcher"
install -Dm644 /overlay/README.txt "$R/usr/share/retrostick/README.txt"
chmod 755 "$R"/etc/rcS "$R"/usr/bin/{rs-roms,rs-sound,rs-halt,rs-splash,session,run-game}
mkdir -p "$R"/{roms,boot,proc,sys,dev,run,tmp,root}

K=$(ls "$R/lib/modules")
cp "$R/boot/vmlinuz-lts" /out/boot-files/vmlinuz
# Leave out what an offline games machine never needs, except small modules that graphics (cec),
# USB sound (mc), HID (rc-core) and laptop (rfkill) drivers cannot load without.
( cd "${R:?}/lib/modules/${K:?}/kernel"
  for d in net drivers/{net,media,infiniband,staging,iio,isdn,atm} fs/{ocfs2,ceph,nfs,nfsd,smb,xfs,btrfs,gfs2,jfs,f2fs,afs,coda}; do
    [ -d "./$d" ] && find "./$d" -type f ! -name 'cec.ko*' ! -name 'mc.ko*' ! -name 'rc-core.ko*' ! -name 'rfkill.ko*' -delete; done; true )
find "${R:?}/boot" "${R:?}/lib/modules" \( -path '*/boot/*' -o -name vmlinuz \) ! -type d -delete
for d in man doc locale icons applications qt6 mkinitfs; do
  [ -d "${R:?}/usr/share/$d" ] && find "${R:?}/usr/share/$d" -type f -delete; done
depmod -b "$R" "$K"

# A driver whose helper module was removed fails only on real hardware, so stop the build here instead.
( cd "$R/lib/modules/$K"
  { find . -name '*.ko*'; cat modules.builtin; } | sed 's|.*/||; s/\.ko.*//; s/-/_/g' | sort -u > /tmp/have
  find kernel/sound kernel/drivers/{gpu,hid,ata,platform,acpi,usb/host,usb/storage} -name '*.ko*' | while read -r f; do
    for d in $(modinfo -F depends "$f" | tr , ' '); do
      grep -qx "${d//-/_}" /tmp/have || echo "${f##*/} needs $d"; done; done > /tmp/missing
  if [ -s /tmp/missing ]; then echo "ERROR: drivers with missing modules:"; cat /tmp/missing; exit 1; fi )

# Initramfs: static busybox plus the modules needed to reach the pen drive.
mkdir -p "$I"/{bin,proc,sys,dev,lib/modules/$K}
cp "$R/bin/busybox.static" "$I/bin/busybox"
for a in sh mount umount modprobe mkdir sleep cat switch_root echo; do ln -s busybox "$I/bin/$a"; done
install -m755 /initramfs/init "$I/init"
for m in ehci-pci uhci-hcd ohci-pci xhci-pci usb-storage uas sd_mod sr_mod ata_piix ahci ata_generic pata_acpi \
  pata_via pata_amd pata_atiixp pata_sis pata_jmicron sata_via sata_sil sata_nv sata_sis sdhci-pci mmc_block \
  usbhid hid-generic atkbd i8042 loop vfat nls_cp437 nls_iso8859-1 nls_utf8 nls_ascii squashfs overlay; do
  deps=$(modprobe -d "$R" -S "$K" --show-depends $m 2>/dev/null) || { echo "note: no module $m"; continue; }
  grep -q '^insmod' <<<"$deps" || continue # built into the kernel
  echo $m >> "$I/modules.list"
  awk '/^insmod/{print $2}' <<<"$deps" | while read -r f; do
    rel=${f#"$R"/}; mkdir -p "$I/$(dirname "$rel")"; cp "$R/$rel" "$I/$rel"
  done
done
cp "$R/lib/modules/$K"/modules.{order,builtin,builtin.modinfo} "$I/lib/modules/$K/" && depmod -b "$I" "$K"
(cd "$I" && find . | cpio -o -H newc --quiet | gzip -9) > /out/boot-files/initrd.gz
mksquashfs "$R" /out/boot-files/system.sqfs -comp zstd -Xcompression-level 19 -b 256K -noappend -quiet -no-progress
find "$R" -path '*apk/db/installed' -exec cat {} + | awk -F: '/^P:/{p=$2}/^V:/{print p, $2}' > /out/packages.txt
du -sh "$R" "$R/usr/lib" "$R/lib/modules" "$R/lib/firmware"; ls -la /out/boot-files
