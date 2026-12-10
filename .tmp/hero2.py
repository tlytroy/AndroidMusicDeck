import ctypes, ctypes.wintypes as w
from PIL import Image, ImageDraw, ImageFilter, ImageGrab

try: ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception: pass
u = ctypes.windll.user32
h = u.FindWindowW(None, 'AndroidMusicDeck')
u.SetWindowPos(h, -1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0040)   # topmost, no move/resize
import time; time.sleep(0.6)
r = w.RECT(); u.GetWindowRect(h, ctypes.byref(r))
card = ImageGrab.grab(bbox=(r.left, r.top, r.right, r.bottom), all_screens=True).convert('RGBA')
W, H = card.size

# 圆角遮罩（把截图里卡片外那圈桌面背景抠掉）
R = 30
mask = Image.new('L', (W, H), 0)
d = ImageDraw.Draw(mask)
d.rounded_rectangle([0, 0, W - 1, H - 1], radius=R, fill=255)
mask = mask.filter(ImageFilter.GaussianBlur(1.2))
card.putalpha(mask)

# 画布：深色渐变 + 一点光晕
CW, CH = W + 200, H + 160
bg = Image.new('RGB', (CW, CH))
px = bg.load()
for y in range(CH):
    t = y / CH
    top = (22, 20, 32)
    bot = (9, 8, 14)
    c = tuple(int(top[i] + (bot[i] - top[i]) * t) for i in range(3))
    for x in range(CW):
        px[x, y] = c

glow = Image.new('RGBA', (CW, CH), (0, 0, 0, 0))
gd = ImageDraw.Draw(glow)
gd.ellipse([CW * 0.10, CH * 0.55, CW * 0.62, CH * 1.25], fill=(255, 60, 120, 46))
gd.ellipse([CW * 0.42, -CH * 0.35, CW * 1.05, CH * 0.55], fill=(90, 90, 255, 40))
glow = glow.filter(ImageFilter.GaussianBlur(70))
bg = Image.alpha_composite(bg.convert('RGBA'), glow)

# 卡片投影
sh = Image.new('RGBA', (CW, CH), (0, 0, 0, 0))
sd = ImageDraw.Draw(sh)
ox, oy = (CW - W) // 2, (CH - H) // 2
sd.rounded_rectangle([ox, oy + 10, ox + W, oy + H + 10], radius=R, fill=(0, 0, 0, 190))
sh = sh.filter(ImageFilter.GaussianBlur(22))
out = Image.alpha_composite(bg, sh)
out.paste(card, (ox, oy), card)
out.convert('RGB').save('screenshots/hero.png')

# README 里的小图（紧凑版）
tight = Image.alpha_composite(Image.new('RGBA', (W, H), (11, 10, 18, 255)), card)
tight.convert('RGB').save('screenshots/live.png')
print('hero', out.size, '| card', (W, H))
