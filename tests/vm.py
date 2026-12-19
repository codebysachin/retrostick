#!/usr/bin/env python3
"""Boots the image in QEMU and drives it. Usage: vm.py DISK OUTDIR STEP...
Steps: wait:SECS  splash:MAXSECS  restart:MAXSECS  key:NAME[*N]  type:TEXT  hold:NAME  press:NAME  dead:NAME  shot:NAME  still:MAXSECS (until the picture stops changing)  off:MAXSECS (wait for power-off)
       bootmenu:MAXSECS  menu:MAXSECS (until the launcher shows)  lit:MAXSECS (until a game draws)  mark:  then  change:MAXSECS (until the picture differs from the mark)"""
import hashlib, json, os, re, socket, subprocess, sys, time
disk, out, steps = sys.argv[1], sys.argv[2], sys.argv[3:]
os.makedirs(out, exist_ok=True); sock = f"/tmp/mon{os.getpid()}"
env = os.environ
q = subprocess.Popen(["qemu-system-i386", "-M", "pc", "-cpu", env.get("CPU", "coreduo"), "-m", env.get("MEM", "512"), "-smp", env.get("SMP", "1"),
    "-accel", "tcg,tb-size=256", "-vga", env.get("VGA", "std"), "-display", "none", "-serial", f"file:{out}/serial.log",
    "-device", "usb-ehci,id=u", "-drive", f"if=none,id=d,file={disk},format=raw", "-device", "usb-storage,bus=u.0,drive=d,bootindex=1",
    *([] if env.get("NOSOUND") else ["-audiodev", "none,id=a", "-device", "AC97,audiodev=a"]), *(["-nic", "user,model=e1000"] if env.get("WIRED") else ["-net", "none"]),
    *(["-rtc", env["RTC"]] if env.get("RTC") else []),
    *(["-kernel", "/p/out/boot-files/vmlinuz", "-initrd", env["INITRD"], "-append", "quiet loglevel=3 mitigations=off"] if env.get("INITRD") else []), "-monitor", f"unix:{sock},server,nowait", "-qmp", f"unix:{sock}q,server,nowait"])
MENU = (b"\x14\x16\x1f", b"\x10\x14\x18", b"\x10\x14\x19", b"\x10\x14\x1b")  # launcher background in 32-bit and 16-bit colour
t0 = time.time(); s = socket.socket(socket.AF_UNIX)
for _ in range(100):
    try: s.connect(sock); break
    except OSError: time.sleep(.1)
def cmd(c):
    s.sendall(c.encode() + b"\n"); time.sleep(.35)
def shot(name):
    ppm = f"/tmp/{os.getpid()}-{name}.ppm"; cmd(f"screendump {ppm}"); time.sleep(.5); return ppm
qf = idle = None
def qmp(name, **args):  # unlike the plain monitor, this can hold a key and says when a picture is complete
    global qf
    if qf is None:
        c = socket.socket(socket.AF_UNIX); c.connect(sock + "q"); qf = c.makefile("rw"); qf.readline(); qmp("qmp_capabilities")
    qf.write(json.dumps({"execute": name, "arguments": args}) + "\n"); qf.flush()
    while True:
        m = json.loads(qf.readline())
        if "error" in m: raise RuntimeError(m["error"])
        if "return" in m: return
def grab():
    p = f"/tmp/{os.getpid()}-grab.ppm"; qmp("screendump", filename=p); return open(p, "rb").read()
def centre(ppm):
    hd, px = ppm.split(b"255\n", 1); w, h = map(int, hd.split()[1:3]); o = (h // 2 * w + w // 2) * 3; return px[o:o+3]
BOOT = b"P6\n640 480"  # size of the boot menu picture
def logo(ppm): return len(re.findall(rb"[\xe0-\xe8][\x44-\x48][\x48-\x4c]", ppm)) > 2000  # the red of the logo, also in 16-bit colour
def whole_logo(secs):  # the logo on a black screen, finished: two equal pictures in a row
    last = None; end = time.time() + secs
    while q.poll() is None and time.time() < end:
        try: pic = grab()
        except (OSError, ValueError): return None  # the PC just went off
        if not pic.startswith(BOOT) and pic[-3:] == b"\0\0\0" and logo(pic):
            if pic == last: return pic
            last = pic
        time.sleep(.05)
def save(ppm, name): subprocess.run(["magick", "-", f"{out}/{name}.png"], input=ppm, check=True)
def qkey(name, down): qmp("input-send-event", events=[{"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": name}}}])
for i, st in enumerate(steps):
    k, _, a = st.partition(":")
    if k == "wait": time.sleep(float(a))
    elif k == "key":
        name, _, n = a.partition("*")
        for _ in range(int(n or 1)): cmd(f"sendkey {name}")
    elif k == "type":
        names = {":": "shift-semicolon", "/": "slash", ".": "dot", "-": "minus", " ": "spc"}
        for c in a: cmd("sendkey " + names.get(c, f"shift-{c.lower()}" if c.isupper() else c))
    elif k == "shot":
        subprocess.run(["magick", shot(a), f"{out}/{a}.png"], check=True); print(f"[{time.time()-t0:.0f}s] {a}")
    elif k in ("press", "dead"):  # hold a key until the middle of the picture changes (dead: it must not change)
        idle = idle or centre(grab()); seen = None; qkey(a, True); end = time.time() + (30 if k == "press" else 5)
        while not seen and time.time() < end:
            pic = grab()
            if centre(pic) != idle: seen = pic
        qkey(a, False)
        if k == "press":
            open(f"/tmp/{os.getpid()}-press.ppm", "wb").write(seen or pic); subprocess.run(["magick", f"/tmp/{os.getpid()}-press.ppm", f"{out}/press_{a}.png"], check=True)
        if bool(seen) != (k == "press"): print(f"KEY {a}:", "NO CHANGE" if k == "press" else "DID NOT stay without effect")
        # The screen flips between an old and a new picture, so wait for several calm samples.
        end = time.time() + 30; calm = 0
        while calm < 6 and time.time() < end: calm = calm + 1 if centre(grab()) == idle else 0; time.sleep(.1)
        if calm < 6: print(f"KEY {a}: picture DID NOT return to idle")
    elif k == "hold": cmd(f"sendkey {a} 3000"); time.sleep(3)  # long enough for a slow emulated frame
    elif k == "still":
        idle = None; last, same, end = None, 0, time.time() + float(a)
        while same < 3 and time.time() < end:
            time.sleep(1); h = hashlib.md5(open(shot("poll"), "rb").read()).hexdigest(); same = same + 1 if h == last else 0; last = h
    elif k == "change":  # wait until the picture differs from the previous step's
        end = time.time() + float(a)
        while time.time() < end and hashlib.md5(open(shot("poll"), "rb").read()).hexdigest() == ref: time.sleep(1)
        if time.time() >= end: print("NO CHANGE within", a)
    elif k == "bootmenu":  # wait for the boot menu: the logo on a 640 x 480 screen
        end = time.time() + float(a)
        while time.time() < end and not ((pic := grab()).startswith(BOOT) and logo(pic)): time.sleep(.1)
        if time.time() >= end: print("BOOT MENU NOT SEEN within", a)
    elif k == "menu":  # wait until the launcher is on screen (its background colour in the corner)
        end = time.time() + float(a); logos = []
        while time.time() < end and (pic := grab()).split(b"255\n", 1)[1][:3] not in MENU:
            if not pic.startswith(BOOT) and logo(pic) and pic not in logos: logos.append(pic); save(pic, f"logo_{len(logos)}")
            time.sleep(.2)
        if time.time() >= end: print("MENU NOT SEEN within", a)
    elif k == "lit":  # wait until a game is drawing: centre pixel neither black nor the launcher's background
        end = time.time() + float(a)
        while time.time() < end:
            hd, px = open(shot("poll"), "rb").read().split(b"255\n", 1); w, h = map(int, hd.split()[1:3])
            o = (h // 2 * w + w // 2) * 3
            if px[o:o+3] not in (b"\0\0\0", *MENU): break
            time.sleep(.5)
        else: print("NOTHING DRAWN within", a)
    elif k == "mark": ref = hashlib.md5(open(shot("poll"), "rb").read()).hexdigest()
    elif k == "splash":  # wait for the logo that shows while the system starts
        pic = whole_logo(float(a))
        if pic: save(pic, "splash_start"); print("logo while starting")
        else: print("LOGO NOT SEEN within", a)
    elif k == "restart":  # the logo, then the boot menu again
        pic = whole_logo(float(a)); end = time.time() + float(a)
        if pic: save(pic, "splash_restart"); print("logo while restarting")
        while time.time() < end and not ((pic := grab()).startswith(BOOT) and logo(pic)): time.sleep(.1)
        print("boot menu after restarting" if time.time() < end else "DID NOT RESTART")
    elif k == "off":
        pic = whole_logo(float(a))
        if pic: save(pic, "splash_off"); print("logo while shutting down")
        try: q.wait(float(a)); print(f"[{time.time()-t0:.0f}s] powered off cleanly")
        except subprocess.TimeoutExpired: print("DID NOT POWER OFF")
    if q.poll() is not None and k != "off" and not steps[i + 1:i + 2] == [x for x in steps[i + 1:i + 2] if x.startswith("off")]: print("qemu exited early at", st); break
if q.poll() is None: cmd("quit"); q.wait(10)
