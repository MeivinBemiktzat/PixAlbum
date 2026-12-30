"""Draws abstract test pictures. usage: test_pics.py <folder>"""
import random, sys, os
from PIL import Image, ImageDraw
random.seed(7); d = sys.argv[1]; os.makedirs(d + "/תת תיקייה", exist_ok=True); c = lambda: tuple(random.randrange(256) for _ in range(3))
for i in range(14):
    s = (1200, 800) if i % 3 else (800, 1200); m = Image.new("RGB", s, tuple(random.randrange(90, 255) for _ in range(3))); g = ImageDraw.Draw(m)
    for _ in range(160): x, y, w, h = random.randrange(s[0]), random.randrange(s[1]), random.randrange(20, 260), random.randrange(20, 260); g.ellipse((x, y, x + w, y + h), fill=c())
    n = ["jpg", "png", "webp"][i % 3 if i < 6 else 0]; m.save(f"{d}/{'תת תיקייה/' if i > 11 else ''}pic{i}.{n}", quality=88)
