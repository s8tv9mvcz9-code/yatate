import subprocess, sys, time, unicodedata, io, re
from PIL import Image
apk, out = sys.argv[1], sys.argv[2]
def adb(*a): return subprocess.run(["adb", *a], capture_output=True)
def sh(c): return adb("shell", c).stdout.decode(errors="replace")
print(adb("install", "-r", apk).stdout)
sh("settings put secure show_ime_with_hard_keyboard 1"); ID = "jp.yatate.ime/.YatateInputMethodService"
print(sh("ime enable " + ID), sh("ime set " + ID), sh("wm size"))
def cap(): return Image.open(io.BytesIO(adb("exec-out", "screencap", "-p").stdout)).convert("RGB")
def open_field():
    sh("am force-stop com.android.settings; am force-stop com.google.android.settings.intelligence; am force-stop com.android.contacts; input keyevent HOME"); time.sleep(1)
    sh("am start -a android.intent.action.INSERT -t vnd.android.cursor.dir/contact"); time.sleep(5)
    sh("uiautomator dump /sdcard/d.xml"); x = sh("cat /sdcard/d.xml")
    es = re.findall(r'class="android.widget.EditText"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', x); print("edit", es[:3])
    if es: a = list(map(int, es[0])); sh(f"input tap {(a[0]+a[2])//2} {(a[1]+a[3])//2}"); time.sleep(3)
open_field(); im = cap(); im.save(f"{out}/android-debug.png"); W, H = im.size
f = re.findall(r"Window #\d+ Window\{[^}]*InputMethod\}.*?(?=Window #\d+ Window\{|\Z)", sh("dumpsys window windows"), re.S)
print(f[0][:2500] if f else "no ime window")
P = (247, 244, 236); top = next((y for y in range(H) if im.getpixel((2, y)) == P and im.getpixel((2, min(y + 60, H - 1))) == P), None)
bot = max((y for y in range(H) if im.getpixel((2, y)) == P), default=None); print("kb", top, bot, W, H)
if top is None: sys.exit("鍵盤が出ない")
h = bot - top + 1; barH, funcH = h * .16, h * .14; keyH = (h - barH - funcH) / 5; fnW = W * .15; colW = (W - fnW) / 2
R = [("あいうえお", 1, 0), ("かきくけこ", 1, 1), ("さしすせそ", 1, 2), ("たちつてと", 1, 3), ("なにぬねの", 1, 4), ("はひふへほ", 0, 0), ("まみむめも", 0, 1), ("や　ゆ　よ", 0, 2), ("らりるれろ", 0, 3), ("わゐ　ゑを", 0, 4)]
def typ(t):
    for ch in t:
        d = unicodedata.normalize("NFD", ch)
        for ks, c, r in R:
            if d[0] in ks:
                n = ks.index(d[0]); x = fnW + colW * (c + .4); y = top + barH + keyH * (r + .5)
                x2 = x + (colW * .4 if len(d) > 1 else 0); y2 = y + n * keyH * .9
                sh(f"input swipe {int(x)} {int(y)} {int(x2)} {int(min(y2, H-3))} 220"); break
    time.sleep(.6)
def fn(i): sh(f"input tap {int(W/5*(i+.5))} {int(top+h-funcH/2)}"); time.sleep(.6)
for name, a, b in [("haru", "はるかぜにちるはな", ""), ("aki", "かなしきなみだ", "かむ"), ("yamabuki", "うれしきなつ", "わ"), ("muji", "くわいぎ", "あす")]:
    open_field(); typ(a); fn(1); fn(4)
    if b: typ(b)
    cap().save(f"{out}/android-{name}.png")
