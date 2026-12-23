#!/bin/bash
# Full check, inside the toolbox: first boot, then several VMs side by side, each with its own disk.
# Usage: run.sh [VM...]   a, b: games   safe: safe graphics   mute: PC without a sound card
#   keys: every button, and changing keys on the Controls screen
#   pad: a simulated 8BitDo SN30 Pro, in the menu and in a game
#   ds4: the same with a simulated PS4 controller
#   net: simulated Wi-Fi: a wrong and the right password, downloads, and connecting again after a restart
#   wired: a download over a network cable, on a PC whose clock says 2005
#   drivers: loads the drivers for real PC graphics and USB sound, which no VM here uses by itself
set -uo pipefail
export MTOOLS_SKIP_CHECK=1; O=/p/out/shots; D=/vm/test; VMS=${*:-a b safe mute keys pad ds4 net wired drivers}; DRV=; [[ " $VMS " = *" drivers "* ]] && { DRV=1; VMS=${VMS//drivers/}; }
mkdir -p $D $O/{first,a,b,safe,mute,keys,pad,ds4,net,wired,drivers}
for n in first $VMS; do find $O/$n -type f -delete; done
vm() { timeout 900 python3 /p/tests/vm.py "$@" 2>&1 | grep -v '^audio'; }
cp --sparse=always /p/dist/retrostick.img $D/first.img; truncate -s 7800000000 $D/first.img
DRIVERS="i915 radeon nouveau amdgpu snd-usb-audio iwl3945 iwl4965 iwldvm ath5k ath9k brcmsmac rtl8192cu tg3 e1000e r8169"; IMAGE=${IMAGE:-/p/dist/retrostick.img}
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
for n in $(echo $VMS | tr " " "\n" | grep -vE 'safe|keys|pad|ds4|net|wired'); do
  for d in /p/out/testroms/*/; do mcopy -o -i $D/$n.img@@$OFF "$d"* "::/$(basename "$d")/"; done
  mcopy -o -i $D/$n.img@@$OFF /tmp/broken.zip ::/arcade/
done
# Slow emulation needs long key presses, so holding Start must not open the emulator's settings on these test drives.
for n in $VMS; do case $n in keys|pad|ds4)
  mcopy -o -i $D/$n.img@@$OFF "/p/out/testroms-keys/Pad Test.sfc" ::/snes/
  mtype -i $D/$n.img@@$OFF ::/config/retroarch.cfg | sed 's/^\(input_menu_toggle_gamepad_combo\) = .*/\1 = "0"/' > /tmp/ra.cfg
  grep -q 'menu_toggle_gamepad_combo = "0"' /tmp/ra.cfg || exit 1; mcopy -o -i $D/$n.img@@$OFF /tmp/ra.cfg ::/config/retroarch.cfg ;; esac; done
game() { echo "key:ret mark: key:ret change:90 lit:60 still:20 shot:$1 hold:esc menu:40 wait:1"; }
A="menu:200 still:15 shot:0_menu"; for g in 1_nes 2_snes 3_megadrive 4_gbc; do A+=" $(game $g) key:esc key:down"; done; A+=" key:up*6 wait:1 shot:restart_chosen key:ret restart:60"
B="bootmenu:40 shot:bootmenu splash:200 menu:200 key:down*4"; for g in 5_gba 6_psx; do B+=" $(game $g) key:esc key:down"; done
B+=" key:ret mark: key:ret change:90 menu:90 still:15 shot:7_arcade_error key:ret key:esc key:down"
B+=" $(game 8_2048) key:down mark: key:ret change:90 lit:60 still:8 shot:9_mrboom hold:esc menu:40 key:esc key:up*2 wait:1 key:down*2 key:down*7 key:ret off:40"
SAFE="bootmenu:40 wait:0.5 key:down shot:s_bootmenu key:ret splash:200 menu:200 still:15 shot:s_menu $(game s_2048) key:esc key:up key:ret off:40"
# Low lag is switched off between the two games, so the second one must use the normal settings.
MUTE="menu:200 key:down $(game m_snes) key:esc key:up*5 still:5 shot:lag_on key:ret still:5 shot:lag_off key:up*9 $(game m_megadrive)"
PAD="b:z y:a select:shift_r start:ret up:up down:down left:left right:right a:x x:s l:q r:w"
KEYS="menu:200 key:ret mark: key:ret change:90 lit:60 still:20 shot:idle"; for p in $PAD; do KEYS+=" press:${p#*:}"; done
# Controls screen: A to the 1 key (L2 had it), B to K, X to H. K and H were emulator shortcuts for pause and reset.
KEYS+=" hold:esc menu:60 key:esc key:down*4 key:ret still:5 shot:controls key:down*4 key:ret still:5 shot:waiting key:1 still:5"
KEYS+=" key:down key:ret wait:1 key:k still:5 key:down key:ret wait:1 key:h still:5 shot:changed key:esc key:up*4 key:ret mark: key:ret change:90 lit:60 still:20"
KEYS+=" press:1 press:k press:h dead:z dead:s hold:esc menu:60 key:esc key:up key:ret off:60"
# Get games sends the user to Wi-Fi first. Answers come at their own speed, so each step waits for the picture to change.
answer() { echo "key:ret wait:1 mark: change:60 still:10 shot:$1"; }
fetch() { echo "key:ret still:5 key:backspace*$1 type:$2 key:ret wait:9 still:30 shot:$3 key:ret still:5"; }
NET="menu:200 still:15 key:down key:ret still:20 shot:offline key:ret wait:1 mark: change:60 still:10 shot:networks"
NET+=" key:ret still:5 type:wrong-password shot:password $(answer wrong) key:ret still:5 key:ret still:5 type:Right-Pass.1 $(answer connected) key:ret still:10 shot:games"
NET+=" key:right*2 still:5 shot:games2 key:right*3 still:5 shot:games3 key:left*5 still:5"
NET+=" $(fetch 8 http://10.9.9.1/red.sfc downloaded) $(fetch 8 http://10.9.9.1/old.nes webpage) $(fetch 23 http://10.9.9.1/none.nes missing)"
NET+=" key:ret still:5 key:backspace*24 type:http://10.9.9.1/slow.nes key:ret wait:8 shot:slow key:esc still:10 shot:cancelled key:esc still:5"
NET+=" key:ret still:5 key:ret mark: key:ret change:90 lit:60 still:20 shot:game hold:esc menu:60 key:esc still:5 key:up*2 key:ret splash:60 wait:5"
NET+=" menu:200 wait:20 key:down*2 key:ret still:20 shot:reconnected $(fetch 8 http://10.9.9.1/second.sfc second) key:esc still:5 key:up key:ret off:60"
WIRED="menu:200 wait:15 key:down key:ret still:20 shot:list $(fetch 8 http://10.0.2.2:8000/wired.sfc downloaded) key:esc still:5 key:up key:ret off:60"
# The pad program turns keypad keys into controller buttons. It is added to the boot files, not to the image.
GAMEPAD="b:kp_1 y:kp_3 select:kp_7 start:kp_8 up:kp_9 down:kp_0 left:kp_add right:kp_subtract a:kp_2 x:kp_4 l:kp_5 r:kp_6"
PADSTEPS="menu:200 still:15 key:kp_1 mark: key:kp_1 change:90 lit:60 still:30"; for p in $GAMEPAD; do PADSTEPS+=" press:${p#*:}"; done
PADSTEPS+=" hold:kp_7-kp_8 menu:60 key:kp_2 key:up key:ret off:60"
for n in $VMS; do [ $n = pad ] || [ $n = ds4 ] || continue
  w=$(mktemp -d); rustc --edition 2021 -O --target i586-unknown-linux-musl -C linker=rust-lld -C link-self-contained=yes -o $w/fakepad /p/tests/fakepad.rs || exit 1
  sed 's#exec switch_root#cp /fakepad /new/usr/bin/; echo "::once:/bin/sh -c '"'modprobe uinput; exec /usr/bin/fakepad @MODEL@'"'" >> /new/etc/inittab; exec switch_root#' /p/initramfs/init > $w/init
  sed -i "s#@MODEL@#$n#" $w/init; sed -i 's#cp /fakepad /new/usr/bin/;#/bin/busybox cp /fakepad /new/usr/bin/;#' $w/init; chmod 755 $w/init
  (cd $w && printf 'init\nfakepad\n' | cpio -o -H newc --quiet | gzip) | cat /p/out/boot-files/initrd.gz - > /tmp/$n-initrd.gz
done
[[ " $VMS " = *" net "* ]] && { # adds two simulated Wi-Fi cards to the boot files: wlan0 for RetroStick, wlan1 for the router
  w=$(mktemp -d); rustc --edition 2021 -O --target i586-unknown-linux-musl -C linker=rust-lld -C link-self-contained=yes -o $w/fakenet /p/tests/fakenet.rs || exit 1
  cp "/p/out/testroms/snes/Red Test.sfc" $w/net.sfc; psk=$(printf 'Right-Pass.1' | python3 -c 'import hashlib,sys; print(hashlib.pbkdf2_hmac("sha1", sys.stdin.buffer.read(), b"Test Net", 4096, 32).hex())')
  printf 'ctrl_interface=/run/router\nap_scan=2\nnetwork={\n ssid="Test Net"\n mode=2\n frequency=2437\n key_mgmt=WPA-PSK\n proto=RSN\n pairwise=CCMP\n psk=%s\n}\n' $psk > $w/router.conf
  cat > $w/router <<'X'
modprobe af_packet; modprobe mac80211_hwsim radios=2; i=0; while [ ! -e /sys/class/net/wlan1 ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i+1)); done
ip link set wlan1 up; wpa_supplicant -B -i wlan1 -c /usr/share/router.conf; ip addr add 10.9.9.1/24 dev wlan1
/usr/bin/fakenet wlan1 /usr/share/net.sfc &
X
  sed 's#exec switch_root#/bin/busybox cp /fakenet /new/usr/bin/; /bin/busybox cp /net.sfc /router.conf /router /new/usr/share/; /bin/busybox sed -i "s|^rs-net start|sh /usr/share/router >/dev/ttyS0 2>\&1; rs-net start|" /new/etc/rcS; exec switch_root#' /p/initramfs/init > $w/init; chmod 755 $w/init
  (cd $w && printf 'init\nfakenet\nnet.sfc\nrouter.conf\nrouter\n' | cpio -o -H newc --quiet | gzip) | cat /p/out/boot-files/initrd.gz - > /tmp/net-initrd.gz; }
[[ " $VMS " = *" wired "* ]] && { mkdir -p /tmp/www; cp "/p/out/testroms/snes/Red Test.sfc" /tmp/www/wired.sfc; python3 -m http.server 8000 --bind 127.0.0.1 -d /tmp/www >/dev/null 2>&1 & www=$!; }
for n in $VMS; do case $n in
  net) INITRD=/tmp/net-initrd.gz vm $D/net.img $O/net $NET > $O/net/log & ;;
  wired) WIRED=1 RTC=base=2005-01-01 vm $D/wired.img $O/wired $WIRED > $O/wired/log & ;;
  pad|ds4) INITRD=/tmp/$n-initrd.gz vm $D/$n.img $O/$n $PADSTEPS > $O/$n/log & ;;
  keys) vm $D/keys.img $O/keys $KEYS > $O/keys/log & ;;
  a) vm $D/a.img $O/a $A > $O/a/log & ;;  b) vm $D/b.img $O/b $B > $O/b/log & ;;
  safe) vm $D/safe.img $O/safe $SAFE > $O/safe/log & ;;  mute) NOSOUND=1 vm $D/mute.img $O/mute $MUTE > $O/mute/log & ;;
esac; done
for j in $(jobs -p); do [ "$j" = "${www:-}" ] || wait "$j"; done; [ -n "${www:-}" ] && kill $www
for n in $VMS; do
  echo "== $n"; cat $O/$n/log
  case $n in net|wired) mdir -/ -b -i $D/$n.img@@$OFF ::/snes ::/nes > $O/$n/files 2>/dev/null; mdir -i $D/$n.img@@$OFF ::/snes > $O/$n/dates
    for f in red second wired; do mcopy -n -o -i $D/$n.img@@$OFF ::/snes/$f.sfc ::/config/wifi.conf $O/$n/ 2>/dev/null; done ;; esac
  mcopy -n -o -i $D/$n.img@@$OFF ::/logs/game.log ::/logs/boot.log ::/logs/shutdown.log $O/$n/
  [ $n = keys ] && mcopy -n -o -i $D/$n.img@@$OFF ::/config/keys.cfg $O/$n/
  dd if=$D/$n.img bs=1M skip=$((OFF / 1048576)) of=$D/p2 conv=sparse status=none; fsck.vfat -n $D/p2 | tail -2; rm $D/p2
done
lag() { sed -n '/^lag settings:/,$s/.*"\(.*\)"/\1/p' $O/$1/game.log | xargs; }
echo "== checks"; bad=0; has() { [[ " $VMS " = *" $1 "* ]]; }
check() { if [ "$2" = "$3" ]; then echo "PASS $1"; else echo "FAIL $1: expected $3, got $2"; bad=1; fi; }
# Colours may differ by up to 8 of 255 per channel: 16-bit screens and the GPU path round differently.
colour() { local got; got=$(magick "$2" -gravity center -crop 1x1+0+0 -depth 8 rgb:- 2>/dev/null | od -An -tu1)
  if python3 -c 'import sys; g=list(map(int,sys.argv[1].split())); w=bytes.fromhex(sys.argv[2]); sys.exit(len(g)!=3 or any(abs(x-y)>8 for x,y in zip(g,w)))' "$got" $3; then echo "PASS $1"; else echo "FAIL $1: wanted $3, got $got"; bad=1; fi; }
if has a; then colour nes $O/a/1_nes.png 4ADF4A; colour snes $O/a/2_snes.png FF0000; colour megadrive $O/a/3_megadrive.png 0000EF; colour gbc $O/a/4_gbc.png EFA27B
  check logo-restarting "$(grep -c '^logo while restarting' $O/a/log)" 1; check restarts "$(grep -c '^boot menu after restarting' $O/a/log)" 1; fi
if has b; then colour gba $O/b/5_gba.png FF00FF; colour psx $O/b/6_psx.png 00CBCE; colour arcade-error-box $O/b/7_arcade_error.png 5A2430; colour 2048 $O/b/8_2048.png FAF8EF
  for l in bootmenu "while starting" "while shutting down"; do check "logo-${l##* }" "$(grep -c "\(logo $l\|\] $l\)\$" $O/b/log)" 1; done
  check low-lag-on "$(lag b)" "2 8 true 64"; check low-lag-sound "$(grep -cE "Buffer size: (28|30|32)[0-9]{2} frames" $O/b/game.log)" 1
  check poweroff "$(grep -c 'powered off cleanly' $O/b/log)" 1; fi
if has safe; then check logo-safe-graphics "$(grep -c '^logo while' $O/safe/log)" 2; colour safe-game $O/safe/s_2048.png FAF8EF; check safe-mode-used "$(grep -c nomodeset $O/safe/boot.log | sed 's/[1-9].*/yes/')" yes
  check safe-poweroff "$(grep -c 'powered off cleanly' $O/safe/log)" 1; fi
if has mute; then check low-lag-off "$(lag mute)" "3 0 false 96"; colour no-sound-snes $O/mute/m_snes.png FF0000; colour no-sound-megadrive $O/mute/m_megadrive.png 0000EF; check no-sound-card "$(grep -c "cannot find card '0'" $O/mute/game.log)" 1; fi
c=(FF0000 00FF00 0000FF FFFF00 FF00FF 00FFFF FF7B00 7B00FF 007B00 7B0000 00007B FF7BFF); i=0
if has keys; then
  for p in $PAD; do colour "button-${p%:*}" $O/keys/press_${p#*:}.png ${c[i]}; i=$((i + 1)); done
  colour changed-a $O/keys/press_1.png 007B00; colour changed-b $O/keys/press_k.png FF0000; colour changed-x $O/keys/press_h.png 7B0000
  check keys-saved "$(grep -cE '^input_player1_(a = "num1"|b = "k"|x = "h"|l2 = "x")' $O/keys/keys.cfg)" 4
  check keys-poweroff "$(grep -c 'powered off cleanly' $O/keys/log)" 1; fi
if has pad; then i=0
  for p in $GAMEPAD; do colour "sn30-${p%:*}" $O/pad/press_${p#*:}.png ${c[i]}; i=$((i + 1)); done
  check sn30-profile "$(grep -c '8BitDo SN30 Pro.* configured' $O/pad/game.log | sed 's/[1-9].*/yes/')" yes
  check sn30-quit "$(grep -c 'powered off cleanly' $O/pad/log)" 1; fi
if has ds4; then i=0
  for p in $GAMEPAD; do colour "ps4-${p%:*}" $O/ds4/press_${p#*:}.png ${c[i]}; i=$((i + 1)); done
  check ps4-profile "$(grep -c 'PlayStation 4 Controller.* configured' $O/ds4/game.log | sed 's/[1-9].*/yes/')" yes
  check ps4-quit "$(grep -c 'powered off cleanly' $O/ds4/log)" 1; fi
if has net; then colour wifi-game $O/net/game.png FF0000; for f in red second; do check wifi-$f "$(cmp "/p/out/testroms/snes/Red Test.sfc" $O/net/$f.sfc && echo same)" same; done
  check wifi-no-junk "$(grep -cE 'old|none|slow|part' $O/net/files)" 0; check wifi-saved "$(grep -cE 'ssid=54657374204e6574|psk=[0-9a-f]{64}$' $O/net/wifi.conf)" 2
  check wifi-password-not-stored "$(grep -ci 'right-pass' $O/net/wifi.conf)" 0
  # Nothing but lo may be up when the PC turns off, and the Wi-Fi driver must be gone.
  check wifi-off-first "$(grep -E '^[0-9]+: ' $O/net/shutdown.log | grep -v ' lo: ' | grep -cE 'wlan|[<,]UP[,>]') $(grep -c ' lo: ' $O/net/shutdown.log)" "0 1"; check wifi-no-chip-drivers "$(grep -c '^drivers: .*usb' $O/net/shutdown.log) $(grep '^drivers:' $O/net/shutdown.log | grep -cE 'iTCO|i2c_i801|tpm|wdt')" "1 0"; check wifi-wake-off "$(grep -c '^may still wake the PC: *$' $O/net/shutdown.log)" 1; check wifi-poweroff "$(grep -c 'powered off cleanly' $O/net/log)" 1; fi
if has wired; then check wired-game "$(cmp "/p/out/testroms/snes/Red Test.sfc" $O/wired/wired.sfc && echo same)" same
  check wired-clock-repaired "$(grep -ci 'wired.*2005' $O/wired/dates)" 0; check wired-off-first "$(grep -E '^[0-9]+: e' $O/wired/shutdown.log | grep -cE '[<,]UP[,>]') $(grep -cE '^[0-9]+: e' $O/wired/shutdown.log)" "0 1"; check wired-poweroff "$(grep -c 'powered off cleanly' $O/wired/log)" 1; fi
if [ -n "$DRV" ]; then for m in $DRIVERS; do check "driver-loads-$m" "$(grep -c "LOADED $m\." $O/drivers/serial.log)" 1; done; fi
for n in $VMS; do check "$n-no-warnings" "$(grep -cE 'NOT SEEN|NO CHANGE|NOTHING DRAWN|DID NOT' $O/$n/log)" 0; done
rm -f $D/*.img
magick montage $(for n in first $VMS; do ls $O/$n/*.png; done) -tile 4x -geometry 420x+4+4 $O/sheet.png
exit $bad
