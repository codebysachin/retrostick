**To update a drive that already has RetroStick and keep the ROMS partition**, write only the first partition. Copy important saves off it first. Replace `sdX1` with the partition labelled RETROSTICK; the wrong name erases the wrong partition:

```bash
sudo umount /dev/sdX?*
```

```bash
gunzip -c retrostick-VERSION.img.gz | tail -c +1048577 | sudo dd of=/dev/sdX1 bs=4M conv=fsync status=progress
```

**For a new drive, follow the README. Full flashing erases the whole drive.**

- Needs a CPU with SSE2 (Pentium 4, Pentium M, Atom or newer), 512 MB of RAM and BIOS/Legacy boot.
- Some included emulators have non-commercial licences: do not sell drives made with this image.
- No commercial games or BIOS files are included.
