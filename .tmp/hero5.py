from PIL import Image, ImageDraw, ImageFilter

card = Image.open('screenshots/live.png').convert('RGBA')
W, H = card.size
R = 30
mask = Image.new('L', (W, H), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, W-1, H-1], radius=R, fill=255)
card.putalpha(mask.filter(ImageFilter.GaussianBlur(1.0)))

CW, CH = W+220, H+180
bg = Image.new('RGB', (CW, CH)); px = bg.load()
for y in range(CH):
    t = y/CH
    c = tuple(int(a+(b-a)*t) for a, b in zip((24, 22, 36), (8, 7, 12)))
    for x in range(CW): px[x, y] = c
glow = Image.new('RGBA', (CW, CH), (0, 0, 0, 0)); gd = ImageDraw.Draw(glow)
gd.ellipse([CW*0.08, CH*0.55, CW*0.60, CH*1.35], fill=(255, 62, 120, 50))
gd.ellipse([CW*0.48, -CH*0.45, CW*1.05, CH*0.62], fill=(104, 104, 255, 38))
bg = Image.alpha_composite(bg.convert('RGBA'), glow.filter(ImageFilter.GaussianBlur(76)))

ox, oy = (CW-W)//2, (CH-H)//2 - 4
sh = Image.new('RGBA', (CW, CH), (0, 0, 0, 0))
ImageDraw.Draw(sh).rounded_rectangle([ox-2, oy+4, ox+W+2, oy+H+8], radius=R+4, fill=(0, 0, 0, 165))
out = Image.alpha_composite(bg, sh.filter(ImageFilter.GaussianBlur(30)))
out.paste(card, (ox, oy), card)
out.convert('RGB').save('screenshots/hero.png')
print('hero', out.size)
