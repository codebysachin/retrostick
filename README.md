<p align="center">
  <img src="branding/logo-8x.png" alt="RetroStick logo: a red game controller shaped like a pen drive" width="460">
</p>

# RetroStick

A small retro gaming system for old 32-bit PCs that boots from a pen drive. The image is
about 260 MB, so a 2 GB drive is enough and an 8 GB one leaves about 7 GB for games.

## Put it on a pen drive (this erases the drive)

1. Get [balenaEtcher](https://etcher.balena.io) (Mac, Windows, Linux) or, on Windows, Rufus in "DD image" mode.
2. Download `retrostick-VERSION.img.gz` (for example `retrostick-0.1.4.img.gz`) from the [latest release](https://github.com/codebysachin/retrostick/releases/latest),
   choose it in Etcher (no need to unpack it), choose the pen drive, and flash.
   On Linux you can use the terminal instead, see below.
3. Put the drive in the old PC and pick it in the boot menu (often F12, F11, F8 or Esc).
   PCs with UEFI need "Legacy" or "CSM" boot turned on.
4. The first start creates a second partition called `ROMS` in the free space. Choose **Shut down**.
5. Plug the drive into any computer and copy games into the matching folders on `ROMS`.
   Windows 7 and older only show the first partition of a pen drive; use a newer PC or a Mac.

### Flashing from a Linux terminal

In the folder with both downloaded files, check the download. Versions up to 0.1.3 are named `retrostick.img.gz`,
without a version:

```bash
sha256sum -c retrostick-VERSION.img.gz.sha256
```

Find the pen drive by its size and model. It is a whole disk such as `sdb`, not a partition such as `sdb1`:

```bash
lsblk -d -o NAME,SIZE,MODEL,TRAN
```

Unmount it if it was opened automatically, then write the image. Replace `sdX` with your pen drive
and `VERSION` with the version you downloaded.
**The wrong name erases the wrong disk.**

```bash
sudo umount /dev/sdX?*
```

```bash
gunzip -c retrostick-VERSION.img.gz | sudo dd of=/dev/sdX bs=4M conv=fsync status=progress
```

## Controls

| | Controller | Keyboard |
|---|---|---|
| Move / select / back | D-pad, A, B | Arrows, Enter, Esc |
| Quit a game | Select + Start | Esc |
| Emulator settings | Hold Start | F1 |

| Console button | Standard key | | Console button | Standard key |
|---|---|---|---|---|
| D-pad | Arrow keys | | L / R | Q / W |
| A (Circle) | X | | L2 / R2 | 1 / 2 |
| B (Cross) | Z | | L3 / R3 | 3 / 4 |
| X (Triangle) | S | | Select | Right Shift |
| Y (Square) | A | | Start | Enter |

Choose **Controls** in the menu to change any key. Esc and F1-F12 stay reserved. Holding Start for two
seconds opens the emulator settings. These keys are for player 1 on the keyboard. Controllers are set up
automatically and can be changed in the emulator settings. Use a USB cable: there is no Bluetooth.
The 8BitDo SN30 Pro (X-input mode) and PS4 controllers have their own button profiles,
tested with simulated controllers.

## Wi-Fi and Get games

Choose **Wi-Fi** in the menu, pick your network and type its password, with the keyboard or with a controller on
the letters shown. RetroStick connects to it by itself from then on. A network cable works without any setup.

- WPA2 networks and open ones work. WPA3-only, WEP and company networks with a user name do not.
- Built-in cards: common Intel (3945ABG to 6000 series), Atheros, Ralink and Realtek cards and a few Broadcom ones.
  Most Broadcom cards need firmware that may not be given away. Many USB adapters work too.
- If the PC has a Wi-Fi switch or key, it must be on.
- The drive stores a key made from the password in `config/wifi.conf`, not the password itself. That key is still
  enough to join your Wi-Fi, so choose **Disconnect and forget this network** before you give the drive away.

**Get games** downloads straight to the drive, so no second computer is needed:

- Pick one of the 40 free games in the list. They come from their makers' own pages, under free licences. Left and
  Right move ten lines at a time.
- Or choose **Enter a web address** and type a direct link to a game file, such as `example.org/game.nes`.
  The address must end in the file name. Download only games you have the right to use.

## What runs

NES, SNES, Mega Drive, Mega-CD, Master System, Game Gear, Game Boy, GBC, GBA, PlayStation,
arcade (MAME 2003-Plus sets), Atari 2600/7800/Lynx, Neo Geo Pocket, WonderSwan. Two free games are built in.
Mega-CD and Lynx need BIOS files that you supply. There is no Bluetooth or online play.

Minimum: a CPU with SSE2 (Pentium 4, Pentium M, Atom or newer) and 512 MB of RAM.

## Low lag

**Low lag** in the menu is on by default. Buttons and sound then respond faster on the 8-bit and 16-bit consoles.
PlayStation, arcade and Game Boy Advance games, and **Safe graphics**, always use the normal settings, because they
need the spare time to run smoothly. If a game stutters or its sound crackles, select **Low lag** to switch it off.
A TV adds its own delay, so use its game mode.

## If something goes wrong

- **Black screen:** pick **Safe graphics** in the boot menu. It is slower.
- **A game fails:** see `logs/game.log` on `ROMS`. `logs/boot.log` lists the hardware found.
- **The PC does not turn off, or does not start again afterwards:** see `logs/shutdown.log`. To see where it stops,
  start with **Show boot messages** and then choose **Shut down**.
- **No boot at all:** try a USB 2.0 port, then **Show boot messages**.

`mitigations=off` in `boot/syslinux.cfg` trades CPU security fixes for speed. The
system only makes connections that you start and accepts none from outside, so the exposure is small; remove it if you prefer.

## Build it

Needs only Docker: `./make.sh` (or one step: `cores`, `launcher`, `rootfs`, `image`).
`./make.sh test` boots the image in virtual 32-bit PCs and checks the menu, games, controllers, simulated Wi-Fi, downloads, safe graphics and shutdown.

### Releases

GitHub Actions builds the image, runs the same tests and publishes a release when a version tag is pushed:

```bash
git tag v0.1.4 && git push origin v0.1.4
```

Nothing is published if a check fails. **Run workflow** on the Actions page builds and tests without publishing.

| Folder | Contents |
|---|---|
| `branding/` | The logo: Aseprite files, PNGs, and `logo.py`, which draws them and the copies used while starting |
| `launcher/` | The menu, in Rust; draws straight to the screen with no desktop |
| `overlay/` | Start-up scripts and settings copied into the system |
| `initramfs/` | Finds the pen drive at boot |
| `build/` | Build scripts. The base is Alpine Linux 3.23 (32-bit); four cores are compiled here, at fixed versions (newer PlayStation cores crash on 32-bit) |
| `tests/` | Homemade test ROMs and the QEMU test run |

Genesis Plus GX, Snes9x 2010 and MAME 2003-Plus have non-commercial licences: fine for
personal use, but do not sell drives made with this image.
