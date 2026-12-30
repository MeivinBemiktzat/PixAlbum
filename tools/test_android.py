"""Drives the installed APK in an emulator like a user: folder, album, editor, export, local AI. Screenshots go to check/."""
import html, subprocess as sp, sys, time, re, glob, os
API = int(sys.argv[1]); P = "io.github.meivinbemiktzat.pixalbum"; n = 0; bad = []
def sh(*a, t=120): return sp.run(["adb", "shell", *a], capture_output=True, text=True, timeout=t).stdout
def shot(name):
    global n; n += 1; open(f"check/{n:02}-{name}.png", "wb").write(sp.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, timeout=60).stdout)
def front(): return P in "".join(l for l in sh("dumpsys", "activity", "activities").splitlines() if "ResumedActivity" in l)
def dump():
    sh("uiautomator", "dump", "/sdcard/ui.xml"); x = sh("cat", "/sdcard/ui.xml"); out = []
    for m in re.finditer(r"<node [^>]*>", x):
        g = lambda k: (re.search(k + r'="([^"]*)"', m[0]) or [0, ""])[1]; g2 = lambda k: re.sub("[\u2066-\u2069\u200e\u200f\u202a-\u202e]", "", html.unescape(g(k))).replace("\u201c", '"').replace("\u201d", '"'); b = list(map(int, re.findall(r"\d+", g("bounds"))))
        if len(b) == 4: out.append((g2("text"), g2("content-desc"), g("enabled") == "true", (b[0] + b[2]) // 2, (b[1] + b[3]) // 2))
    return out
def tap(x, y):
    x, y = int(x), int(y)
    if API < 26: # "input tap" is not taken for a finger by the old file picker
        for b in (1, 0): sp.run(["adb", "emu", "event", "mouse", str(x), str(y), "0", str(b)], capture_output=True, timeout=20); time.sleep(.09)
    else: sh("input", "tap", str(x), str(y))
    time.sleep(1.5)
def find(*names):
    d = dump()
    for want in names:
        for t, c, en, x, y in d:
            if en and (t.strip().lower() == want.lower() or c.strip().lower() == want.lower()): return x, y
def click(*names):
    f = find(*names); print("  look for", names, "->", f, flush=True)
    if f: tap(*f)
    return bool(f)
def check(ok, what): print(("ok   " if ok else "FAIL ") + what, flush=True); ok or bad.append(what)

for a in sorted(glob.glob("dist/*.apk")): print(sp.run(["adb", "install", "-r", a], capture_output=True, text=True).stdout.strip())
sh("mkdir", "-p", "/sdcard/DCIM/Family"); [sp.run(["adb", "push", f, "/sdcard/DCIM/Family/"], capture_output=True) for f in glob.glob("pics/pic*")]; sp.run(["adb", "push", "m.gguf", "/sdcard/Download/m.gguf"], capture_output=True)
if API < 30: [sh("am", "broadcast", "-a", "android.intent.action.MEDIA_SCANNER_SCAN_FILE", "-d", "file:///sdcard/DCIM/Family/" + os.path.basename(f)) for f in glob.glob("pics/pic*")]
else: sh("content", "call", "--method", "scan_volume", "--uri", "content://media", "--arg", "external_primary")
sh("settings", "put", "system", "screen_off_timeout", "1800000"); W, H = map(int, re.findall(r"(\d+)x(\d+)", sh("wm", "size"))[-1]); D = int(re.findall(r"\d+", sh("wm", "density"))[-1]) / 160; K = max(min(D, W / 400), W / 760)
print("screen", W, H, "density", D); print(sh("am", "start", "-W", "-n", f"{P}/.PixActivity").strip()); time.sleep(14)
for _ in range(3):
    if front(): break
    click("Wait", "OK", "Close app"); time.sleep(5)
shot("home"); check(front(), "the program opens")
w = sh("dumpsys", "window"); m = re.search(r"mStable=\[\d+,(\d+)\]\[\d+,(\d+)\]", w) if API < 30 else None; top, bot = (int(m[1]), int(m[2])) if m else (int(24 * D), int(H - 48 * D)) if API < 30 else (0, H)
if API >= 30:
    f = [list(map(int, x)) for x in re.findall(r"navigationBars[^\n]*?frame=\[(\d+),(\d+)\]\[(\d+),(\d+)\]", w)]; f = [x for x in f if x[3] == H and x[1] > H * 0.8]; bot = f[0][1] if f else H
    f = [list(map(int, x)) for x in re.findall(r"statusBars[^\n]*?frame=\[(\d+),(\d+)\]\[(\d+),(\d+)\]", w)]; f = [x for x in f if x[1] == 0 and 0 < x[3] < H * 0.1]; top = f[0][3] if f else 0
print("content from", top, "to", bot, "scale", K); U = W / K; VH = (bot - top) / K
def at(x, y, up=False): tap(x * K, (bot - y * K) if up else (top + y * K))
def nav(k): at(U - U / 7 * (k + 0.5), 31, True); time.sleep(1.5)

print("-- choose a folder"); at(U - 100, 14 + 224 - 44); time.sleep(4); sh("input", "text", "Family"); time.sleep(2); shot("name"); sh("input", "keyevent", "BACK"); time.sleep(2); at(U / 2 + 75, VH / 2 + 86); time.sleep(4); shot("folder-ask"); check(not front(), "the system asks for pictures")
model = sh("getprop", "ro.product.model").strip(); inside = shown = False
for k in range(16):
    if front() and k > 1: break
    if click("Allow all", "While using the app") or (find("Photos and media") is None and click("Allow", "ALLOW")): time.sleep(2); continue
    if inside and click("Use this folder", "USE THIS FOLDER", "Select", "SELECT", "Allow access to \"Family\""): time.sleep(2); continue
    if inside and API == 29 and not front(): tap(W / 2, bot - 20 * D); time.sleep(2); continue # this button is missing from the list of elements
    if not inside and click("Family"): inside = True; continue
    if not inside and click("DCIM"): continue
    if k in (3, 9): shot("picker"); print([d[:2] for d in dump() if d[0] or d[1]])
    if click(model, "Internal storage", "SDCARD"): continue
    if not shown and click("More options"):
        shown = click("Show internal storage", "Show SD card", "Show advanced devices")
        if not shown: shot("menu"); print([d[:2] for d in dump()]); front() or sh("input", "keyevent", "BACK"); shown = True
        continue
    if click("Show roots", "Open navigation drawer"): continue
    time.sleep(2)
time.sleep(16); shot("photos"); open("check/surfaces.txt", "w").write(sh("dumpsys", "SurfaceFlinger")); open("check/windows.txt", "w").write(sh("dumpsys", "window", "-a")); check(front(), "back from the folder picker")
print("-- album"); nav(2); shot("people"); nav(3); shot("create"); at(U / 2, 62 + 35, True); time.sleep(14); shot("editor"); check(front(), "album built")
at(U / 2, VH * 0.4); shot("selected"); at(U - U / 8 * 2.5, 62 + 26, True); time.sleep(2); shot("backgrounds")
print("-- export"); nav(5); sh("input", "swipe", str(W // 2), str(int(H * 0.7)), str(W // 2), str(int(H * 0.15)), "300"); time.sleep(2); sh("input", "swipe", str(W // 2), str(int(H * 0.7)), str(W // 2), str(int(H * 0.15)), "300"); time.sleep(2); shot("export")
from PIL import Image
im = Image.open(sorted(glob.glob("check/*-export.png"))[0]).convert("RGB"); g = [y for y in range(top, int(bot - 62 * K), 4) if (lambda c: c[0] > 165 and c[0] > c[1] + 25 > c[2] + 65)(im.getpixel((int(W * 0.25), y)))]; print("gold rows", len(g))
if g: tap(W / 2, sum(g) / len(g))
time.sleep(4); shot("save-ask"); click("Save", "SAVE"); [time.sleep(5) for _ in range(20) if not any(int(x) > 100000 for x in re.findall(r"\s(\d+)\s\d{4}-\d\d-\d\d", sh("ls", "-l", "/sdcard/DCIM/Family/*.pdf", "/sdcard/Download/*.pdf")))]; time.sleep(3); shot("exported"); pdf = [l for l in sh("find", "/sdcard/", "-name", "*.pdf").split("\n") if l.strip()]; print(pdf); size = int((re.findall(r"\d+", sh("stat", "-c", "%s", f"'{pdf[0].strip()}'")) or [0])[0]) if pdf else 0; check(size > 100000, f"PDF saved, {size} bytes")
if pdf: sp.run(["adb", "pull", pdf[0].strip(), "check/album.pdf"], capture_output=True)
print("-- typing"); nav(3); at(U / 2, 88 + 6 + 106); time.sleep(3); sh("input", "text", "family"); time.sleep(2); shot("keyboard"); sh("input", "keyevent", "BACK"); time.sleep(2); shot("keyboard-closed"); check(front(), "back closes only the keyboard")
print("-- local AI"); nav(6); at(U * 0.27, 86 + 85); time.sleep(2); shot("settings"); at(14 + 18 + 73, 98 + 128 + 18 + 34); time.sleep(4); shot("model-ask")
went = False
for k in range(14):
    if front() and k > 0: break
    if click("m.gguf"): continue
    if not went and click(model, "Internal storage"): went = True; time.sleep(1); continue
    if went and click("Download"): continue
    if went and k > 9 and click("Downloads"): continue
    if not went and click("Show roots"): continue
    if k == 6: shot("model-picker")
    if went: sh("input", "swipe", str(W // 2), str(int(H * 0.7)), str(W // 2), str(int(H * 0.3)), "300")
    time.sleep(2)
time.sleep(45); shot("model"); print(sh("ps", "-A") if API > 25 else sh("ps")) if False else None
check("llama-server" in (sh("ps", "-A") if API > 25 else sh("ps")), "the local AI engine runs")
sh("am", "start", "-W", "-a", "android.intent.action.MAIN", "-c", "android.intent.category.HOME"); time.sleep(3); sh("am", "start", "-W", "-n", f"{P}/.PixActivity"); time.sleep(6); shot("resumed"); from PIL import ImageStat; check(max(Image.open(sorted(glob.glob("check/*-photos.png"))[0]).convert("L").crop((0, int(H * .1), W, int(H * .9))).getdata()) > 245, "nothing dims the window"); check(sum(ImageStat.Stat(Image.open(sorted(glob.glob("check/*-resumed.png"))[0]).convert("L")).mean) > 40, "the picture is drawn again"); check(front(), "returns from the background")
log = sh("logcat", "-d", "-b", "crash"); check(P not in log, "no crashes"); print(log[-3000:] if P in log else "")
print("failed:", bad) if bad else print("all checks passed"); sys.exit(bool(bad))
