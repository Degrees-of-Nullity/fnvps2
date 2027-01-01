#!/usr/bin/env python3
"""Drive PCSX2 on Windows from scripts: start, press keys, capture, save states, GS dumps.

It uses its own PCSX2 profile (build/pcsx2-profile), so the settings, memory cards and save states
of the person's own PCSX2 are never written. Key presses go to the emulator window only and do not
take the keyboard focus. It stops only the PCSX2 process that it started.

  pcsx2ctl.py start <disc image or .elf> [--turbo] [Setting=value ...]     as in PCSX2.ini, for this start only
  pcsx2ctl.py keys "Return:0.1 wait:2 W+K:1.5"     keys held together, then seconds
  pcsx2ctl.py shot <file.png>
  pcsx2ctl.py save|load <slot>
  pcsx2ctl.py snap                                 the emulator's own screenshot; works minimised
  pcsx2ctl.py dump                                 one-frame GS dump and screenshot (both in snaps)
  pcsx2ctl.py status | stop
"""
import ctypes, ctypes.wintypes as wt, json, os, re, socket, struct, subprocess, sys, time, zlib
from pathlib import Path

from found import found

ROOT = Path(__file__).resolve().parent.parent
PROFILE = ROOT / "build" / "pcsx2-profile"
RUN = PROFILE / "run.json"
EXE = found("PCSX2_EXE", "PCSX2/pcsx2-qt.exe")
OWN = Path(os.environ.get("PCSX2_USER_DATA", Path.home() / "Documents" / "PCSX2"))


def free_port(name):
    """Where the emulator will listen: never where another one does already, a working copy's or the person's own (28011). Copies begin at different places, for two that start at once."""
    first = zlib.crc32(name.encode()) % 1900
    for n in range(1900):
        port = 28100 + (first + n) % 1900
        with socket.socket() as s:
            try: s.bind(("127.0.0.1", port))
            except OSError: continue
            return port
    sys.exit("no port is free")


SETTINGS = {
    "EnablePINE": "true", "EnableEEConsole": "true", "OutputMuted": "true", "ConfirmShutdown": "false",
    "OsdShowFPS": "true", "OsdShowVPS": "true", "OsdShowSpeed": "true", "OsdShowGSStats": "true",
    "OsdShowResolution": "true", "OsdShowCPU": "true",
    "GSDumpSingleFrame": "Keyboard/F7", "MainWindowGeometry": "", "MainWindowState": "",
}
VK = {"Return": 0x0D, "Backspace": 0x08, "Tab": 0x09, "Escape": 0x1B, "Space": 0x20,
      "Left": 0x25, "Up": 0x26, "Right": 0x27, "Down": 0x28, "Period": 0xBE}
VK.update({f"F{n}": 0x6F + n for n in range(1, 13)})

if os.name == "nt":  # elsewhere the module can be read, for what others take from it, and drives nothing
    u, g, k = ctypes.WinDLL("user32"), ctypes.WinDLL("gdi32"), ctypes.WinDLL("kernel32")
    u.PostMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
    for f in (u.GetDC, g.CreateCompatibleDC, g.CreateCompatibleBitmap, g.SelectObject):
        f.restype = ctypes.c_void_p
    u.GetDC.argtypes = [wt.HWND]; u.ReleaseDC.argtypes = [wt.HWND, ctypes.c_void_p]
    u.PrintWindow.argtypes = [wt.HWND, ctypes.c_void_p, wt.UINT]
    g.CreateCompatibleDC.argtypes = g.DeleteDC.argtypes = g.DeleteObject.argtypes = [ctypes.c_void_p]
    g.CreateCompatibleBitmap.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
    g.SelectObject.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
    g.GetDIBits.argtypes = [ctypes.c_void_p, ctypes.c_void_p, wt.UINT, wt.UINT, ctypes.c_void_p, ctypes.c_void_p, wt.UINT]
    u.SetProcessDPIAware()
    ENUM = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)


def profile():
    ini = PROFILE / "PCSX2" / "inis" / "PCSX2.ini"  # -datapath adds the PCSX2 folder itself
    ini.parent.mkdir(parents=True, exist_ok=True)
    text = (OWN / "inis" / "PCSX2.ini").read_text("utf-8-sig")
    bios = re.search(r"(?m)^Bios = (.*)$", text)[1].strip()
    text = re.sub(r"(?m)^Bios = .*$", lambda _: f"Bios = {OWN / bios}", text, count=1)
    for key, value in SETTINGS.items():
        text, n = re.subn(rf"(?m)^{key} = .*$", lambda _: f"{key} = {value}", text)
        if not n:
            print(f"note: no setting {key}")
    ini.write_text(text, "utf-8")


def running():
    if not RUN.exists():
        return None
    pid = json.loads(RUN.read_text())["pid"]
    out = subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/FO", "CSV", "/NH"], capture_output=True, text=True, check=True).stdout
    return pid if "pcsx2" in out.lower() else None


def need():
    pid = running()
    if not pid:
        sys.exit("PCSX2 was not started by this tool, or it has closed")
    return pid


def windows(pid):
    tops, kids = [], []
    def top(h, _):
        p = wt.DWORD(); u.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid and u.IsWindowVisible(h):
            tops.append(h)
        return True
    u.EnumWindows(ENUM(top), 0)
    def area(h):
        r = wt.RECT(); u.GetWindowRect(h, ctypes.byref(r)); return (r.right - r.left) * (r.bottom - r.top)
    if not tops:
        sys.exit("PCSX2 has no window yet")
    main = max(tops, key=area)
    u.EnumChildWindows(main, ENUM(lambda h, _: kids.append(h) or True), 0)
    return main, max(kids, key=area) if kids else main


def post(h, vk, down):
    lp = 1 | u.MapVirtualKeyW(vk, 0) << 16 | (1 << 24 if 0x25 <= vk <= 0x28 else 0)
    u.PostMessageW(h, 0x100 if down else 0x101, vk, lp if down else lp | 0xC0000000)


def keys(script):
    _, h = windows(need())
    for step in script.split():
        names, _, secs = step.partition(":")
        if names != "wait":
            codes = [VK.get(n) or ord(n.upper()) for n in names.split("+")]
            for c in codes: post(h, c, True)
        try:
            time.sleep(float(secs or 0.1))
        finally:
            if names != "wait":
                for c in codes: post(h, c, False)
        time.sleep(0.05)


def shot(path):
    h, _ = windows(need())
    r = wt.RECT(); u.GetWindowRect(h, ctypes.byref(r)); w, t = r.right - r.left, r.bottom - r.top
    screen = u.GetDC(None); dc = g.CreateCompatibleDC(screen); bmp = g.CreateCompatibleBitmap(screen, w, t)
    old = g.SelectObject(dc, bmp); u.PrintWindow(h, dc, 2); g.SelectObject(dc, old)
    head = struct.pack("<IiiHHIIiiII", 40, w, -t, 1, 32, 0, 0, 0, 0, 0, 0)
    buf = ctypes.create_string_buffer(w * t * 4)
    g.GetDIBits(dc, bmp, 0, t, buf, ctypes.create_string_buffer(head, 44), 0)
    g.DeleteObject(bmp); g.DeleteDC(dc); u.ReleaseDC(None, screen)
    raw = buf.raw; rgb = bytearray(w * t * 3)
    rgb[0::3], rgb[1::3], rgb[2::3] = raw[2::4], raw[1::4], raw[0::4]
    rows = b"".join(b"\0" + rgb[y * w * 3:(y + 1) * w * 3] for y in range(t))
    chunk = lambda n, d: struct.pack(">I", len(d)) + n + d + struct.pack(">I", zlib.crc32(n + d))
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, t, 8, 2, 0, 0, 0))
                           + chunk(b"IDAT", zlib.compress(rows, 1)) + chunk(b"IEND", b""))


def pine(op, args=b""):
    port = json.loads(RUN.read_text()).get("port") if RUN.exists() else None
    if not port: sys.exit("PCSX2 was not started by this tool")
    with socket.create_connection(("127.0.0.1", port), 5) as s:
        s.settimeout(10); s.sendall(struct.pack("<IB", 5 + len(args), op) + args)
        data = b""
        while len(data) < 4 or len(data) < struct.unpack_from("<I", data)[0]:
            part = s.recv(4096)
            if not part: sys.exit("PINE closed the connection")
            data += part
    if data[4]: sys.exit("PINE refused the request")
    return data[5:]


def peek(address, count):
    """`count` words of memory in one request; asking for them one at a time takes a second under load."""
    more = b"".join(b"\2" + struct.pack("<I", address + 4 * i) for i in range(1, count))
    return struct.unpack(f"<{count}I", pine(2, struct.pack("<I", address) + more))


def start(image, *flags):
    if running(): sys.exit("already running; stop it first")
    SETTINGS.update(f.split("=", 1) for f in flags if "=" in f)
    port = free_port(ROOT.name)
    SETTINGS["PINESlot"] = str(port)
    profile()
    args = [str(EXE), "-datapath", str(PROFILE), "-batch", "-nofullscreen", "-logfile", str(PROFILE / "pcsx2.log")]
    args += ["-turbo"] if "--turbo" in flags else []
    args += (["-elf"] if image.lower().endswith(".elf") else ["--"]) + [str(Path(image).resolve())]
    si = subprocess.STARTUPINFO(); si.dwFlags = 1; si.wShowWindow = 4  # show without taking the focus
    p = subprocess.Popen(args, startupinfo=si, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=0x208)
    RUN.write_text(json.dumps({"pid": p.pid, "port": port})); print("started", p.pid)


def stop():
    pid = running()
    if pid:
        u.PostMessageW(windows(pid)[0], 0x10, 0, 0)
        for _ in range(25):
            time.sleep(0.2)
            if not running(): break
        else:
            subprocess.run(["taskkill", "/PID", str(pid), "/F"], capture_output=True, check=False)
    RUN.unlink(missing_ok=True); print("stopped")


def main(a):
    if not a: sys.exit(__doc__)
    c, rest = a[0], a[1:]
    if c == "start": start(*rest)
    elif c == "keys": keys(rest[0])
    elif c == "shot": shot(rest[0])
    elif c == "save": need(); pine(9, bytes([int(rest[0])]))
    elif c == "load": pine(10, bytes([int(rest[0])]))
    elif c in ("dump", "snap"):
        snaps = PROFILE / "PCSX2" / "snaps"; before = set(snaps.glob("*"))
        keys("F7:0.1 wait:1.5" if c == "dump" else "F8:0.1 wait:1")
        print(*sorted(str(p) for p in set(snaps.glob("*")) - before), sep="\n")
    elif c == "status": print("pid", need(), ["running", "paused", "shutdown"][struct.unpack("<I", pine(15))[0]])
    elif c == "stop": stop()
    else: sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
