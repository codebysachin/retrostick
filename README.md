# RetroStick

A small retro gaming system for old 32-bit PCs that boots from a pen drive. The image is
about 260 MB, so a 2 GB drive is enough and an 8 GB one leaves about 7 GB for games.

## Put it on a pen drive (this erases the drive)

1. Get [balenaEtcher](https://etcher.balena.io) (Mac, Windows, Linux) or, on Windows, Rufus in "DD image" mode.
2. Download `retrostick.img.gz` from the [latest release](https://github.com/codebysachin/retrostick/releases/latest),
   choose it in Etcher (no need to unpack it), choose the pen drive, and flash.
   On Linux you can use the terminal instead, see below.
3. Put the drive in the old PC and pick it in the boot menu (often F12, F11, F8 or Esc).
   PCs with UEFI need "Legacy" or "CSM" boot turned on.
4. The first start creates a second partition called `ROMS` in the free space. Choose **Shut down**.
5. Plug the drive into any computer and copy games into the matching folders on `ROMS`.
   Windows 7 and older only show the first partition of a pen drive; use a newer PC or a Mac.

### Flashing from a Linux terminal

In the folder with both downloaded files, check the download:

```bash
sha256sum -c retrostick.img.gz.sha256
```

Find the pen drive by its size and model. It is a whole disk such as `sdb`, not a partition such as `sdb1`:

```bash
lsblk -d -o NAME,SIZE,MODEL,TRAN
```

Unmount it if it was opened automatically, then write the image. Replace `sdX` with your pen drive.
**The wrong name erases the wrong disk.**

```bash
sudo umount /dev/sdX?*
```

```bash
gunzip -c retrostick.img.gz | sudo dd of=/dev/sdX bs=4M conv=fsync status=progress
```

## Controls

| | Controller | Keyboard |
|---|---|---|
| Move / select / back | D-pad, A, B | Arrows, Enter, Esc |
| Quit a game | Select + Start | Esc |
| Emulator settings | Hold Start | F1 |
| In-game buttons | as labelled | Arrows, Z, X, A, S, Enter, right Shift |

## What runs

NES, SNES, Mega Drive, Mega-CD, Master System, Game Gear, Game Boy, GBC, GBA, PlayStation,
arcade (MAME 2003-Plus sets), Atari 2600/7800/Lynx, Neo Geo Pocket, WonderSwan. Two free games are built in.
Mega-CD and Lynx need BIOS files that you supply. There is no Wi-Fi, Bluetooth or online play.

Minimum: a CPU with SSE2 (Pentium 4, Pentium M, Atom or newer) and 512 MB of RAM.

## If something goes wrong

- **Black screen:** pick **Safe graphics** in the blue boot menu. It is slower.
- **A game fails:** see `logs/game.log` on `ROMS`. `logs/boot.log` lists the hardware found.
- **No boot at all:** try a USB 2.0 port, then **Show boot messages**.

`mitigations=off` in `boot/syslinux.cfg` trades CPU security fixes for speed. There is no
network support in this system, so the exposure is small; remove it if you prefer.

## Build it

Needs only Docker: `./make.sh` (or one step: `cores`, `launcher`, `rootfs`, `image`).
`./make.sh test` boots the image in virtual 32-bit PCs and checks the menu, games, safe graphics and shutdown.

| Folder | Contents |
|---|---|
| `launcher/` | The menu, in Rust; draws straight to the screen with no desktop |
| `overlay/` | Start-up scripts and settings copied into the system |
| `initramfs/` | Finds the pen drive at boot |
| `build/` | Build scripts. The base is Alpine Linux 3.23 (32-bit); four cores are compiled here, at fixed versions (newer PlayStation cores crash on 32-bit) |
| `tests/` | Homemade test ROMs and the QEMU test run |

Genesis Plus GX, Snes9x 2010 and MAME 2003-Plus have non-commercial licences: fine for
personal use, but do not sell drives made with this image.
