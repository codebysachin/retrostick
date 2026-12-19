#!/bin/bash
# Full check, inside the toolbox: first boot, then several VMs side by side, each with its own disk.
# Usage: run.sh [VM...]   a, b: games   safe: safe graphics   mute: PC without a sound card
#   drivers: loads the drivers for real PC graphics and USB sound, which no VM here uses by itself
set -uo pipefail
export MTOOLS_SKIP_CHECK=1; O=/p/out/shots; D=/vm/test; VMS=${*:-a b safe mute drivers}; DRV=; [[ " $VMS " = *" drivers "* ]] && { DRV=1; VMS=${VMS//drivers/}; }
mkdir -p $D $O/{first,a,b,safe,mute,drivers}
for n in first $VMS; do find $O/$n -type f -delete; done
vm() { timeout 900 python3 /p/tests/vm.py "$@" 2>&1 | grep -v '^audio'; }
cp --sparse=always /p/dist/retrostick.img $D/first.img; truncate -s 7800000000 $D/first.img
DRIVERS="i915 radeon nouveau amdgpu snd-usb-audio"; IMAGE=${IMAGE:-/p/dist/retrostick.img}
drivers() { # boots the real system, but loads drivers and powers off where the menu would start
  local w; w=$(mktemp -d); find $O/drivers -type f -delete
  sed "s#exec switch_root /new /sbin/init#exec switch_root /new /bin/sh -c 'export PATH=/usr/sbin:/usr/bin:/sbin:/bin; for m in $DRIVERS; do modprobe \$m \&\& echo LOADED \$m.; done >/dev/ttyS0 2>\&1; poweroff -f'#" /p/initramfs/init > $w/init
  chmod 755 $w/init; (cd $w && echo init | cpio -o -H newc --quiet | gzip) | cat /p/out/boot-files/initrd.gz - > $w.gz
  timeout 240 qemu-system-i386 -M pc -cpu coreduo -m 512 -accel tcg -display none -monitor none -net none -serial file:$O/drivers/serial.log \
    -kernel /p/out/boot-files/vmlinuz -initrd $w.gz -append "loglevel=4 console=ttyS0" \
    -device usb-ehci,id=u -drive if=none,id=d,file=$IMAGE,format=raw,snapshot=on -device usb-storage,bus=u.0,drive=d
}
[ -n "$DRV" ] && drivers &
echo "== first boot"; vm $D/first.img $O/first menu:200 still:15 shot:menu key:up key:ret off:40
OFF=$(sfdisk -d $D/first.img | awk -F'[=,]' '/start=/{o=$2} END{print o*512}')
for n in $VMS; do cp --sparse=always $D/first.img $D/$n.img; done
echo "not a real rom" > /tmp/broken.zip
for n in $(echo $VMS | tr " " "\n" | grep -v safe); do
  for d in /p/out/testroms/*/; do mcopy -o -i $D/$n.img@@$OFF "$d"* "::/$(basename "$d")/"; done
  mcopy -o -i $D/$n.img@@$OFF /tmp/broken.zip ::/arcade/
done
game() { echo "key:ret mark: key:ret change:90 lit:60 still:20 shot:$1 hold:esc menu:40 wait:1"; }
A="menu:200 still:15 shot:0_menu"; for g in 1_nes 2_snes 3_megadrive 4_gbc; do A+=" $(game $g) key:esc key:down"; done
B="menu:200 key:down*4"; for g in 5_gba 6_psx; do B+=" $(game $g) key:esc key:down"; done
B+=" key:ret mark: key:ret change:90 menu:90 still:15 shot:7_arcade_error key:ret key:esc key:down"
B+=" $(game 8_2048) key:down mark: key:ret change:90 lit:60 still:8 shot:9_mrboom hold:esc menu:40 key:esc key:up*2 wait:1 key:down*2 key:down*3 key:ret off:40"
SAFE="bootmenu:40 wait:0.5 key:down shot:s_bootmenu key:ret menu:200 still:15 shot:s_menu $(game s_2048) key:esc key:up key:ret off:40"
MUTE="menu:200 key:down $(game m_snes) key:esc key:down $(game m_megadrive)"
for n in $VMS; do case $n in
  a) vm $D/a.img $O/a $A > $O/a/log & ;;  b) vm $D/b.img $O/b $B > $O/b/log & ;;
  safe) vm $D/safe.img $O/safe $SAFE > $O/safe/log & ;;  mute) NOSOUND=1 vm $D/mute.img $O/mute $MUTE > $O/mute/log & ;;
esac; done
wait
for n in $VMS; do
  echo "== $n"; cat $O/$n/log
  mcopy -n -o -i $D/$n.img@@$OFF ::/logs/game.log ::/logs/boot.log $O/$n/
  dd if=$D/$n.img bs=1M skip=$((OFF / 1048576)) of=$D/p2 conv=sparse status=none; fsck.vfat -n $D/p2 | tail -2; rm $D/p2
done
echo "== checks"; bad=0; has() { [[ " $VMS " = *" $1 "* ]]; }
check() { if [ "$2" = "$3" ]; then echo "PASS $1"; else echo "FAIL $1: expected $3, got $2"; bad=1; fi; }
# Colours may differ by up to 8 of 255 per channel: 16-bit screens and the GPU path round differently.
colour() { local got; got=$(magick "$2" -gravity center -crop 1x1+0+0 -depth 8 rgb:- 2>/dev/null | od -An -tu1)
  if python3 -c 'import sys; g=list(map(int,sys.argv[1].split())); w=bytes.fromhex(sys.argv[2]); sys.exit(len(g)!=3 or any(abs(x-y)>8 for x,y in zip(g,w)))' "$got" $3; then echo "PASS $1"; else echo "FAIL $1: wanted $3, got $got"; bad=1; fi; }
if has a; then colour nes $O/a/1_nes.png 4ADF4A; colour snes $O/a/2_snes.png FF0000; colour megadrive $O/a/3_megadrive.png 0000EF; colour gbc $O/a/4_gbc.png EFA27B; fi
if has b; then colour gba $O/b/5_gba.png FF00FF; colour psx $O/b/6_psx.png 00CBCE; colour arcade-error-box $O/b/7_arcade_error.png 5A2430; colour 2048 $O/b/8_2048.png FAF8EF
  check poweroff "$(grep -c 'powered off cleanly' $O/b/log)" 1; fi
if has safe; then colour safe-game $O/safe/s_2048.png FAF8EF; check safe-mode-used "$(grep -c nomodeset $O/safe/boot.log | sed 's/[1-9].*/yes/')" yes
  check safe-poweroff "$(grep -c 'powered off cleanly' $O/safe/log)" 1; fi
if has mute; then colour no-sound-snes $O/mute/m_snes.png FF0000; colour no-sound-megadrive $O/mute/m_megadrive.png 0000EF; check no-sound-card "$(grep -c "cannot find card '0'" $O/mute/game.log)" 1; fi
if [ -n "$DRV" ]; then for m in $DRIVERS; do check "driver-loads-$m" "$(grep -c "LOADED $m\." $O/drivers/serial.log)" 1; done; fi
for n in $VMS; do check "$n-no-warnings" "$(grep -cE 'NOT SEEN|NO CHANGE|NOTHING DRAWN|DID NOT' $O/$n/log)" 0; done
rm -f $D/*.img
magick montage $(for n in first $VMS; do ls $O/$n/*.png; done) -tile 4x -geometry 420x+4+4 $O/sheet.png
exit $bad
