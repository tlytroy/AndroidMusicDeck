from PIL import Image, ImageDraw, ImageFilter

src = Image.open('screenshots/live.png').convert('RGB')
W, H = src.size
px = src.load()
def lum(x, y):
    r, g, b = px[x, y]; return 0.299*r + 0.587*g + 0.114*b
# 找卡片真实边界（窗口里有几像素黑边）
xs = [x for x in range(W) if max(lum(x, y) for y in range(0, H, 4)) > 22]
ys = [y for y in range(H) if max(lum(x, y) for x in range(0, W, 4)) > 22]
l, r, t, b = min(xs), max(xs)+1, min(ys), max(ys)+1
print('crop', (l, t, r, b), 'of', (W, H))
card = src.crop((l, t, r, b)).convert('RGBA')
w, h = card.size
R = 42
mask = Image.new('L', (w, h), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, w-1, h-1], radius=R, fill=255)
card.putalpha(mask.filter(ImageFilter.GaussianBlur(1.2)))

CW, CH = w+220, h+180
bg = Image.new('RGB', (CW, CH)); p = bg.load()
for y in range(CH):
    k = y/CH
    c = tuple(int(a+(bb-a)*k) for a, bb in zip((24, 22, 36), (8, 7, 12)))
    for x in range(CW): p[x, y] = c
glow = Image.new('RGBA', (CW, CH), (0, 0, 0, 0)); gd = ImageDraw.Draw(glow)
gd.ellipse([CW*0.08, CH*0.55, CW*0.60, CH*1.35], fill=(255, 62, 120, 52))
gd.ellipse([CW*0.48, -CH*0.45, CW*1.05, CH*0.62], fill=(104, 104, 255, 40))
bg = Image.alpha_composite(bg.convert('RGBA'), glow.filter(ImageFilter.GaussianBlur(78)))

ox, oy = (CW-w)//2, (CH-h)//2
sh = Image.new('RGBA', (CW, CH), (0, 0, 0, 0))
ImageDraw.Draw(sh).rounded_rectangle([ox, oy+6, ox+w, oy+h+10], radius=R, fill=(0, 0, 0, 150))
out = Image.alpha_composite(bg, sh.filter(ImageFilter.GaussianBlur(26)))
out.paste(card, (ox, oy), card)
out.convert('RGB').save('screenshots/hero.png')
print('hero', out.size)
