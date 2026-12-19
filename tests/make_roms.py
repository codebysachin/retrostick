#!/usr/bin/env python3
"""Writes tiny self-made ROMs that fill the screen with one colour, to prove each core runs."""
import struct, sys, pathlib
out = pathlib.Path(sys.argv[1])
def put(rel, data):
    p = out / rel; p.parent.mkdir(parents=True, exist_ok=True); p.write_bytes(bytes(data))

# NES: set backdrop to green ($2A) and turn the picture on.
code = bytes.fromhex("78d8a2ff9a" "2c0220" "10fb" "2c0220" "10fb" "a93f8d0620" "a9008d0620" "a92a8d0720" "a9008d0620" "8d0620" "a90a8d0120")
code += b"\x4c" + struct.pack("<H", 0x8000 + len(code))
prg = bytearray(code.ljust(0x8000, b"\xea")); prg[0x7ffa:] = struct.pack("<3H", 0x8000, 0x8000, 0x8000)
put("nes/Green Test.nes", b"NES\x1a\x02\x01\0\0" + bytes(8) + prg + bytes(8192))

# Mega Drive: backdrop to blue through the VDP.
v = struct.pack(">II", 0xFFFF00, 0x200) + struct.pack(">I", 0x200) * 62
hdr = (b"SEGA MEGA DRIVE " + b"(C)TEST 2026.JAN" + b"BLUE TEST".ljust(48) * 2 + b"GM 00000000-00").ljust(0x100 - 0x10, b" ") + b"U".ljust(16)
prog = bytearray()
prog += bytes.fromhex("46fc2700" "103900a10001" "0200000f" "670a" "23fc5345474100a14000")   # TMSS handshake
for reg in (0x8004, 0x8144, 0x8700, 0x8C81): prog += bytes.fromhex("33fc") + struct.pack(">HI", reg, 0xC00004)
prog += bytes.fromhex("23fcc000000000c00004" "33fc0e0000c00000" "60fe")
put("megadrive/Blue Test.md", (v + hdr + prog).ljust(0x20000, b"\0"))

# SNES: backdrop to red, brightness up.
code = bytes.fromhex("78" "18fb" "e220" "a9808d0021" "9c2121" "a91f8d2221" "9c2221" "a90f8d0021" "80fe")
rom = bytearray(code.ljust(0x20000, b"\0"))
rom[0x7fc0:0x7fdc] = b"RED TEST".ljust(21) + bytes([0x20, 0, 7, 0, 1, 0, 0])
rom[0x7fdc:0x7fe0] = b"\xff\xff\0\0"; rom[0x7ffc:0x7ffe] = b"\x00\x80"
s = sum(rom) & 0xffff; rom[0x7fdc:0x7fe0] = struct.pack("<HH", s ^ 0xffff, s)
put("snes/Red Test.sfc", rom)

# SNES button tester: the screen shows one colour per button, grey when none is held.
PAD = "b y select start up down left right a x l r none".split()
PAD_RGB = [(31,0,0), (0,31,0), (0,0,31), (31,31,0), (31,0,31), (0,31,31), (31,15,0), (15,0,31), (0,15,0), (15,0,0), (0,0,15), (31,15,31), (15,15,15)]
code = bytes.fromhex("78" "18fb" "e230" "a9808d0021" "9c2121" "a90f8d0021" "a9018d0042")
loop = len(code)
code += bytes.fromhex("ad1242" "10fb" "ad1242" "2901" "d0f9" "a200"          # wait for vblank and the pad
                      "ad1942" "0a" "b00e" "e8" "e008" "d0f8"                  # B Y Select Start Up Down Left Right
                      "ad1842" "0a" "b005" "e8" "e00c" "d0f8"                  # A X L R
                      "ea" "8a0aaa" "9c2121" "bd00908d2221" "e8" "bd00908d2221" "ad1242" "30fb")
# The first branch lands on the nop after the second loop.
i = code.index(bytes.fromhex("0ab00e")) + 3; j = code.index(bytes.fromhex("ea8a0aaa"))
code = bytearray(code); code[i - 1] = j - i
k = code.index(bytes.fromhex("0ab005e8e00c")) + 3; code[k - 1] = j - k
code += bytes([0x80, (loop - len(code) - 2) & 0xff])
rom = bytearray(bytes(code).ljust(0x20000, b"\0"))
for n, (r, g, b) in enumerate(PAD_RGB): rom[0x1000 + 2 * n:0x1002 + 2 * n] = struct.pack("<H", r | g << 5 | b << 10)
rom[0x7fc0:0x7fdc] = b"PAD TEST".ljust(21) + bytes([0x20, 0, 7, 0, 1, 0, 0])
rom[0x7fdc:0x7fe0] = b"\xff\xff\0\0"; rom[0x7ffc:0x7ffe] = b"\x00\x80"
s = sum(rom) & 0xffff; rom[0x7fdc:0x7fe0] = struct.pack("<HH", s ^ 0xffff, s)
put("../testroms-keys/Pad Test.sfc", rom)

# Game Boy Color: white-to-orange palette on an empty background.
rom = bytearray(0x8000); rom[0x100:0x104] = b"\x00\xc3\x50\x01"
logo = bytes.fromhex("ceed6666cc0d000b03730083000c000d0008111f8889000edccc6ee6ddddd999bbbb67636e0eecccdddc999fbbb9333e")
rom[0x104:0x134] = logo; rom[0x134:0x13a] = b"ORANGE"; rom[0x143] = 0x80
code = bytes.fromhex("f3" "3e80e068") + bytes.fromhex("3e5fe069" "3e02e069") * 4 + bytes.fromhex("3e91e040" "18fe")
rom[0x150:0x150 + len(code)] = code
rom[0x14d] = (-sum(rom[0x134:0x14d]) - 25) & 0xff
put("gbc/Orange Test.gbc", rom)

# GBA: mode 3 bitmap filled with magenta (ARM code).
arm = [0xE3A00301, 0xE59F1014, 0xE5801000, 0xE3A02406, 0xE59F300C, 0xE3A04B4B, 0xE4823004, 0xE2544001, 0x1AFFFFFC, 0xEAFFFFFE]
# literals sit right after the code: DISPCNT value, then two magenta pixels
lit = [0x0403, 0x7C1F7C1F]
def ldr(rd, at, target): return 0xE59F0000 | rd << 12 | (target - at - 8)
base = 0xC0; arm[1] = ldr(1, base + 4, base + 40); arm[4] = ldr(3, base + 16, base + 44)
rom = bytearray(0x4000); rom[0:4] = struct.pack("<I", 0xEA00002E); rom[0xb2] = 0x96; rom[0xa0:0xac] = b"MAGENTATEST "
rom[0xbd] = (-sum(rom[0xa0:0xbd]) - 0x19) & 0xff
rom[0xc0:0xc0 + 48] = struct.pack("<12I", *arm, *lit)
put("gba/Magenta Test.gba", rom)

# PlayStation: fill VRAM with cyan through the GPU (MIPS code in a PS-EXE).
m = [0x3C081F80, 0x35081810]                                 # t0 = GP0
def gp(v, off): return [0x3C090000 | v >> 16, 0x35290000 | v & 0xffff, 0xAD090000 | off]
for w in (0x00000000, 0x08000001, 0x06C60260, 0x07040010, 0x03000000): m += gp(w, 4)
m += gp(0x02C8C800, 0) + gp(0, 0) + gp(0x01FF03F0, 0) + [0x0800_0000 | (0x80010000 >> 2 & 0x3ffffff), 0]
m[-2] = 0x1000FFFF                                           # branch to itself
text = struct.pack(f"<{len(m)}I", *m).ljust(0x800, b"\0")
h = bytearray(0x800); h[0:8] = b"PS-X EXE"; struct.pack_into("<I", h, 0x10, 0x80010000)
struct.pack_into("<II", h, 0x18, 0x80010000, len(text)); struct.pack_into("<I", h, 0x30, 0x801FFF00)
put("psx/Cyan Test.exe", bytes(h) + text)
