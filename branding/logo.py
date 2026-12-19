#!/usr/bin/env python3
"""Draws the RetroStick logo pixel by pixel: ./branding/logo.py (needs Pillow; Aseprite is optional).
Writes the PNGs here, the boot menu picture (boot/splash.png) and the menu's copy (launcher/logo.txt)."""
import pathlib, shutil, subprocess, tempfile
from PIL import Image
HERE = pathlib.Path(__file__).resolve().parent; ROOT = HERE.parent
P = dict(k="14161F", d="262A39", m="3A4058", l="5A6384", w="F2F4F8", s="C3C8D4", g="8990A3", y="F2B632", Y="FFDD7A", o="C07F1C",
         r="E4474B", R="FF8A80", n="9E2A3A", p="8E7CE8", P="B9ACFF", q="5B4BB0", t="33B3A6", T="8CE8CF", b="3B8EEA", B="8FC2FF", c="2258A0", i="196E66")
P = {a: tuple(int(c[i:i+2], 16) for i in (0, 2, 4)) + (255,) for a, c in P.items()}
class Art:
    def __init__(s, w, h): s.im = Image.new("RGBA", (w, h)); s.w, s.h = w, h
    def px(s, x, y, c):
        if 0 <= x < s.w and 0 <= y < s.h: s.im.putpixel((x, y), P[c])
    def rect(s, x, y, w, h, c):
        for j in range(h):
            for i in range(w): s.px(x + i, y + j, c)
    def round(s, x, y, w, h, c, cut=2):
        for j in range(h):
            for i in range(w):
                e = min(i, w - 1 - i) + min(j, h - 1 - j)
                if e >= cut: s.px(x + i, y + j, c)
    def body(s, x, y, w, h, base, hi, lo, cut=3):  # outline, then light from the top left
        s.round(x, y, w, h, "k", cut); s.round(x + 1, y + 1, w - 2, h - 2, lo, cut); s.round(x + 1, y + 1, w - 3, h - 3, hi, cut); s.round(x + 2, y + 2, w - 4, h - 4, base, cut - 1)
    def disc(s, cx, cy, r, c):
        for y in range(s.h):
            for x in range(s.w):
                if (x + .5 - cx) ** 2 + (y + .5 - cy) ** 2 <= r * r: s.px(x, y, c)
    def grid(s, x, y, rows, pal):
        for j, r in enumerate(rows):
            for i, ch in enumerate(r):
                if ch in pal: s.px(x + i, y + j, pal[ch])
def dpad(a, x, y, t=3, c="d", hi="l"):  # plus shape with arms as long as they are thick
    a.rect(x + t - 1, y - 1, t + 2, 3 * t + 2, "k"); a.rect(x - 1, y + t - 1, 3 * t + 2, t + 2, "k")
    a.rect(x + t, y, t, 3 * t, c); a.rect(x, y + t, 3 * t, t, c); a.rect(x + t, y, t, 1, hi); a.rect(x, y + t, t, 1, hi); a.rect(x + 2 * t, y + t, t, 1, hi)
GLYPH = {"A": [".#.", "#.#", "###", "#.#", "#.#"], "B": ["##.", "#.#", "##.", "#.#", "##."], "X": ["#.#", "#.#", ".#.", "#.#", "#.#"], "Y": ["#.#", "#.#", ".#.", ".#.", ".#."]}
def key(a, cx, cy, ch, c, hi, lo):  # 7x7 button with a letter
    a.round(cx - 4, cy - 4, 9, 9, "k", 2); a.round(cx - 3, cy - 3, 7, 7, lo, 1); a.round(cx - 3, cy - 3, 7, 6, c, 1); a.rect(cx - 2, cy - 3, 5, 1, hi)
    a.grid(cx - 1, cy - 2, GLYPH[ch], {"#": "k"})
def pill(a, x, y):  # Select / Start
    a.round(x, y, 9, 5, "k", 1); a.round(x + 1, y + 1, 7, 3, "g", 1); a.rect(x + 2, y + 1, 5, 1, "s")
def controller():  # the logo, as (layer name, picture) from back to front
    layers = []; a = Art(92, 40); before = a.im.copy()
    def layer(name):
        nonlocal before
        im = Image.new("RGBA", a.im.size)
        for y in range(a.h):
            for x in range(a.w):
                if a.im.getpixel((x, y)) != before.getpixel((x, y)): im.putpixel((x, y), a.im.getpixel((x, y)))
        layers.append((name, im)); before = a.im.copy()
    a.rect(75, 12, 16, 18, "k"); a.rect(75, 13, 15, 16, "s"); a.rect(75, 13, 15, 1, "w"); a.rect(75, 28, 15, 1, "g"); a.rect(89, 14, 1, 14, "g")
    for y in (16, 23): a.rect(82, y, 4, 3, "k"); a.rect(82, y + 2, 4, 1, "m")
    layer("usb plug")
    for x in (9, 53): a.round(x, 1, 14, 8, "k", 2); a.round(x + 1, 2, 12, 7, "g", 2); a.rect(x + 3, 2, 8, 1, "w")   # L and R
    layer("shoulder buttons")
    a.body(1, 4, 76, 34, "r", "R", "n", 6)
    layer("body")
    dpad(a, 7, 14, 5); a.rect(13, 20, 3, 3, "k")
    for dx, dy in ((7, 1), (7, 13), (1, 7), (13, 7)): a.px(7 + dx, 14 + dy, "g")
    layer("d-pad")
    pill(a, 25, 23); pill(a, 35, 23)
    layer("select and start")
    for i, c in enumerate("yyTT"): a.rect(29 + 3 * i, 13, 2, 2, c)   # little lights
    layer("lights")
    a.disc(60.5, 21.5, 12.7, "n")
    key(a, 60, 14, "X", "b", "B", "c"); key(a, 67, 21, "A", "y", "Y", "o"); key(a, 60, 28, "B", "t", "T", "i"); key(a, 53, 21, "Y", "p", "P", "q")
    layer("a b x y")
    return layers
def icon():  # 32 x 32 icon: same idea, no letters
    a = Art(32, 32)
    a.rect(25, 11, 7, 10, "k"); a.rect(25, 12, 6, 8, "s"); a.rect(25, 12, 6, 1, "w"); a.rect(28, 14, 2, 1, "k"); a.rect(28, 17, 2, 1, "k")
    a.body(0, 7, 27, 18, "r", "R", "n", 4)
    a.rect(6, 11, 3, 9, "k"); a.rect(3, 14, 9, 3, "k"); a.rect(7, 12, 1, 7, "l"); a.rect(4, 15, 7, 1, "l")
    for x, y, c in ((18, 11, "b"), (21, 14, "y"), (18, 17, "t"), (15, 14, "p")): a.rect(x, y, 3, 3, "k"); a.rect(x, y, 2, 2, c)
    a.rect(11, 20, 2, 1, "k"); a.rect(14, 20, 2, 1, "k")
    return a.im
F = {"R": ["######.", "##..###", "##...##", "##..###", "######.", "##.##..", "##..##.", "##...##"], "E": ["#######", "##.....", "##.....", "#####..", "##.....", "##.....", "##.....", "#######"],
     "T": ["########", "...##...", "...##...", "...##...", "...##...", "...##...", "...##...", "...##..."], "O": [".#####.", "###.###", "##...##", "##...##", "##...##", "##...##", "###.###", ".#####."],
     "S": [".######", "##.....", "##.....", ".#####.", ".....##", ".....##", ".....##", "######."], "I": ["####", ".##.", ".##.", ".##.", ".##.", ".##.", ".##.", "####"],
     "C": [".######", "###....", "##.....", "##.....", "##.....", "##.....", "###....", ".######"], "K": ["##...##", "##..##.", "##.##..", "####...", "####...", "##.##..", "##..##.", "##...##"]}
def word(text, hi, mid, lo):  # light top, darker bottom, hard shadow
    w = sum(len(F[c][0]) + 2 for c in text) + 1; a = Art(w + 1, 12)
    on = set(); x = 1
    for c in text:
        for j, r in enumerate(F[c]):
            on |= {(x + i, 1 + j) for i, ch in enumerate(r) if ch == "#"}
        x += len(F[c][0]) + 2
    for (i, j) in on:
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1, 2): a.px(i + dx, j + dy, "k")
    for (i, j) in on: a.px(i, j, hi if j < 3 else lo if j > 6 else mid)
    return a.im
def flat(layers):
    im = Image.new("RGBA", layers[0][1].size)
    for _, l in layers: im.alpha_composite(l)
    return im
def stacked():  # the logo above its name, in layers of one size
    pad, w1, w2 = controller(), word("RETRO", "w", "w", "s"), word("STICK", "R", "r", "n"); box = flat(pad).getbbox()
    cw, ch, w = box[2] - box[0], box[3] - box[1], w1.width + w2.width - 1; W, H = max(w, cw), ch + 4 + w1.height; out = []
    for name, l in pad:
        im = Image.new("RGBA", (W, H)); im.alpha_composite(l.crop(box), ((W - cw) // 2, 0)); out.append((name, im))
    im = Image.new("RGBA", (W, H)); x = (W - w) // 2; im.alpha_composite(w1, (x, ch + 4)); im.alpha_composite(w2, (x + w1.width - 1, ch + 4))
    return out + [("name", im)]
def up(im, n): return im.resize((im.width * n, im.height * n), Image.NEAREST)
def aseprite(layers, path):
    exe = shutil.which("aseprite") or "/Applications/Aseprite.app/Contents/MacOS/aseprite"
    if not pathlib.Path(exe).exists(): print("Aseprite not found, kept the old", path.name); return
    with tempfile.TemporaryDirectory() as t:
        lua = f'local s = Sprite({layers[0][1].width}, {layers[0][1].height})\n'
        for n, (name, im) in enumerate(layers):
            f = f"{t}/{n}.png"; im.save(f); make = "s.layers[1]" if n == 0 else "s:newLayer()"
            lua += f'do local l = {make}; l.name = "{name}"; s:newCel(l, 1, Image{{ fromFile = "{f}" }}, Point(0, 0)) end\n'
        pathlib.Path(f"{t}/a.lua").write_text(lua + f's:saveAs("{path}")\n'); subprocess.run([exe, "-b", "--script", f"{t}/a.lua"], check=True)
if __name__ == "__main__":
    layers = stacked(); logo = flat(layers)
    logo.save(HERE / "logo.png"); up(logo, 8).save(HERE / "logo-8x.png"); up(flat(controller()), 8).save(HERE / "controller-8x.png")
    for n in (1, 2, 4, 8, 16): up(icon(), n).save(HERE / f"icon-{32 * n}.png")
    aseprite(layers, HERE / "retrostick.aseprite"); aseprite([("icon", icon())], HERE / "icon.aseprite")
    # Boot menu: 640 x 480 with the logo in the upper part; the choices are drawn below it.
    boot = Image.new("RGBA", (640, 480), (0, 0, 0, 255)); big = up(logo, 4); boot.alpha_composite(big, ((640 - big.width) // 2, 36)); boot.convert("RGB").quantize(32).save(ROOT / "boot/splash.png")
    # Menu program: one character per pixel, after a list of colours.
    names = {}; rows = []
    for y in range(logo.height):
        row = ""
        for x in range(logo.width):
            r, g, b, a = logo.getpixel((x, y)); row += names.setdefault((r, g, b), chr(65 + len(names))) if a else "."
        rows.append(row)
    (ROOT / "launcher/logo.txt").write_text("".join(f"{c} {r:02X}{g:02X}{b:02X}\n" for (r, g, b), c in names.items()) + "\n" + "\n".join(rows) + "\n")
    print("logo", logo.size, "colours", len(names))
