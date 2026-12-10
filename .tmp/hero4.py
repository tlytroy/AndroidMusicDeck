import ctypes, ctypes.wintypes as w, time, subprocess, os
from PIL import Image, ImageDraw, ImageFilter, ImageGrab

try: ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass
os.system('taskkill /F /IM androidmusicdeck.exe >nul 2>&1')
time.sleep(1)
subprocess.Popen([r'target\x86_64-pc-windows-gnu\debug\androidmusicdeck.exe'],
                 creationflags=0x00000008, stdout=open('.tmp-run.log','w'), stderr=subprocess.STDOUT)
time.sleep(8)

u = ctypes.windll.user32
hwnds = []
EnumProc = ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)
def cb(h, l):
    n = ctypes.create_unicode_buffer(512); u.GetWindowTextW(h, n, 512)
    if n.value.strip() == 'AndroidMusicDeck': hwnds.append(h)
    return True
u.EnumWindows(EnumProc(cb), 0)
print('实例窗口数:', len(hwnds))
h = hwnds[0]
u.SetWindowPos(h, -1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040); time.sleep(0.5)
r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r)); x, y = r.left, r.top
for dx, dy in ((1, 0), (0, 0)):
    u.SetWindowPos(h, -1, x+dx, y+dy, 0, 0, 0x0001 | 0x0002 | 0x0010 | 0x0040); time.sleep(0.4)
time.sleep(1.0)

r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
card = ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom), all_screens=True).convert('RGBA')
W, H = card.size
R = 30
mask = Image.new('L', (W, H), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, W-1, H-1], radius=R, fill=255)
card.putalpha(mask.filter(ImageFilter.GaussianBlur(1.0)))

CW, CH = W+200, H+160
bg = Image.new('RGB', (CW, CH)); px = bg.load()
for yy in range(CH):
    t = yy/CH
    c = tuple(int(a + (b-a)*t) for a, b in zip((22, 20, 32), (9, 8, 14)))
    for xx in range(CW): px[xx, yy] = c
glow = Image.new('RGBA', (CW, CH), (0, 0, 0, 0)); gd = ImageDraw.Draw(glow)
gd.ellipse([CW*0.10, CH*0.55, CW*0.62, CH*1.30], fill=(255, 60, 120, 52))
gd.ellipse([CW*0.45, -CH*0.40, CW*1.05, CH*0.60], fill=(96, 96, 255, 42))
bg = Image.alpha_composite(bg.convert('RGBA'), glow.filter(ImageFilter.GaussianBlur(72)))
ox, oy = (CW-W)//2, (CH-H)//2
sh = Image.new('RGBA', (CW, CH), (0, 0, 0, 0))
ImageDraw.Draw(sh).rounded_rectangle([ox, oy+12, ox+W, oy+H+12], radius=R, fill=(0, 0, 0, 200))
out = Image.alpha_composite(bg, sh.filter(ImageFilter.GaussianBlur(24)))
out.paste(card, (ox, oy), card)
out.convert('RGB').save('screenshots/hero.png')
Image.alpha_composite(Image.new('RGBA', (W, H), (11, 10, 18, 255)), card).convert('RGB').save('screenshots/live.png')
print('ok', out.size, 'card', (W, H))
