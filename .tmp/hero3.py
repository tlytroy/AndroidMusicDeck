import ctypes, ctypes.wintypes as w, time
from PIL import Image, ImageDraw, ImageFilter, ImageGrab

try: ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass
u = ctypes.windll.user32
h = u.FindWindowW(None, 'AndroidMusicDeck')
SWP = 0x0001 | 0x0002 | 0x0010 | 0x0040          # NOSIZE|NOMOVE->忽略, NOACTIVATE|SHOWWINDOW
u.SetWindowPos(h, -1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040); time.sleep(0.4)
r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
x, y = r.left, r.top
# 轻轻挪 1px 再挪回，逼 DWM 重绘掉残留帧
for dx, dy in ((1, 1), (0, 0)):
    u.SetWindowPos(h, -1, x + dx, y + dy, 0, 0, SWP); time.sleep(0.35)
u.InvalidateRect(h, None, True); time.sleep(0.8)

r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
card = ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom), all_screens=True).convert('RGBA')
W, H = card.size
R = 30
mask = Image.new('L', (W, H), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, W - 1, H - 1], radius=R, fill=255)
card.putalpha(mask.filter(ImageFilter.GaussianBlur(1.0)))

CW, CH = W + 200, H + 160
bg = Image.new('RGB', (CW, CH)); px = bg.load()
for yy in range(CH):
    t = yy / CH
    c = tuple(int((22, 20, 32)[i] + ((9, 8, 14)[i] - (22, 20, 32)[i]) * t) for i in range(3))
    for xx in range(CW): px[xx, yy] = c
glow = Image.new('RGBA', (CW, CH), (0, 0, 0, 0)); gd = ImageDraw.Draw(glow)
gd.ellipse([CW*0.10, CH*0.55, CW*0.62, CH*1.25], fill=(255, 60, 120, 46))
gd.ellipse([CW*0.42, -CH*0.35, CW*1.05, CH*0.55], fill=(90, 90, 255, 40))
bg = Image.alpha_composite(bg.convert('RGBA'), glow.filter(ImageFilter.GaussianBlur(70)))
sh = Image.new('RGBA', (CW, CH), (0, 0, 0, 0)); ox, oy = (CW-W)//2, (CH-H)//2
ImageDraw.Draw(sh).rounded_rectangle([ox, oy+10, ox+W, oy+H+10], radius=R, fill=(0, 0, 0, 190))
out = Image.alpha_composite(bg, sh.filter(ImageFilter.GaussianBlur(22)))
out.paste(card, (ox, oy), card)
out.convert('RGB').save('screenshots/hero.png')
Image.alpha_composite(Image.new('RGBA', (W, H), (11, 10, 18, 255)), card).convert('RGB').save('screenshots/live.png')
print('ok', out.size)
