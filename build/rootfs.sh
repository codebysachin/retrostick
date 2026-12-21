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
  libretro-beetle-ngp libretro-beetle-wswan libretro-2048 libretro-mrboom \
  wpa_supplicant wireless-regdb curl ca-certificates-bundle
chroot "$R" /bin/busybox --install -s
chroot "$R" /bin/udevadm hwdb --update || echo "note: hwdb not built"

cp /out/cores/*_libretro.so "$R/usr/lib/libretro/"
cp -r /overlay/etc /overlay/usr "$R/"
install -Dm755 /out/launcher "$R/usr/bin/launcher"
install -Dm644 /overlay/README.txt "$R/usr/share/retrostick/README.txt"
chmod 755 "$R"/etc/rcS "$R"/usr/bin/{rs-roms,rs-sound,rs-halt,rs-splash,rs-net,session,run-game}
date +%s > "$R/usr/share/retrostick/built"
mkdir -p "$R"/{roms,boot,proc,sys,dev,run,tmp,root}

K=$(ls "$R/lib/modules")
cp "$R/boot/vmlinuz-lts" /out/boot-files/vmlinuz
# Network drivers for PCs of the 32-bit era and for common USB adapters. mac80211_hwsim is simulated Wi-Fi, for the tests.
NET="af_packet iwl3945 iwl4965 iwldvm ath5k ath9k ath9k_htc carl9170 ar5523 brcmsmac rt2400pci rt2500pci \
  rt61pci rt2800pci rt2500usb rt73usb rt2800usb rtl818x_pci rtl8187 rtl8192ce rtl8192se rtl8192de rtl8188ee rtl8723ae \
  rtl8192cu rtl8xxxu mt7601u mt76x0u mac80211_hwsim \
  tg3 b44 bnx2 e100 e1000 e1000e igb r8169 8139too 8139cp sky2 skge forcedeth via-rhine via-velocity sis900 sis190 pcnet32 \
  natsemi 3c59x tulip dmfe uli526x atl1 atl1c atl1e atl2 jme ne2k-pci asix ax88179_178a r8152 cdc_ether smsc95xx"
for m in $NET; do modprobe -d "$R" -S "$K" --show-depends $m | awk '/^insmod/{print $2}' || { echo "ERROR: no driver $m"; exit 1; }; done \
  | sed "s|.*/kernel/|./|" | sort -u > /tmp/netkeep
# Their firmware. The Intel and Broadcom packages are far too big to install whole, so only these files are taken.
F=$(mktemp -d); apk --root "$R" --arch x86 -X $A/main fetch -q -o "$F" $(printf 'linux-firmware-%s ' intel brcm realtek rtlwifi mediatek ath9k_htc other e100 bnx2 tigon rtl_nic)
for a in "$F"/*.apk; do tar -xzf "$a" -C "$F" 2>/dev/null; done
( cd "$F/lib/firmware"; { for m in $NET; do modinfo -b "$R" -k "$K" -F firmware $m; done; printf 'iwlwifi-%s.ucode\n' 1000-5 100-5 105-6 135-6 2000-6 2030-6 5000-5 5150-2 6000-4 6000g2a-6 6000g2b-6 6050-5; } \
  | sort -u | while read -r f; do
    if [ -e "$f.zst" ]; then install -Dm644 "$f.zst" "$R/lib/firmware/$f.zst"; elif [ -e "$f" ]; then install -Dm644 "$f" "$R/lib/firmware/$f"; else echo "$f"; fi; done > /out/no-firmware.txt )
rm -rf "${F:?}"
for f in iwlwifi-3945-2.ucode iwlwifi-4965-2.ucode iwlwifi-5000-5.ucode regulatory.db; do ls "$R/lib/firmware/$f"* >/dev/null; done
# Leave out what a games machine never needs, except the network drivers above and small modules that
# graphics (cec), USB sound (mc), HID (rc-core) and laptop (rfkill) drivers cannot load without.
( cd "${R:?}/lib/modules/${K:?}/kernel"
  for d in net drivers/{net,media,infiniband,staging,iio,isdn,atm} fs/{ocfs2,ceph,nfs,nfsd,smb,xfs,btrfs,gfs2,jfs,f2fs,afs,coda}; do
    [ -d "./$d" ] && find "./$d" -type f ! -name 'cec.ko*' ! -name 'mc.ko*' ! -name 'rc-core.ko*' ! -name 'rfkill.ko*' | grep -vxFf /tmp/netkeep | xargs -r rm; done
  # Watchdog timers, the memory modules' information bus and security chips. The first two work on the Intel chip that also
  # turns the PC on and off. Ubuntu does not load them either, and a ThinkPad R60 did not start again after a shutdown.
  find drivers/watchdog drivers/char/tpm drivers/i2c/busses/i2c-i801.ko* -name '*.ko*' -delete; true )
find "${R:?}/boot" "${R:?}/lib/modules" \( -path '*/boot/*' -o -name vmlinuz \) ! -type d -delete
for d in man doc locale icons applications qt6 mkinitfs; do
  [ -d "${R:?}/usr/share/$d" ] && find "${R:?}/usr/share/$d" -type f -delete; done
depmod -b "$R" "$K"

# A driver whose helper module was removed fails only on real hardware, so stop the build here instead.
( cd "$R/lib/modules/$K"
  { find . -name '*.ko*'; cat modules.builtin; } | sed 's|.*/||; s/\.ko.*//; s/-/_/g' | sort -u > /tmp/have
  find kernel/sound kernel/net kernel/drivers/{net,gpu,hid,ata,platform,acpi,usb/host,usb/storage} -name '*.ko*' | while read -r f; do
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
