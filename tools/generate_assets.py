#!/usr/bin/env python3
"""Procedural art generator for VELEHO 3.0.

Everything in assets/generated/ is produced by this script: the board, card
faces/back, and the four wizard portraits.  It only depends on Pillow + numpy.

Usage:
    python3 tools/generate_assets.py [--only board|cards|portraits]
"""
from __future__ import annotations

import argparse
import math
import os
import random
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "generated")
FONTS = os.path.join(ROOT, "assets", "fonts")

# Supersampling factor: every canvas is authored in design pixels and rendered
# at S x resolution before being downsampled with Lanczos.
S = 2

# ----------------------------------------------------------------------------
# Palette
# ----------------------------------------------------------------------------
NAVY_DEEP = (6, 12, 22)
NAVY = (12, 25, 43)
GOLD = (207, 166, 79)
GOLD_LIGHT = (246, 219, 148)
GOLD_DARK = (118, 82, 32)
PARCHMENT = (226, 190, 128)
INK = (54, 34, 19)
INK_SOFT = (92, 60, 33)
CRIMSON = (139, 28, 34)
SUIT_COLORS = {
    "spades": (30, 38, 58),
    "hearts": (148, 28, 36),
    "diamonds": (170, 62, 32),
    "clubs": (28, 54, 46),
    "joker": (72, 38, 104),
}
SUIT_ACCENTS = {
    "spades": (86, 120, 178),
    "hearts": (232, 178, 92),
    "diamonds": (242, 190, 96),
    "clubs": (196, 160, 82),
    "joker": (230, 176, 78),
}


def rgb(c, a=255):
    return (int(c[0]), int(c[1]), int(c[2]), int(a))


def clamp(v, lo=0, hi=255):
    return max(lo, min(hi, int(v)))


def mix(c1, c2, t):
    return tuple(clamp(c1[i] * (1 - t) + c2[i] * t) for i in range(3))


def font(name, size, weight=None):
    path = os.path.join(FONTS, name)
    f = ImageFont.truetype(path, max(1, int(round(size * S))))
    if weight is not None:
        try:
            f.set_variation_by_axes([weight])
        except Exception:
            pass
    return f


# ----------------------------------------------------------------------------
# Canvas: coordinates are given in design pixels, rendered at S x.
# ----------------------------------------------------------------------------
class Canvas:
    def __init__(self, w, h, bg=(0, 0, 0, 0)):
        self.w, self.h = w, h
        self.img = Image.new("RGBA", (w * S, h * S), rgb(bg) if len(bg) == 3 else bg)
        self.d = ImageDraw.Draw(self.img, "RGBA")

    def _p(self, pts):
        return [(x * S, y * S) for x, y in pts]

    def line(self, pts, fill, width=1.0, joint="curve"):
        self.d.line(self._p(pts), fill=fill, width=max(1, int(round(width * S))), joint=joint)

    def polygon(self, pts, fill=None, outline=None, width=1.0):
        self.d.polygon(self._p(pts), fill=fill)
        if outline is not None:
            self.line(list(pts) + [pts[0]], outline, width)

    def rect(self, box, fill=None, outline=None, width=1.0, radius=0):
        x0, y0, x1, y1 = [v * S for v in box]
        box = (x0, y0, x1, y1)
        w = max(1, int(round(width * S)))
        if radius > 0:
            self.d.rounded_rectangle(box, radius=radius * S, fill=fill, outline=outline, width=w)
        else:
            self.d.rectangle(box, fill=fill, outline=outline, width=w)

    def ellipse(self, box, fill=None, outline=None, width=1.0):
        box = [v * S for v in box]
        w = max(1, int(round(width * S)))
        self.d.ellipse(box, fill=fill, outline=outline, width=w)

    def circle(self, cx, cy, r, fill=None, outline=None, width=1.0):
        self.ellipse((cx - r, cy - r, cx + r, cy + r), fill=fill, outline=outline, width=width)

    def arc(self, box, start, end, fill, width=1.0):
        box = [v * S for v in box]
        w = max(1, int(round(width * S)))
        self.d.arc(box, start, end, fill=fill, width=w)

    def text(self, xy, text, fnt, fill, anchor="la", stroke=0, stroke_fill=None):
        self.d.text((xy[0] * S, xy[1] * S), text, font=fnt, fill=fill, anchor=anchor,
                    stroke_width=max(0, int(round(stroke * S))), stroke_fill=stroke_fill)

    def paste(self, other, x=0, y=0):
        self.img.alpha_composite(other.img, (int(x * S), int(y * S)))
        # Image.alpha_composite can replace the underlying image buffer, which
        # would leave self.d drawing onto a stale image. Refresh it.
        self.d = ImageDraw.Draw(self.img, "RGBA")

    def blur(self, radius):
        out = Canvas(self.w, self.h)
        out.img = self.img.filter(ImageFilter.GaussianBlur(radius * S))
        out.d = ImageDraw.Draw(out.img, "RGBA")
        return out

    def finish(self, out_w=None, out_h=None):
        out_w = out_w or self.w
        out_h = out_h or self.h
        return self.img.resize((out_w, out_h), Image.Resampling.LANCZOS)


# ----------------------------------------------------------------------------
# Suit glyphs (vector shapes, size = full height in design pixels)
# ----------------------------------------------------------------------------
def suit_points(suit, cx, cy, size, rot=0.0):
    """Return a list of polygons (in design px) forming a suit symbol."""
    s = size / 2.0
    cr, sr = math.cos(rot), math.sin(rot)

    def tr(pts):
        res = []
        for x, y in pts:
            x, y = x * s, y * s
            res.append((cx + x * cr - y * sr, cy + x * sr + y * cr))
        return res

    if suit in ("diamond", "diamonds"):
        return [tr([(0, -1.0), (0.72, 0), (0, 1.0), (-0.72, 0)])]
    if suit in ("heart", "hearts"):
        pts = []
        for i in range(48):
            t = 2 * math.pi * i / 48
            x = 16 * math.sin(t) ** 3
            y = -(13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t))
            pts.append((x / 16.5, y / 16.5))
        return [tr(pts)]
    if suit in ("spade", "spades"):
        pts = []
        # upside-down heart for the body
        for i in range(48):
            t = 2 * math.pi * i / 48
            x = 16 * math.sin(t) ** 3
            y = -(13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t))
            pts.append((x / 16.5, -y / 17.5 - 0.08))
        stem = [tr([(0, 0.12), (0.36, 0.92), (0.0, 0.80), (-0.36, 0.92)])]
        return [tr(pts), stem[0]]
    if suit in ("club", "clubs"):
        polys = []
        polys.append(tr([(0, -0.95), (0.34, -0.55), (0.34, -0.18), (-0.34, -0.18), (-0.34, -0.55)]))
        circle_pts = lambda ox, oy, r: tr([(ox + r * math.cos(2 * math.pi * i / 24), oy + r * math.sin(2 * math.pi * i / 24)) for i in range(25)])
        polys.append(circle_pts(0, -0.40, 0.43))
        polys.append(circle_pts(-0.47, 0.22, 0.43))
        polys.append(circle_pts(0.47, 0.22, 0.43))
        polys.append(tr([(0, 0.05), (0.40, 0.96), (0.0, 0.82), (-0.40, 0.96)]))
        return polys
    return []


def draw_suit(canvas, suit, cx, cy, size, fill, outline=None, rot=0.0, hi=None):
    polys = suit_points(suit, cx, cy, size, rot)
    for p in polys:
        canvas.polygon(p, fill=fill, outline=outline, width=max(0.8, size * 0.012))
    if hi is not None:
        # tiny specular crescent on upper-left
        canvas.ellipse((cx - size * 0.28, cy - size * 0.35, cx - size * 0.15, cy - size * 0.22), fill=hi)


# ----------------------------------------------------------------------------
# Textures & gradients
# ----------------------------------------------------------------------------
def noise_layer(w, h, seed, scales=((2, 22), (6, 10), (18, 5), (48, 2)), mono=True):
    """Multi-octave value noise as float array in [-1, 1]."""
    import numpy as np
    rng = np.random.default_rng(seed)
    acc = np.zeros((h, w), dtype=np.float32)
    total = 0.0
    for sigma, weight in scales:
        arr = (rng.random((h, w)) * 255).astype(np.uint8)
        im = Image.fromarray(arr, "L").filter(ImageFilter.GaussianBlur(sigma))
        a = np.asarray(im, dtype=np.float32) / 255.0
        a = (a - a.mean()) / (a.std() + 1e-5)
        acc += a * weight
        total += weight
    acc /= total
    return acc


def radial_gradient_array(w, h, cx, cy, rx, ry):
    import numpy as np
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    d = np.sqrt(((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2)
    return np.clip(1.0 - d, 0.0, 1.0)


def hex_to_rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


# ----------------------------------------------------------------------------
# Ornaments
# ----------------------------------------------------------------------------
def four_point_star(cx, cy, r, inner=0.28):
    pts = []
    for i in range(8):
        ang = -math.pi / 2 + i * math.pi / 4
        rr = r if i % 2 == 0 else r * inner
        pts.append((cx + rr * math.cos(ang), cy + rr * math.sin(ang)))
    return pts


def draw_sparkle(c, x, y, r, color, glow=None):
    if glow:
        g = Canvas(c.w, c.h)
        g.circle(x, y, r * 2.4, fill=rgb(glow, 90))
        c.paste(g.blur(r * 1.4))
    c.polygon(four_point_star(x, y, r), fill=color)


def scroll_corner(c, x, y, sx, sy, color, size=58, width=2.4):
    """A curling filigree corner anchored at (x,y), mirrored by sx, sy."""
    def P(a, b):
        return (x + sx * a, y + sy * b)
    # main L bracket
    c.line([P(0, size * 0.95), P(0, 10), P(10, 0), P(size * 0.95, 0)], color, width)
    # inner curl
    pts = []
    for i in range(23):
        t = i / 22
        ang = math.pi * (0.5 + t * 1.45)
        r = 28 * (1 - 0.55 * t)
        pts.append(P(18 + 10 * t + r * math.cos(ang), 18 + r * math.sin(ang) * 0.9 + 6 * t))
    c.line(pts, color, width * 0.8)
    # leaf flourishes
    for k, (ox, oy, r) in enumerate([(size * 0.95, 0, 5.2), (0, size * 0.95, 5.2), (0.5, 0.5, 0)]):
        if r:
            c.circle(x + sx * ox, y + sy * oy, r, fill=color)
    # secondary swirl near diagonal
    pts = []
    for i in range(22):
        t = i / 21
        ang = math.pi * (0.1 + 1.9 * t)
        r = 17 * (1 - 0.5 * t)
        pts.append(P(34 + r * math.cos(ang), 34 + r * math.sin(ang)))
    c.line(pts, color, width * 0.65)
    c.circle(x + sx * 55, y + sy * 9, 2.3, fill=color)
    c.circle(x + sx * 9, y + sy * 55, 2.3, fill=color)


def diamond(c, x, y, r, fill, outline=None):
    c.polygon([(x, y - r), (x + r, y), (x, y + r), (x - r, y)], fill=fill, outline=outline, width=1.2)


# ----------------------------------------------------------------------------
# BOARD BACKGROUND
# ----------------------------------------------------------------------------
def make_board(path):
    import numpy as np
    W, H = 1600, 1000
    rng = random.Random(23122026)

    # ---- dark starfield base ----
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    vig = np.sqrt(((xx - W / 2) / (W * 0.62)) ** 2 + ((yy - H / 2) / (H * 0.62)) ** 2)
    vig = np.clip(vig, 0, 1)
    base = np.zeros((H, W, 3), dtype=np.float32)
    deep = np.array([5, 10, 19], dtype=np.float32)
    blue = np.array([17, 36, 61], dtype=np.float32)
    warm = np.array([30, 28, 38], dtype=np.float32)
    t = np.clip(vig ** 1.4, 0, 1)
    base = blue[None, None, :] * (1 - t[..., None]) + deep[None, None, :] * t[..., None]
    glow = radial_gradient_array(W, H, W * 0.5, H * 0.1, W * 0.5, H * 0.4) * 0.25
    base = base * (1 - glow[..., None]) + warm[None, None, :] * glow[..., None]
    n = noise_layer(W, H, 11, scales=((1.2, 18), (4, 8)))
    base += (n[..., None] * 5.5)
    # subtle vertical gradient
    bg = Image.fromarray(np.clip(base, 0, 255).astype(np.uint8), "RGB").convert("RGBA").resize((W * S, H * S), Image.Resampling.BICUBIC)
    c = Canvas(W, H)
    c.img.paste(bg, (0, 0))
    c.d = ImageDraw.Draw(c.img, "RGBA")

    # tiny stars in frame
    for _ in range(420):
        x = rng.uniform(6, W - 6)
        y = rng.uniform(6, H - 6)
        # concentrate stars on frame and side strips
        in_side = x < 150 or x > 1450
        if not in_side and not (y < 22 or y > 978):
            if rng.random() > 0.07:
                continue
        r = rng.choice([0.55, 0.7, 0.85, 1.1, 1.4, 1.8])
        col = rng.choice([(236, 214, 164), (180, 200, 232), (255, 226, 164), (150, 180, 220)])
        c.circle(x, y, r, fill=rgb(col, rng.randint(110, 230)))
    for _ in range(18):
        x = rng.choice([rng.uniform(20, 140), rng.uniform(1460, 1580)])
        y = rng.uniform(30, 970)
        draw_sparkle(c, x, y, rng.uniform(3.0, 5.2), rgb(GOLD_LIGHT, 220), GOLD)

    # ---- outer ornamental frame ----
    c.rect((10, 10, W - 10, H - 10), outline=rgb(GOLD, 230), width=2.2, radius=18)
    c.rect((18, 18, W - 18, H - 18), outline=rgb(GOLD_DARK, 220), width=1.2, radius=13)
    c.rect((25, 25, W - 25, H - 25), outline=rgb(GOLD, 90), width=0.8, radius=10)
    # border beads
    for x in range(60, W - 50, 34):
        for y, sz in ((11, 2.4), (H - 11, 2.4)):
            c.polygon([(x, y - sz), (x + sz * 0.7, y), (x, y + sz), (x - sz * 0.7, y)], fill=rgb(GOLD_LIGHT, 190))
    for y in range(60, H - 50, 34):
        for x in (11, W - 11):
            c.polygon([(x - 2.4, y), (x, y - 1.8), (x + 2.4, y), (x, y + 1.8)], fill=rgb(GOLD_LIGHT, 170))
    for cx, cy in ((9, 9), (W - 9, 9), (9, H - 9), (W - 9, H - 9)):
        c.circle(cx, cy, 6, fill=rgb(NAVY_DEEP), outline=rgb(GOLD, 255), width=1.5)

    # ---- side clutter ----
    draw_side_left(c, rng)
    draw_side_right(c, rng)

    # ---- parchment ----
    pw, ph = W, H
    # parchment texture at final-resolution grid, then upscale
    py, px = np.mgrid[0:ph, 0:pw].astype(np.float32)
    edge = np.maximum(np.abs(px - pw / 2) / (pw / 2), np.abs(py - ph * 0.5) / (ph * 0.5))
    center_glow = np.clip(1.0 - np.sqrt(((px - pw * 0.5) / (pw * 0.58)) ** 2 + ((py - ph * 0.48) / (ph * 0.68)) ** 2), 0, 1)
    light = np.array([238, 206, 148], dtype=np.float32)
    mid = np.array([214, 172, 108], dtype=np.float32)
    dark = np.array([151, 108, 58], dtype=np.float32)
    t = np.clip((1 - center_glow) * 1.1, 0, 1) ** 1.25
    tex = mid[None, None, :] * (1 - t[..., None]) + dark[None, None, :] * t[..., None]
    t2 = np.clip(center_glow * 0.75, 0, 1)
    tex = tex * (1 - t2[..., None]) + light[None, None, :] * t2[..., None]
    n1 = noise_layer(pw, ph, 71, scales=((1.3, 16), (4, 8), (12, 3)))
    n2 = noise_layer(pw, ph, 72, scales=((0.6, 12), (1.8, 6)))
    # paper fibres: fine grain + faint horizontal streaks
    fib = np.asarray(Image.fromarray((np.random.default_rng(5).random((ph, pw)) * 255).astype(np.uint8), "L").filter(ImageFilter.GaussianBlur(0.5)), dtype=np.float32) / 255.0
    fib = (fib - fib.mean()) * 16
    tex += (n1 * 4.6 + n2 * 3.1 + fib * 0.6)[..., None]
    tex += np.array([3.5, 1.0, -2.5], dtype=np.float32)[None, None, :] * n1[..., None]
    # stains
    for (sx, sy, sr, alpha, col) in [(430, 610, 150, 22, (92, 56, 22)), (1170, 300, 190, 18, (104, 64, 28)), (300, 180, 120, 15, (255, 225, 172)), (860, 640, 240, 12, (255, 232, 188)), (1320, 760, 130, 20, (94, 58, 25)), (1180, 880, 85, 16, (88, 52, 22)), (600, 880, 70, 12, (100, 64, 30))]:
        g = np.exp(-(((px - sx) ** 2 + (py - sy) ** 2) / (2 * sr * sr)))
        tex = tex * (1 - (g * alpha / 255.0)[..., None]) + np.array(col, dtype=np.float32)[None, None, :] * (g * alpha / 255.0)[..., None]
    tex = np.clip(tex, 0, 255).astype(np.uint8)
    par = Image.fromarray(tex, "RGB").convert("RGBA").resize((pw * S, ph * S), Image.Resampling.BICUBIC)

    # parchment mask with softly irregular hand-cut edge
    mask = Image.new("L", (pw * S, ph * S), 0)
    md = ImageDraw.Draw(mask)
    x0, y0, x1, y1 = 152, 20, 1448, 980
    md.rounded_rectangle((x0 * S, y0 * S, x1 * S, y1 * S), radius=26 * S, fill=255)
    # drop shadow + dark edge behind
    sh = Canvas(W, H)
    sh.rect((x0 - 2, y0 + 4, x1 + 2, y1 + 12), fill=(0, 0, 0, 190), radius=28)
    c.paste(sh.blur(11))
    c.rect((x0 - 5, y0 - 5, x1 + 5, y1 + 5), fill=rgb((34, 22, 12)), radius=31)
    c.rect((x0 - 3, y0 - 3, x1 + 3, y1 + 3), fill=rgb(GOLD_DARK), radius=29)
    c.rect((x0 - 1, y0 - 1, x1 + 1, y1 + 1), fill=rgb((238, 203, 140)), radius=27)
    c.img.paste(par, (0, 0), mask)
    c.d = ImageDraw.Draw(c.img, "RGBA")

    # inner gold line just inside parchment
    c.rect((x0 + 8, y0 + 8, x1 - 8, y1 - 8), outline=rgb(GOLD_DARK, 180), width=1.6, radius=20)
    c.rect((x0 + 15, y0 + 15, x1 - 15, y1 - 15), outline=rgb((110, 72, 30), 115), width=0.9, radius=16)

    # faint parchment corner flourishes
    for (cx, cy, sx, sy) in [(186, 112, 1, 1), (1414, 112, -1, 1), (186, 936, 1, -1), (1414, 936, -1, -1)]:
        # keep top corners clear of buttons a little lower
        scroll_corner(c, cx, cy, sx, sy, rgb(INK_SOFT, 105), size=46, width=1.5)

    # title divider (UI draws the title text)
    for sgn in (-1, 1):
        x0d = 800 + sgn * 246
        x1d = 800 + sgn * 360
        c.line([(x0d, 67), (x1d, 67)], rgb(INK_SOFT, 140), 1.5)
        c.line([(x0d + sgn * 12, 72), (x1d - sgn * 30, 72)], rgb(INK_SOFT, 75), 0.8)
        diamond(c, x0d - sgn * 4, 67, 4.2, rgb(INK_SOFT, 170))
        c.circle(x1d, 67, 2.6, fill=rgb(INK_SOFT, 160))
        draw_sparkle(c, 800 + sgn * 288, 67, 4.2, rgb(INK_SOFT, 140))

    # ---- arena frame ----
    ax0, ay0, ax1, ay1 = 176, 130, 1424, 704
    c.rect((ax0, ay0, ax1, ay1), outline=rgb((93, 58, 28), 150), width=2.0, radius=6)
    c.rect((ax0 + 5, ay0 + 5, ax1 - 5, ay1 - 5), outline=rgb(GOLD_DARK, 110), width=0.9, radius=4)
    for (cx, cy, sx, sy) in [(ax0, ay0, 1, 1), (ax1, ay0, -1, 1), (ax0, ay1, 1, -1), (ax1, ay1, -1, -1)]:
        scroll_corner(c, cx, cy, sx, sy, rgb(INK_SOFT, 185), size=42, width=1.7)
    # center top cartouche on arena frame
    c.rect((752, ay0 - 9, 848, ay0 + 9), fill=rgb((226, 190, 128)), outline=rgb((93, 58, 28), 200), width=1.2, radius=8)
    diamond(c, 780, ay0, 3.2, rgb(CRIMSON, 190))
    diamond(c, 800, ay0, 4.6, rgb(CRIMSON, 220))
    diamond(c, 820, ay0, 3.2, rgb(CRIMSON, 190))

    # ---- arcane sigil ----
    draw_sigil(c, 800, 466, 168)

    # subtle paper highlight
    hl = Canvas(W, H)
    hl.ellipse((300, 80, 1300, 880), fill=(255, 244, 214, 16))
    c.paste(hl.blur(40))

    final = c.finish(W, H).convert("RGB")
    final.save(path, "PNG", optimize=True)


def draw_sigil(c, cx, cy, R):
    ink = (86, 52, 24)
    def I(a):
        return rgb(ink, a)
    # soft halo
    g = Canvas(c.w, c.h)
    g.circle(cx, cy, R * 0.94, fill=(255, 224, 160, 62))
    c.paste(g.blur(22))
    # rings
    for r, w, a in [(R, 2.6, 150), (R - 8, 1.0, 120), (R - 22, 1.7, 135), (R * 0.82, 1.2, 115), (R * 0.64, 1.5, 120), (R * 0.44, 1.2, 110), (R * 0.24, 1.5, 120)]:
        c.circle(cx, cy, r, outline=I(a), width=w)
    # tick marks
    for i in range(96):
        ang = 2 * math.pi * i / 96
        r1 = R - 8
        r2 = R - (17 if i % 4 == 0 else 13)
        c.line([(cx + r1 * math.cos(ang), cy + r1 * math.sin(ang)), (cx + r2 * math.cos(ang), cy + r2 * math.sin(ang))], I(120 if i % 4 else 160), 1.1 if i % 4 == 0 else 0.7)
    # 8-pointed compass star
    def star(n, jump, r1, r2=None):
        pts = []
        for i in range(n):
            ang = -math.pi / 2 + 2 * math.pi * i * jump / n
            pts.append((cx + r1 * math.cos(ang), cy + r1 * math.sin(ang)))
        return pts
    c.polygon(star(8, 1, R * 0.82), outline=I(145), width=1.7)
    c.polygon(star(8, 3, R * 0.82), outline=I(110), width=1.2)
    for rot in (0, 45):
        sq = []
        rr = R * 0.62
        for i in range(4):
            ang = math.radians(rot + 45 + i * 90)
            sq.append((cx + rr * math.cos(ang), cy + rr * math.sin(ang)))
        c.polygon(sq, outline=I(115), width=1.2)
    # inner 7-point star
    c.polygon(star(7, 3, R * 0.52), outline=I(125), width=1.3)
    c.polygon(star(7, 2, R * 0.52), outline=I(85), width=0.9)
    # rays from center
    for i in range(16):
        ang = 2 * math.pi * i / 16
        r0 = R * 0.26
        r1 = R * (0.48 if i % 2 else 0.60)
        c.line([(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))], I(95), 1.0)
    # cardinal suns/moons
    for i in range(8):
        ang = -math.pi / 2 + i * math.pi / 4
        px, py = cx + (R * 0.73) * math.cos(ang), cy + (R * 0.73) * math.sin(ang)
        c.circle(px, py, 7.5, fill=rgb((226, 190, 128), 255), outline=I(140), width=1.2)
        if i % 2 == 0:
            c.circle(px, py, 3.0, fill=I(150))
        else:
            c.circle(px, py, 3.2, fill=I(120))
    # ring glyphs (zodiac signs if font available, otherwise small runes)
    try:
        sym = ImageFont.truetype("/usr/share/fonts/google-noto/NotoSansSymbols2-Regular.ttf", int(25 * S))
        glyphs = "♈♉♊♋♌♍♎♏♐♑♒♓"
        for i, ch in enumerate(glyphs):
            ang = -math.pi / 2 + 2 * math.pi * i / 12
            px, py = cx + (R - 37) * math.cos(ang), cy + (R - 37) * math.sin(ang)
            c.d.text((px * S, py * S), ch, font=sym, fill=I(165), anchor="mm")
    except Exception:
        pass
    # centre dot
    c.circle(cx, cy, 5.2, fill=I(150))
    c.circle(cx, cy, 2.0, fill=I(220))


def draw_stars_scatter(c, rng, box, n, color=(246, 219, 148)):
    x0, y0, x1, y1 = box
    for _ in range(n):
        x, y = rng.uniform(x0, x1), rng.uniform(y0, y1)
        kind = rng.random()
        if kind < 0.55:
            c.polygon(four_point_star(x, y, rng.uniform(2.0, 4.5)), fill=rgb(color, rng.randint(150, 235)))
        elif kind < 0.8:
            c.circle(x, y, rng.uniform(0.8, 1.7), fill=rgb(color, rng.randint(150, 230)))
        else:
            # tiny crescent
            r = rng.uniform(3.5, 5.5)
            c.circle(x, y, r, fill=rgb(color, 210))
            c.circle(x + r * 0.5, y - r * 0.25, r * 0.86, fill=rgb((12, 25, 43), 255))


def draw_wizards_hat(c, cx, cy, color, dark, mirror=1, stars=True, rng=None):
    """A floppy pointed wizard hat with brim; cy is the brim baseline."""
    # glow behind
    g = Canvas(c.w, c.h)
    g.ellipse((cx - 68, cy - 100, cx + 68, cy + 28), fill=rgb(color, 70))
    c.paste(g.blur(22))
    # brim ellipse
    c.ellipse((cx - 68, cy - 14, cx + 68, cy + 20), fill=rgb(dark, 255), outline=rgb(GOLD, 210), width=1.8)
    c.ellipse((cx - 58, cy - 10, cx + 58, cy + 14), fill=rgb(mix(color, dark, 0.35), 255))
    # cone: from left brim base up to a bent tip
    pts = [
        (cx - 38, cy - 4),
        (cx - 34, cy - 44),
        (cx - 20, cy - 82),
        (cx + 4 * mirror, cy - 112),
        (cx + 32 * mirror, cy - 132),  # bent tip
        (cx + 22 * mirror, cy - 110),
        (cx + 34, cy - 78),
        (cx + 42, cy - 38),
        (cx + 42, cy - 4),
    ]
    c.polygon(pts, fill=rgb(color, 255), outline=rgb(dark, 255), width=2.2)
    # shading on the right half
    shade = [
        (cx + 4, cy - 104), (cx + 26 * mirror, cy - 124), (cx + 22 * mirror, cy - 104),
        (cx + 30, cy - 74), (cx + 36, cy - 38), (cx + 36, cy - 6), (cx + 10, cy - 8), (cx + 16, cy - 48),
    ]
    c.polygon(shade, fill=rgb(dark, 115))
    # folds
    c.line([(cx - 28, cy - 32), (cx - 8, cy - 58), (cx + 4, cy - 84)], rgb(dark, 150), 2.0)
    c.line([(cx + 26, cy - 26), (cx + 16, cy - 54), (cx + 20, cy - 80)], rgb(dark, 130), 1.8)
    c.line([(cx - 30, cy - 50), (cx - 22, cy - 76)], rgb(GOLD, 60), 1.2)
    # gold band
    band = [(cx - 39, cy - 12), (cx - 37, cy - 1), (cx + 42, cy - 1), (cx + 43, cy - 12)]
    c.polygon(band, fill=rgb(GOLD, 240), outline=rgb(GOLD_DARK, 255), width=1.4)
    for i in range(6):
        bx = cx - 28 + i * 13
        c.circle(bx, cy - 6.5, 1.8, fill=rgb(GOLD_DARK, 220))
    # buckle
    c.rect((cx - 7, cy - 15, cx + 7, cy + 1), fill=rgb(GOLD_LIGHT, 255), outline=rgb(GOLD_DARK, 255), width=1.5, radius=2)
    c.rect((cx - 3, cy - 11, cx + 3, cy - 3), fill=rgb(dark, 255), radius=1)
    if stars and rng:
        draw_stars_scatter(c, rng, (cx - 26, cy - 92, cx + 20, cy - 20), 14, GOLD_LIGHT)


def draw_goblet(c, cx, cy, scale=1.0, tint=GOLD, glow=True):
    if glow:
        g = Canvas(c.w, c.h)
        g.ellipse((cx - 36 * scale, cy - 44 * scale, cx + 36 * scale, cy + 38 * scale), fill=rgb(tint, 85))
        c.paste(g.blur(13))
    # bowl
    pts = [(cx - 26 * scale, cy - 34 * scale), (cx + 26 * scale, cy - 34 * scale), (cx + 20 * scale, cy - 8 * scale), (cx + 8 * scale, cy + 2 * scale), (cx - 8 * scale, cy + 2 * scale), (cx - 20 * scale, cy - 8 * scale)]
    c.polygon(pts, fill=rgb(mix(tint, (90, 60, 20), 0.25)), outline=rgb(mix(tint, (40, 25, 10), 0.7)), width=1.5)
    c.ellipse((cx - 26 * scale, cy - 39 * scale, cx + 26 * scale, cy - 27 * scale), fill=rgb(mix(tint, (255, 235, 180), 0.2)), outline=rgb(mix(tint, (60, 35, 12), 0.6)), width=1.5)
    c.ellipse((cx - 19 * scale, cy - 36 * scale, cx + 19 * scale, cy - 30 * scale), fill=rgb((54, 16, 18), 255))
    # highlight
    c.line([(cx - 18 * scale, cy - 26 * scale), (cx - 10 * scale, cy - 6 * scale)], rgb((255, 240, 200), 175), 2.4 * scale)
    # stem & base
    c.rect((cx - 3.5 * scale, cy + 2 * scale, cx + 3.5 * scale, cy + 26 * scale), fill=rgb(mix(tint, (90, 60, 20), 0.25)))
    c.ellipse((cx - 17 * scale, cy + 22 * scale, cx + 17 * scale, cy + 34 * scale), fill=rgb(mix(tint, (80, 52, 18), 0.3)), outline=rgb((50, 30, 10), 230), width=1.3)
    c.circle(cx, cy + 9 * scale, 4.2 * scale, fill=rgb(GOLD_LIGHT, 230))
    # tiny flame above
    if glow:
        fg = Canvas(c.w, c.h)
        fg.ellipse((cx - 10 * scale, cy - 58 * scale, cx + 10 * scale, cy - 40 * scale), fill=rgb((255, 160, 50), 200))
        c.paste(fg.blur(4))
        c.polygon([(cx, cy - 56 * scale), (cx + 6 * scale, cy - 40 * scale), (cx, cy - 34 * scale), (cx - 6 * scale, cy - 40 * scale)], fill=rgb((255, 196, 84), 240))
        c.polygon([(cx, cy - 48 * scale), (cx + 3 * scale, cy - 40 * scale), (cx, cy - 36 * scale), (cx - 3 * scale, cy - 40 * scale)], fill=rgb((255, 244, 190), 250))


def draw_potion(c, cx, cy, kind="fire", mirror=1):
    col1, col2, glow = ((255, 120, 34), (186, 30, 32), (255, 110, 30)) if kind == "fire" else ((98, 196, 255), (36, 78, 196), (70, 140, 255))
    # glow
    g = Canvas(c.w, c.h)
    g.ellipse((cx - 34, cy - 40, cx + 34, cy + 72), fill=rgb(glow, 105))
    c.paste(g.blur(16))
    # bottle body
    body = (cx - 25, cy - 8, cx + 25, cy + 66)
    # glass
    c.rect(body, fill=rgb((20, 36, 52), 190), outline=rgb(GOLD, 190), width=1.8, radius=14)
    # liquid
    c.rect((cx - 21, cy + 12, cx + 21, cy + 62), fill=rgb((32, 44, 60), 200), radius=11)
    # glow liquid
    lg = Canvas(c.w, c.h)
    lg.ellipse((cx - 21, cy + 14, cx + 21, cy + 62), fill=rgb(col2, 220))
    lg.ellipse((cx - 12, cy + 20, cx + 10, cy + 48), fill=rgb(col1, 230))
    c.paste(lg.blur(3))
    c.rect((cx - 22, cy + 12, cx + 22, cy + 63), fill=rgb(col2, 95), radius=11)
    # flame / magic swirl inside
    for i, (fx, fy, r) in enumerate([(cx - 5, cy + 42, 8), (cx + 5, cy + 30, 6), (cx, cy + 52, 5), (cx + 4, cy + 47, 4)]):
        c.polygon([(fx, fy - r * 1.7), (fx + r * 0.75, fy + r * 0.3), (fx + r * 0.35, fy + r), (fx - r * 0.4, fy + r), (fx - r * 0.8, fy + r * 0.2)], fill=rgb(mix(col1, (255, 245, 200), 0.35 + 0.1 * i), 220))
    c.circle(cx - 1, cy + 44, 4.2, fill=rgb((255, 244, 190), 230))
    # glass highlight
    c.line([(cx - 18, cy + 4), (cx - 18, cy + 54)], rgb((220, 240, 255), 100), 2.2)
    c.line([(cx - 14, cy - 2), (cx - 14, cy + 20)], rgb((255, 255, 255), 150), 1.4)
    # neck + cork
    c.rect((cx - 9, cy - 30, cx + 9, cy - 4), fill=rgb((20, 34, 50), 195), outline=rgb(GOLD, 180), width=1.6, radius=3)
    c.rect((cx - 7, cy - 23, cx + 7, cy - 6), fill=rgb(col1, 130), radius=2)
    c.rect((cx - 11, cy - 37, cx + 11, cy - 26), fill=rgb((122, 78, 38), 255), outline=rgb((55, 32, 14), 255), width=1.2, radius=3)
    c.line([(cx - 8, cy - 33), (cx + 8, cy - 33)], rgb((190, 140, 84), 160), 1.0)
    # little bubbles
    for bx, by, br in [(cx - 9, cy + 20, 2.2), (cx + 10, cy + 18, 1.6), (cx + 3, cy + 12, 1.3)]:
        c.circle(bx, by, br, outline=rgb(col1, 200), width=0.9)


def draw_candle(c, cx, base_y, h=66, w=20, lit=True):
    # glow
    if lit:
        g = Canvas(c.w, c.h)
        g.ellipse((cx - 44, base_y - h - 64, cx + 44, base_y - h + 26), fill=(255, 140, 40, 120))
        c.paste(g.blur(18))
    # candle body
    top = base_y - h
    c.rect((cx - w / 2, top, cx + w / 2, base_y), fill=rgb((226, 204, 158), 255), outline=rgb((104, 76, 44), 230), width=1.5, radius=4)
    c.rect((cx + 1, top + 2, cx + w / 2 - 1, base_y - 2), fill=rgb((164, 132, 88), 90), radius=3)
    c.ellipse((cx - w / 2, top - 4, cx + w / 2, top + 6), fill=rgb((242, 226, 190), 255), outline=rgb((104, 76, 44), 230), width=1.3)
    # drips
    for dx, dl, dw in [(-w / 2 + 2, 16, 5), (2, 11, 4.2), (w / 2 - 5, 22, 4.4)]:
        c.rect((cx + dx, top + 2, cx + dx + dw, top + 2 + dl), fill=rgb((238, 220, 180), 255), radius=dw / 2)
    # wick & flame
    c.line([(cx, top - 2), (cx + 1, top - 13)], rgb((36, 24, 14), 255), 2.0)
    if lit:
        c.polygon([(cx + 1, top - 42), (cx + 11, top - 22), (cx + 7, top - 9), (cx - 4, top - 9), (cx - 9, top - 22)], fill=rgb((255, 138, 36), 245))
        c.polygon([(cx + 1, top - 33), (cx + 6, top - 20), (cx + 3, top - 11), (cx - 4, top - 12), (cx - 5, top - 21)], fill=rgb((255, 212, 92), 250))
        c.ellipse((cx - 3, top - 19, cx + 4, top - 10), fill=rgb((255, 248, 214), 250))
        draw_sparkle(c, cx + 1, top - 54, 3.2, rgb(GOLD_LIGHT, 150))


def draw_book(c, x, y, w, h, color, pages=True, tilt=0.0):
    # stacked closed book, x,y top-left, slightly rotated skip
    c.rect((x, y, x + w, y + h), fill=rgb(color, 255), outline=rgb(mix(color, (0, 0, 0), 0.55), 255), width=1.8, radius=3)
    c.line([(x + 6, y + 4), (x + w - 4, y + 4)], rgb(GOLD, 140), 1.0)
    c.line([(x + 6, y + h - 5), (x + w - 4, y + h - 5)], rgb(GOLD, 110), 1.0)
    if pages:
        c.rect((x + w - 8, y + 3, x + w + 2, y + h - 3), fill=rgb((212, 186, 134), 255), outline=rgb((90, 62, 34), 230), width=1.0, radius=1.5)
        for i in range(3):
            c.line([(x + w - 5 + i * 2, y + 6), (x + w - 5 + i * 2, y + h - 7)], rgb((120, 90, 52), 110), 0.6)
    for bx in (x + 10, x + w - 18):
        c.rect((bx, y + 6, bx + 6, y + h - 6), outline=rgb(GOLD, 150), width=1.2, radius=1)


def draw_open_book(c, cx, cy, scale=1.0):
    # two pages with a spine, viewed at a slight angle
    def P(x, y):
        return (cx + x * scale, cy + y * scale)
    left = [P(-52, -10), P(-4, -18), P(-4, 28), P(-52, 36)]
    right = [P(4, -18), P(52, -10), P(52, 36), P(4, 28)]
    # shadow
    g = Canvas(c.w, c.h)
    g.polygon([P(-56, -4), P(56, 4), P(58, 44), P(-54, 40)], fill=(0, 0, 0, 150))
    c.paste(g.blur(6))
    c.polygon(left, fill=rgb((228, 206, 160), 255), outline=rgb((78, 50, 26), 255), width=1.8)
    c.polygon(right, fill=rgb((238, 218, 172), 255), outline=rgb((78, 50, 26), 255), width=1.8)
    c.polygon([P(-56, 30), P(-4, 23), P(-4, 34), P(-56, 42)], fill=rgb((76, 48, 28), 255))
    c.polygon([P(4, 23), P(56, 30), P(56, 42), P(4, 34)], fill=rgb((82, 52, 30), 255))
    c.line([P(-3, -16), P(-3, 28)], rgb((80, 52, 28), 220), 2.0)
    # scribbled lines and mini diagrams
    for i in range(8):
        t = i / 8
        yl = -2 + t * 28
        c.line([P(-44, yl - 1), P(-11, yl - 5 - (i % 3) * 0.4)], rgb((92, 62, 36), 150), 1.05)
        c.line([P(11, yl - 5 - (i % 3) * 0.4), P(44, yl - 1)], rgb((92, 62, 36), 150), 1.05)
    c.circle(cx + 0.5, cy + 14 * scale, 9 * scale, outline=rgb((104, 64, 30), 170), width=1.3)
    c.circle(cx + 0.5, cy + 14 * scale, 4 * scale, outline=rgb((104, 64, 30), 150), width=1.0)


def draw_skull(c, cx, cy, scale=1.0, glow_col=(100, 170, 255)):
    col = (218, 202, 170)
    dark = (72, 56, 40)
    g = Canvas(c.w, c.h)
    g.ellipse((cx - 42 * scale, cy - 36 * scale, cx + 42 * scale, cy + 42 * scale), fill=rgb(glow_col, 65))
    c.paste(g.blur(13))
    # cranium
    c.ellipse((cx - 30 * scale, cy - 36 * scale, cx + 30 * scale, cy + 14 * scale), fill=rgb(col, 255), outline=rgb(dark, 255), width=1.8)
    # cheekbones / jaw
    c.polygon([(cx - 23 * scale, cy + 2 * scale), (cx + 23 * scale, cy + 2 * scale), (cx + 18 * scale, cy + 26 * scale), (cx + 12 * scale, cy + 34 * scale), (cx - 12 * scale, cy + 34 * scale), (cx - 18 * scale, cy + 26 * scale)], fill=rgb(mix(col, (120, 100, 74), 0.12), 255), outline=rgb(dark, 255), width=1.8)
    # eye sockets
    c.ellipse((cx - 20 * scale, cy - 12 * scale, cx - 5 * scale, cy + 4 * scale), fill=rgb((20, 16, 14), 255))
    c.ellipse((cx + 5 * scale, cy - 12 * scale, cx + 20 * scale, cy + 4 * scale), fill=rgb((20, 16, 14), 255))
    c.circle(cx - 12 * scale, cy - 3 * scale, 2.6 * scale, fill=rgb(glow_col, 235))
    c.circle(cx + 12 * scale, cy - 3 * scale, 2.6 * scale, fill=rgb(glow_col, 235))
    # nose
    c.polygon([(cx, cy + 4 * scale), (cx + 5 * scale, cy + 14 * scale), (cx, cy + 12 * scale), (cx - 5 * scale, cy + 14 * scale)], fill=rgb((30, 22, 16), 255))
    # teeth
    for i in range(-2, 3):
        x = cx + i * 6.2 * scale
        c.line([(x, cy + 22 * scale), (x, cy + 32 * scale)], rgb(dark, 230), 1.4)
    c.line([(cx - 15 * scale, cy + 22 * scale), (cx + 15 * scale, cy + 22 * scale)], rgb(dark, 200), 1.2)
    # crack
    c.line([(cx + 6 * scale, cy - 33 * scale), (cx + 2 * scale, cy - 24 * scale), (cx + 7 * scale, cy - 17 * scale)], rgb(dark, 180), 1.2)


def draw_fireball_bottle(c, cx, cy):
    # big amber bottle, body from cy-20 to cy+200; cx=1532
    g = Canvas(c.w, c.h)
    g.ellipse((cx - 64, cy - 40, cx + 48, cy + 220), fill=(255, 128, 32, 95))
    c.paste(g.blur(20))
    # bottle body silhouette
    body = [
        (cx - 16, cy - 18), (cx - 16, cy + 10), (cx - 44, cy + 44), (cx - 48, cy + 92),
        (cx - 48, cy + 188), (cx - 40, cy + 206), (cx + 28, cy + 206), (cx + 36, cy + 188),
        (cx + 36, cy + 92), (cx + 32, cy + 44), (cx + 2, cy + 10), (cx + 2, cy - 18),
    ]
    # amber fill
    c.polygon(body, fill=rgb((128, 46, 12), 255), outline=rgb((46, 22, 10), 255), width=2.4)
    # glass highlights
    c.polygon([(cx - 11, cy - 8), (cx - 11, cy + 8), (cx - 36, cy + 46), (cx - 40, cy + 88), (cx - 34, cy + 88), (cx - 29, cy + 50), (cx - 5, cy + 12), (cx - 5, cy - 8)], fill=rgb((255, 184, 96), 140))
    c.line([(cx + 22, cy + 56), (cx + 26, cy + 100), (cx + 26, cy + 180)], rgb((54, 22, 10), 150), 3.0)
    # amber internal glow
    lg = Canvas(c.w, c.h)
    lg.ellipse((cx - 28, cy + 60, cx + 18, cy + 180), fill=(246, 138, 34, 150))
    c.paste(lg.blur(12))
    # neck/cork
    c.rect((cx - 14, cy - 42, cx + 0, cy - 18), fill=rgb((66, 46, 28), 255), outline=rgb((30, 18, 10), 255), width=1.8, radius=4)
    c.rect((cx - 19, cy - 26, cx + 5, cy - 16), fill=rgb((44, 28, 18), 255), radius=3)
    # label
    lx0, ly0, lx1, ly1 = cx - 37, cy + 76, cx + 25, cy + 172
    c.rect((lx0, ly0, lx1, ly1), fill=rgb((232, 208, 160), 255), outline=rgb((74, 42, 20), 255), width=2.0, radius=5)
    c.rect((lx0 + 4, ly0 + 4, lx1 - 4, ly1 - 4), outline=rgb(CRIMSON, 200), width=1.1, radius=3)
    f_big = font("Cinzel.ttf", 11.2, 800)
    # vertical label text "FIREBALL" letter by letter
    letters = "FIREBALL"
    start_y = ly0 + 27
    for i, ch in enumerate(letters):
        c.text((cx - 4, start_y + i * 9.3), ch, f_big, rgb(CRIMSON, 255), anchor="mm")
    # tiny flame icon at top center of label
    c.polygon([(cx - 4, ly0 + 9), (cx + 1, ly0 + 15), (cx - 4, ly0 + 20), (cx - 9, ly0 + 15)], fill=rgb((200, 70, 20), 240))
    # side text
    try:
        f_tiny = ImageFont.truetype(os.path.join(FONTS, "Cinzel.ttf"), int(4.9 * S))
        f_tiny.set_variation_by_axes([700])
        # small "MANA TONIC" vertical on right side of label
        for i, ch in enumerate("MANA"):
            c.d.text(((cx + 14) * S, (ly0 + 66 + i * 6.2) * S), ch, font=f_tiny, fill=rgb((78, 46, 24), 230), anchor="mm")
    except Exception:
        pass
    c.line([(lx0 + 12, ly1 - 20), (lx1 - 10, ly1 - 20)], rgb((78, 46, 24), 150), 1.0)
    # tiny fireball liquor glasses at lower-left of bottle
    for gx, gy, sc in [(cx - 46, cy + 190, 0.78), (cx - 22, cy + 202, 0.86)]:
        gw = 12 * sc
        gh = 15 * sc
        c.polygon([(gx - gw, gy - gh), (gx + gw, gy - gh), (gx + gw * 0.72, gy), (gx - gw * 0.72, gy)], fill=rgb((255, 154, 52, 150)), outline=rgb((250, 220, 160), 180), width=1.2)
        c.ellipse((gx - gw * 0.72, gy - 3, gx + gw * 0.72, gy + 2), fill=rgb((255, 200, 90), 190), outline=rgb((250, 230, 180), 180), width=1.0)
        c.ellipse((gx - gw, gy - gh - 2, gx + gw, gy - gh + 3), outline=rgb((240, 220, 180), 170), width=1.1)
        # flame above glass
        c.polygon([(gx, gy - gh - 18), (gx + 5, gy - gh - 7), (gx, gy - gh - 3), (gx - 5, gy - gh - 7)], fill=rgb((100, 190, 255), 230))


def draw_side_left(c, rng):
    # subtle strip glow
    g = Canvas(c.w, c.h)
    g.ellipse((20, 40, 150, 950), fill=(18, 46, 82, 90))
    c.paste(g.blur(20))
    # top scroll line
    c.line([(24, 34), (24, 960)], rgb(GOLD_DARK, 120), 1.4)
    for y in range(50, 950, 52):
        diamond(c, 24, y, 2.4, rgb(GOLD, 160))
    # wizard hat
    draw_wizards_hat(c, 78, 168, (146, 32, 36), (74, 14, 20), mirror=-1, rng=rng)
    # moon & stars around hat
    c.circle(126, 62, 7, fill=rgb(GOLD_LIGHT, 210))
    c.circle(130, 59, 6, fill=rgb(NAVY, 255))
    # goblet
    draw_goblet(c, 78, 262, 1.0)
    # ornate X / crossed wands on side
    for sgn, y in [(1, 330), (-1, 330)]:
        pass
    c.line([(46, 318), (112, 382)], rgb(GOLD_DARK, 140), 2.0)
    c.line([(112, 318), (46, 382)], rgb(GOLD_DARK, 140), 2.0)
    draw_sparkle(c, 79, 350, 7, rgb(GOLD_LIGHT, 210), GOLD)
    # potion
    draw_potion(c, 78, 438, kind="fire")
    # candle + books on lower left
    draw_book(c, 12, 724, 104, 24, (72, 34, 28))
    draw_book(c, 20, 700, 96, 24, (44, 58, 40))
    draw_book(c, 8, 676, 108, 24, (92, 58, 32))
    draw_candle(c, 74, 676, h=58, w=20)
    # small red crystals at side of candle
    for i, (dx, dy, sc) in enumerate([(24, 884, 1.0), (118, 900, 0.8), (132, 884, 0.65)]):
        col = (166, 34, 44) if i == 0 else (210, 62, 60)
        g2 = Canvas(c.w, c.h)
        g2.ellipse((dx - 14, dy - 18, dx + 14, dy + 10), fill=rgb(col, 100))
        c.paste(g2.blur(6))
        c.polygon([(dx, dy - 20 * sc), (dx + 11 * sc, dy - 2 * sc), (dx + 4 * sc, dy + 10 * sc), (dx - 6 * sc, dy + 10 * sc), (dx - 12 * sc, dy - 3 * sc)], fill=rgb(col, 240), outline=rgb(mix(col, (255, 255, 255), 0.25), 220), width=1.2)
        c.polygon([(dx, dy - 20 * sc), (dx + 3 * sc, dy + 4 * sc), (dx - 3 * sc, dy + 4 * sc)], fill=rgb(mix(col, (255, 220, 200), 0.4), 200))
    # open book bottom
    draw_open_book(c, 76, 900, 0.95)
    # tiny blue gem near bottom
    draw_gem(c, 132, 838, 11, (66, 144, 220))
    # small stars / sparkles
    draw_stars_scatter(c, rng, (34, 470, 132, 640), 10, GOLD_LIGHT)


def draw_gem(c, x, y, r, col):
    g = Canvas(c.w, c.h)
    g.ellipse((x - r * 2, y - r * 2, x + r * 2, y + r * 2), fill=rgb(col, 90))
    c.paste(g.blur(r * 0.8))
    c.polygon([(x, y - r * 1.2), (x + r, y - r * 0.2), (x + r * 0.5, y + r), (x - r * 0.5, y + r), (x - r, y - r * 0.2)], fill=rgb(col, 235), outline=rgb(mix(col, (255, 255, 255), 0.5), 230), width=1.3)
    c.polygon([(x, y - r * 1.2), (x + r * 0.35, y + 0.1 * r), (x - r * 0.35, y + 0.1 * r)], fill=rgb(mix(col, (255, 255, 255), 0.45), 190))


def draw_side_right(c, rng):
    g = Canvas(c.w, c.h)
    g.ellipse((1452, 30, 1586, 960), fill=(18, 42, 82, 100))
    c.paste(g.blur(20))
    c.line([(1576, 34), (1576, 960)], rgb(GOLD_DARK, 120), 1.4)
    for y in range(50, 950, 52):
        diamond(c, 1576, y, 2.4, rgb(GOLD, 160))
    # blue wizard hat (mirrored composition)
    draw_wizards_hat(c, 1522, 168, (28, 72, 128), (12, 32, 66), mirror=1, rng=rng)
    c.circle(1472, 64, 7, fill=rgb(GOLD_LIGHT, 200))
    c.circle(1468, 61, 6, fill=rgb(NAVY, 255))
    # goblet
    draw_goblet(c, 1522, 262, 1.0)
    for sgn, y in []:
        pass
    c.line([(1488, 318), (1554, 382)], rgb(GOLD_DARK, 140), 2.0)
    c.line([(1554, 318), (1488, 382)], rgb(GOLD_DARK, 140), 2.0)
    draw_sparkle(c, 1521, 350, 7, rgb(GOLD_LIGHT, 210), GOLD)
    # potion
    draw_potion(c, 1522, 438, kind="blue")
    # big fireball bottle
    draw_fireball_bottle(c, 1522, 552)
    # blue crystals bottom-left
    for i, (dx, dy, sc) in enumerate([(1470, 934, 1.0), (1490, 950, 0.82), (1460, 956, 0.72), (1504, 943, 0.55)]):
        col = (70, 160, 235) if i % 2 == 0 else (116, 204, 255)
        draw_gem(c, dx, dy, 13 * sc, col)
    # skull bottom right
    draw_skull(c, 1540, 898, 0.86)
    # stars
    draw_stars_scatter(c, rng, (1462, 650, 1500, 760), 5, GOLD_LIGHT)
    draw_stars_scatter(c, rng, (1480, 760, 1580, 960), 5, GOLD_LIGHT)


# ----------------------------------------------------------------------------
# CARDS
# ----------------------------------------------------------------------------
RANK_INFO = [
    ("A", "ace"), ("2", "two"), ("3", "three"), ("4", "four"), ("5", "five"),
    ("6", "six"), ("7", "seven"), ("8", "eight"), ("9", "nine"), ("10", "ten"),
    ("J", "jack"), ("Q", "queen"), ("K", "king"),
]
SUITS = ["spades", "hearts", "diamonds", "clubs"]
SUIT_GLYPH_NAME = {"spades": "SPADES", "hearts": "HEARTS", "diamonds": "DIAMONDS", "clubs": "CLUBS"}

def make_card_back(path):
    W, H = 300, 420
    c = Canvas(W, H)
    # mask outside rounded corners transparent
    mask = Image.new("L", (W * S, H * S), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, W * S - 1, H * S - 1), radius=16 * S, fill=255)
    # navy textured background
    import numpy as np
    yy, xx = np.mgrid[0:H * S, 0:W * S].astype(np.float32)
    d = np.sqrt(((xx - W * S / 2) / (W * S * 0.62)) ** 2 + ((yy - H * S / 2) / (H * S * 0.62)) ** 2)
    t = np.clip(d, 0, 1)[..., None]
    c1 = np.array([21, 48, 84], dtype=np.float32)
    c2 = np.array([5, 11, 22], dtype=np.float32)
    arr = c1 * (1 - t) + c2 * t
    n = noise_layer(W * S, H * S, 201, scales=((1.2, 10), (4, 8), (14, 5)))
    arr = np.clip(arr + n[..., None] * 8, 0, 255).astype(np.uint8)
    c.img = Image.fromarray(arr, "RGB").convert("RGBA")
    c.d = ImageDraw.Draw(c.img, "RGBA")
    # border lines
    c.rect((9, 9, W - 9, H - 9), outline=rgb(GOLD, 240), width=2.6, radius=12)
    c.rect((17, 17, W - 17, H - 17), outline=rgb(GOLD_LIGHT, 150), width=1.0, radius=8)
    c.rect((23, 23, W - 23, H - 23), outline=rgb(GOLD_DARK, 200), width=0.8, radius=6)
    # corner diamonds
    for x, y in [(27, 27), (W - 27, 27), (27, H - 27), (W - 27, H - 27)]:
        diamond(c, x, y, 4.0, rgb(GOLD, 230))
    # stars / moon pattern in background
    rng = random.Random(77)
    for _ in range(70):
        x = rng.uniform(34, W - 34)
        y = rng.uniform(34, H - 34)
        if 85 < x < W - 85 and 130 < y < H - 130:
            continue
        c.circle(x, y, rng.uniform(0.6, 1.5), fill=rgb(GOLD_LIGHT, rng.randint(60, 160)))
    # central mandala
    cx, cy, R = W / 2, H / 2, 92
    glow = Canvas(W, H)
    glow.circle(cx, cy, R + 8, fill=(60, 120, 190, 70))
    c.paste(glow.blur(18))
    ink_g, ink_b, ink_l = rgb(GOLD, 230), rgb((112, 154, 208), 180), rgb(GOLD_LIGHT, 210)
    for r, col, w in [(R, ink_g, 2.4), (R - 8, ink_b, 1.1), (R - 24, ink_g, 1.3), (R - 42, ink_b, 1.25), (32, ink_g, 1.5)]:
        c.circle(cx, cy, r, outline=col, width=w)
    for i in range(72):
        ang = 2 * math.pi * i / 72
        r1 = R - 8
        r2 = R - (17 if i % 3 == 0 else 13)
        c.line([(cx + r1 * math.cos(ang), cy + r1 * math.sin(ang)), (cx + r2 * math.cos(ang), cy + r2 * math.sin(ang))], rgb(GOLD_LIGHT, 150 if i % 3 == 0 else 95), 1.0)
    # star polygon {8/3}
    pts = []
    for i in range(8):
        ang = -math.pi / 2 + 2 * math.pi * i * 3 / 8
        pts.append((cx + (R - 26) * math.cos(ang), cy + (R - 26) * math.sin(ang)))
    c.polygon(pts, outline=ink_l, width=1.8)
    pts = [(cx + (R - 26) * math.cos(-math.pi / 2 + 2 * math.pi * i / 8), cy + (R - 26) * math.sin(-math.pi / 2 + 2 * math.pi * i / 8)) for i in range(8)]
    c.polygon(pts, outline=ink_b, width=1.3)
    # inner eye / flame
    eye_w, eye_h = 54, 28
    eye = []
    for i in range(25):
        t = i / 24
        ang = math.pi * t
        eye.append((cx - eye_w / 2 * math.cos(ang), cy - eye_h / 2 * math.sin(ang)))
    for i in range(25):
        t = i / 24
        ang = math.pi * t
        eye.append((cx + eye_w / 2 * math.cos(ang), cy + eye_h / 2 * math.sin(ang)))
    c.polygon(eye, fill=rgb((10, 22, 40), 235), outline=rgb(GOLD_LIGHT, 240), width=2.0)
    c.circle(cx, cy, 12.5, fill=rgb((240, 186, 74), 255), outline=rgb(GOLD_DARK, 255), width=1.6)
    c.ellipse((cx - 4.5, cy - 11, cx + 4.5, cy + 11), fill=rgb((16, 18, 30), 255))
    c.circle(cx - 4, cy - 5, 2.3, fill=rgb((255, 246, 214), 240))
    # rays below eye / crescent
    for i in range(12):
        ang = math.pi + 2 * math.pi * i / 12
        r1, r2 = 62, 78
        c.line([(cx + r1 * math.cos(ang), cy + r1 * math.sin(ang)), (cx + r2 * math.cos(ang), cy + r2 * math.sin(ang))], rgb(GOLD, 140), 1.2)
    # corner ornaments inside
    for (x, y, sx, sy) in [(36, 36, 1, 1), (W - 36, 36, -1, 1), (36, H - 36, 1, -1), (W - 36, H - 36, -1, -1)]:
        scroll_corner(c, x, y, sx, sy, rgb(GOLD, 175), size=34, width=1.4)
    # top and bottom crescent/crown emblems
    for yy, flip in ((64, -1), (H - 64, 1)):
        c.polygon(four_point_star(cx, yy, 10, 0.3), fill=rgb(GOLD_LIGHT, 220))
        for sgn in (-1, 1):
            c.line([(cx + sgn * 24, yy), (cx + sgn * 74, yy)], rgb(GOLD, 140), 1.1)
            diamond(c, cx + sgn * 83, yy, 3.2, rgb(GOLD, 190))
    # apply rounded mask
    c.img.putalpha(mask)
    c.finish(W, H).convert("RGB").save(path, "PNG", optimize=True)


def card_canvas(is_dark=False, accent=(30, 38, 58)):
    W, H = 300, 420
    c = Canvas(W, H)
    import numpy as np
    yy, xx = np.mgrid[0:H * S, 0:W * S].astype(np.float32)
    d = np.sqrt(((xx - W * S / 2) / (W * S * 0.64)) ** 2 + ((yy - H * S * 0.46) / (H * S * 0.58)) ** 2)
    t = np.clip(d, 0, 1) ** 1.4
    if is_dark:
        c1 = np.array([44, 40, 58], dtype=np.float32)
        c2 = np.array([16, 14, 24], dtype=np.float32)
    else:
        c1 = np.array([248, 232, 198], dtype=np.float32)
        c2 = np.array([216, 184, 130], dtype=np.float32)
    arr = c1[None, None, :] * (1 - t[..., None]) + c2[None, None, :] * t[..., None]
    n = noise_layer(W * S, H * S, 301, scales=((1.0, 8), (3.5, 7), (12, 5)))
    n2 = noise_layer(W * S, H * S, 302, scales=((0.5, 5), (1.5, 4)))
    arr = np.clip(arr + (n * 7 + n2 * 4)[..., None], 0, 255).astype(np.uint8)
    c.img = Image.fromarray(arr, "RGB").convert("RGBA")
    c.d = ImageDraw.Draw(c.img, "RGBA")
    return c, W, H


def finish_card(c, W, H, path):
    mask = Image.new("L", (W * S, H * S), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, W * S - 1, H * S - 1), radius=16 * S, fill=255)
    c.img.putalpha(mask)
    c.finish(W, H).convert("RGB").save(path, "PNG", optimize=True)


def card_common_frame(c, W, H, suit_key, dark=False, accent=None):
    accent = accent or SUIT_ACCENTS.get(suit_key, GOLD)
    line = (222, 186, 112) if dark else (84, 54, 28)
    # outer & inner frames
    c.rect((7, 7, W - 7, H - 7), outline=rgb(line, 235), width=2.4, radius=12)
    c.rect((14, 14, W - 14, H - 14), outline=rgb(accent, 205), width=1.2, radius=8)
    c.rect((20, 20, W - 20, H - 20), outline=rgb(accent, 110), width=0.8, radius=6)
    # corner ticks
    for (x, y, sx, sy) in [(24, 24, 1, 1), (W - 24, 24, -1, 1), (24, H - 24, 1, -1), (W - 24, H - 24, -1, -1)]:
        c.line([(x, y + sy * 12), (x, y), (x + sx * 12, y)], rgb(accent, 150), 1.4)


def draw_rank_index(c, rank_glyph, suit_key, dark=False):
    W, H = 300, 420
    primary = SUIT_COLORS[suit_key]
    text_col = (240, 218, 168) if dark else primary
    accent = SUIT_ACCENTS.get(suit_key, GOLD)
    f = font("Cinzel.ttf", 42, 800)
    # top left
    c.text((22, 48), rank_glyph, f, rgb(text_col, 255), anchor="lm", stroke=0.6, stroke_fill=rgb(text_col, 90))
    draw_suit(c, suit_key, 44, 78, 24, rgb(text_col, 255), hi=rgb((255, 255, 255), 60))
    # bottom right: render to temporary card-sized layer, rotate 180
    tmp = Canvas(W, H)
    tmp.text((22, 48), rank_glyph, f, rgb(text_col, 255), anchor="lm")
    draw_suit(tmp, suit_key, 44, 78, 24, rgb(text_col, 255))
    rot = tmp.img.rotate(180, resample=Image.Resampling.BICUBIC)
    c.img.alpha_composite(rot)
    c.d = ImageDraw.Draw(c.img, "RGBA")


def fit_cinzel_font(text, max_size, max_width, weight=800, min_size=10.0):
    """Largest Cinzel size (in design px) that fits `max_width` design px."""
    fs = float(max_size)
    while fs > min_size:
        f = font("Cinzel.ttf", fs, weight)
        if f.getlength(text) / S <= max_width:
            return f
        fs -= 0.25
    return font("Cinzel.ttf", min_size, weight)


def _draw_ribbon(c, text, bg, fg, line, x0, x1, y0, y1, radius=10.0, max_fs=20.0):
    """Ribbon with tails and a large, auto-fitted Cinzel caption."""
    W, H = 300, 420
    mid = (y0 + y1) / 2.0
    tail = 14.0
    for sgn in (-1, 1):
        xa = x0 if sgn == -1 else x1
        xb = xa + sgn * tail
        xm = xa + sgn * 8.0
        c.polygon(
            [(xa, y0 + 7), (xb, y0 + 7), (xm, mid), (xb, y1 - 7), (xa, y1 - 7)],
            fill=bg,
            outline=line,
            width=1.1,
        )
    c.rect((x0, y0, x1, y1), fill=bg, outline=line, width=1.2, radius=radius)
    f = fit_cinzel_font(text, max_fs, (x1 - x0) - 18.0, weight=800)
    c.text((W / 2, mid - 0.5), text, f, fg, anchor="mm")


def draw_ribbon_label(c, text, sub=None, dark=False, suit_key="spades"):
    accent = SUIT_ACCENTS.get(suit_key, GOLD)
    if dark:
        bg = rgb((12, 11, 20), 222)
        fg = rgb((248, 224, 164), 255)
        line = rgb(accent, 190)
    else:
        bg = rgb(SUIT_COLORS[suit_key], 235)
        fg = rgb((250, 232, 188), 255)
        line = rgb(GOLD_LIGHT, 190)
    # Tall, wide ribbon so the no-longer-tiny caption stays legible even when
    # the card is scaled down to a hand fan or discard thumbnail.
    _draw_ribbon(c, text, bg, fg, line, 28.0, 272.0, 354.0, 396.0, max_fs=20.0)
    if sub:
        pass


def draw_pip_layout(c, rank_num, suit_key, aura=None):
    # positions normalized in an area around x 76..224, y 94..340
    layouts = {
        2: [(0.5, 0.14), (0.5, 0.86)],
        3: [(0.5, 0.14), (0.5, 0.5), (0.5, 0.86)],
        4: [(0.27, 0.14), (0.73, 0.14), (0.27, 0.86), (0.73, 0.86)],
        5: [(0.27, 0.14), (0.73, 0.14), (0.5, 0.5), (0.27, 0.86), (0.73, 0.86)],
        6: [(0.27, 0.13), (0.73, 0.13), (0.27, 0.5), (0.73, 0.5), (0.27, 0.87), (0.73, 0.87)],
        7: [(0.27, 0.13), (0.73, 0.13), (0.5, 0.31), (0.27, 0.5), (0.73, 0.5), (0.27, 0.87), (0.73, 0.87)],
        8: [(0.27, 0.12), (0.73, 0.12), (0.5, 0.3), (0.27, 0.5), (0.73, 0.5), (0.5, 0.7), (0.27, 0.88), (0.73, 0.88)],
        9: [(0.27, 0.1), (0.73, 0.1), (0.27, 0.37), (0.73, 0.37), (0.5, 0.5), (0.27, 0.63), (0.73, 0.63), (0.27, 0.9), (0.73, 0.9)],
        10: [(0.27, 0.1), (0.73, 0.1), (0.27, 0.3), (0.73, 0.3), (0.5, 0.28), (0.27, 0.7), (0.73, 0.7), (0.5, 0.72), (0.27, 0.9), (0.73, 0.9)],
    }
    pts = layouts[rank_num]
    area_x0, area_x1, area_y0, area_y1 = 80, 220, 98, 342
    col = SUIT_COLORS[suit_key]
    # aura/ring for magic pips
    if aura is not None:
        ring_col = aura
        g = Canvas(c.w, c.h)
        g.circle(150, 220, 86, fill=rgb(ring_col, 40))
        c.paste(g.blur(16))
        cx, cy = 150, 220
        for r, w, a in [(94, 1.5, 110), (84, 0.9, 90), (52, 1.0, 80)]:
            c.circle(cx, cy, r, outline=rgb(ring_col, a), width=w)
        # tiny diamonds on ring
        for i in range(12):
            ang = 2 * math.pi * i / 12
            diamond(c, cx + 94 * math.cos(ang), cy + 94 * math.sin(ang), 2.6, rgb(ring_col, 150))
        # triangle / star
        for k in range(2):
            tri = [(cx + 84 * math.cos(-math.pi / 2 + k * math.pi / 3 + 2 * math.pi * i / 3), cy + 84 * math.sin(-math.pi / 2 + k * math.pi / 3 + 2 * math.pi * i / 3)) for i in range(3)]
            c.polygon(tri, outline=rgb(ring_col, 85), width=1.1)
    else:
        # subtle watermark circle
        c.circle(150, 220, 84, outline=rgb(SUIT_COLORS[suit_key], 30), width=1.2)
    size = 42 if len(pts) <= 5 else 38 if len(pts) <= 8 else 34
    for i, (nx, ny) in enumerate(pts):
        x = area_x0 + nx * (area_x1 - area_x0)
        y = area_y0 + ny * (area_y1 - area_y0)
        rot = math.pi if ny > 0.55 else 0.0
        # drop shadow
        draw_suit(c, suit_key, x + 1.6, y + 2.2, size, rgb((40, 22, 12), 45), rot=rot)
        draw_suit(c, suit_key, x, y, size, rgb(col, 255), outline=rgb(mix(col, (0, 0, 0), 0.35), 180), rot=rot, hi=rgb((255, 255, 255), 70))
    return pts


def draw_arch(c, suit_key, accent):
    """Gothic arch panel behind court art."""
    pts_top = []
    # pointed arch from (64, 322) up to apex (150, 74) and down (236, 322)
    left_curve = [(64, 322), (64, 186), (74, 138), (100, 106), (150, 74)]
    right_curve = [(150, 74), (200, 106), (226, 138), (236, 186), (236, 322)]
    # smooth quadratic-ish arch by sampling beziers
    def quad(p0, p1, p2, n=16):
        return [((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t ** 2 * p2[0], (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t ** 2 * p2[1]) for t in [i / n for i in range(n + 1)]]
    arch = quad((64, 210), (68, 118), (150, 74)) + quad((150, 74), (232, 118), (236, 210), 16)[1:] + [(236, 322), (64, 322)]
    # glow
    g = Canvas(c.w, c.h)
    g.polygon(arch, fill=rgb(accent, 45))
    c.paste(g.blur(12))
    base_col = mix(SUIT_COLORS[suit_key], (18, 14, 22), 0.35)
    c.polygon(arch, fill=rgb(base_col, 232))
    # inner arch
    arch2 = quad((73, 300), (77, 127), (150, 86)) + quad((150, 86), (223, 127), (227, 300), 16)[1:] + [(227, 318), (73, 318)]
    c.polygon(arch2, fill=rgb(mix(base_col, accent, 0.20), 255), outline=rgb(GOLD, 205), width=1.9)
    # rays from bottom center
    for i in range(9):
        ang = math.pi + math.pi * i / 8
        x1 = 150 + 72 * math.cos(ang)
        y1 = 226 + 86 * math.sin(ang)
        c.line([(150, 226), (x1, y1)], rgb(accent, 42), 1.3)
    # stars
    rng = random.Random(9)
    for _ in range(16):
        x, y = rng.uniform(84, 216), rng.uniform(100, 220)
        c.circle(x, y, rng.uniform(0.7, 1.6), fill=rgb(GOLD_LIGHT, rng.randint(80, 190)))
    # bottom banner shelf
    c.line([(72, 320), (228, 320)], rgb(GOLD, 180), 1.5)


def shade_face(c, cx, cy, rx, ry, base=(233, 202, 164), side=(178, 132, 94), dark=(84, 50, 34)):
    # face oval with side shadow
    c.ellipse((cx - rx, cy - ry, cx + rx, cy + ry), fill=rgb(base, 255), outline=rgb(dark, 230), width=1.8)
    c.ellipse((cx + rx * 0.25, cy - ry * 0.94, cx + rx * 0.97, cy + ry * 0.96), fill=rgb(side, 70))
    # cheek
    c.ellipse((cx - rx * 0.72, cy + ry * 0.12, cx - rx * 0.28, cy + ry * 0.42), fill=rgb((220, 130, 110), 42))


def draw_jack(c, suit_key):
    accent = SUIT_ACCENTS[suit_key]
    draw_arch(c, suit_key, accent)
    # shoulders / tunic in harlequin diamonds
    body = [(86, 324), (94, 270), (122, 252), (150, 244), (178, 252), (206, 270), (214, 324)]
    c.polygon(body, fill=rgb(mix(SUIT_COLORS[suit_key], (40, 30, 50), 0.25), 255), outline=rgb((28, 20, 26), 255), width=2.0)
    # clip diamonds by drawing inside body region manually
    for iy, yy in enumerate(range(262, 326, 18)):
        for ix, xx in enumerate(range(80, 226, 20)):
            if 82 < xx < 218:
                col = rgb(CRIMSON, 220) if (ix + iy) % 2 == 0 else rgb(GOLD, 215)
                # tiny harlequin diamond only if within body triangle
                if abs(xx - 150) < (yy - 232) * 1.25:
                    diamond(c, xx, yy, 7.5, rgb(mix(col, (30, 20, 30), 0.15), 220))
    # ruff collar scallops
    for i in range(7):
        x = 108 + i * 14
        c.circle(x, 248 - abs(3 - i) * -1.2, 9.0, fill=rgb((238, 214, 164), 255), outline=rgb((72, 44, 26), 240), width=1.4)
    # neck
    c.rect((139, 224, 161, 250), fill=rgb((206, 168, 128), 255), outline=rgb((84, 50, 34), 230), width=1.6, radius=4)
    # face
    shade_face(c, 150, 194, 27, 33)
    # ears
    c.ellipse((117, 186, 128, 204), fill=rgb((214, 176, 136), 255), outline=rgb((84, 50, 34), 220), width=1.3)
    c.ellipse((172, 186, 183, 204), fill=rgb((196, 156, 116), 255), outline=rgb((84, 50, 34), 220), width=1.3)
    # hair tufts
    for sx in (-1, 1):
        c.polygon([(150 + sx * 22, 172), (150 + sx * 37, 190), (150 + sx * 38, 218), (150 + sx * 28, 204), (150 + sx * 24, 186)], fill=rgb((86, 52, 30), 255))
    # eyes, brows, nose, grin
    for sx in (-1, 1):
        c.ellipse((150 + sx * 12 - 6, 188, 150 + sx * 12 + 6, 196), fill=rgb((248, 238, 214), 255))
        c.circle(150 + sx * 12 + 1.5, 192, 2.6, fill=rgb((42, 28, 22), 255))
        c.line([(150 + sx * 7, 183), (150 + sx * 20, 180)], rgb((68, 40, 26), 255), 2.2)
    c.line([(150, 192), (146, 206), (152, 207)], rgb((120, 78, 54), 220), 1.8)
    c.arc((136, 202, 164, 220), 20, 160, rgb((110, 38, 36), 240), 2.2)
    # jester hat: three floppy points with bells
    hat_col = mix(CRIMSON, SUIT_COLORS[suit_key], 0.25)
    hat_alt = mix(GOLD, (200, 120, 40), 0.3)
    pts1 = [(124, 180), (100, 140), (72, 118), (88, 152), (100, 170), (116, 174)]
    pts2 = [(140, 176), (150, 126), (150, 92), (164, 128), (160, 176)]
    pts3 = [(176, 180), (200, 140), (228, 118), (212, 152), (200, 170), (184, 174)]
    for pts, col in [(pts1, hat_col), (pts3, hat_col), (pts2, hat_alt)]:
        c.polygon(pts, fill=rgb(col, 255), outline=rgb((38, 24, 24), 255), width=2.0)
    # headband
    c.ellipse((116, 164, 184, 184), fill=rgb(GOLD, 240), outline=rgb((54, 34, 18), 255), width=2.0)
    c.ellipse((123, 169, 177, 178), fill=rgb(mix(GOLD, (90, 60, 20), 0.22), 255))
    # bells
    for bx, by in [(71, 116), (150, 89), (229, 116)]:
        c.line([(bx + (6 if bx < 150 else -6 if bx > 150 else 0), by + 16), (bx, by + 5)], rgb(GOLD, 230), 2.2)
        c.circle(bx, by, 9.0, fill=rgb(GOLD_LIGHT, 255), outline=rgb((80, 52, 20), 255), width=1.8)
        c.line([(bx - 6, by + 2), (bx + 6, by + 2)], rgb((96, 60, 24), 230), 1.4)
        c.circle(bx, by + 4, 2.2, fill=rgb((60, 36, 18), 255))
    # tiny staff / motif at bottom corners
    draw_suit(c, suit_key, 100, 294, 22, rgb(GOLD_LIGHT, 220))
    draw_suit(c, suit_key, 200, 294, 22, rgb(GOLD_LIGHT, 220))


def draw_queen(c, suit_key, spade_queen=False):
    accent = SUIT_ACCENTS[suit_key]
    if spade_queen:
        # special dark royal palette
        draw_arch(c, "spades", (196, 160, 80))
        # override arch interior darker wine
        c.rect((76, 250, 224, 318), fill=rgb((24, 16, 26), 160))
        gown = (72, 22, 42)
        gown2 = (140, 36, 48)
        hair = (24, 18, 24)
        crown_col = (206, 168, 74)
    else:
        draw_arch(c, suit_key, accent)
        gown = mix(SUIT_COLORS[suit_key], (120, 80, 130), 0.2)
        gown2 = mix(SUIT_COLORS[suit_key], (240, 210, 160), 0.3)
        hair = (92, 54, 30) if suit_key in ("hearts", "diamonds") else (38, 26, 24)
        crown_col = GOLD
    # gown / shoulders
    body = [(84, 324), (94, 280), (114, 264), (150, 252), (186, 264), (206, 280), (216, 324)]
    c.polygon(body, fill=rgb(gown, 255), outline=rgb((28, 20, 26), 255), width=2.1)
    # neckline & trim
    c.polygon([(126, 260), (150, 304), (174, 260)], fill=rgb(mix(gown, (240, 212, 160), 0.25), 255), outline=rgb(GOLD, 220), width=1.6)
    c.line([(150, 304), (150, 324)], rgb(GOLD, 180), 1.8)
    for i in range(4):
        c.line([(92 + i * 2, 292 + i * 9), (128 + i * 2, 284 + i * 9)], rgb(GOLD, 120), 1.3)
        c.line([(208 - i * 2, 292 + i * 9), (172 - i * 2, 284 + i * 9)], rgb(GOLD, 120), 1.3)
    # neck
    c.rect((140, 226, 160, 258), fill=rgb((226, 192, 152), 255), outline=rgb((84, 50, 34), 230), width=1.5)
    c.polygon([(136, 240), (164, 240), (158, 250), (142, 250)], fill=rgb((214, 174, 132), 255))
    # long hair behind shoulders
    for sx in (-1, 1):
        c.polygon([(150 + sx * 26, 158), (150 + sx * 48, 180), (150 + sx * 50, 248), (150 + sx * 38, 270), (150 + sx * 25, 242), (150 + sx * 30, 190)], fill=rgb(hair, 255), outline=rgb((24, 16, 18), 220), width=1.8)
    # face
    if spade_queen:
        shade_face(c, 150, 188, 25, 33, base=(222, 206, 196), side=(138, 112, 124), dark=(40, 26, 40))
    else:
        shade_face(c, 150, 188, 25, 33, base=(240, 210, 178), side=(190, 144, 112), dark=(84, 50, 34))
    # hair front framing face
    c.polygon([(124, 166), (150, 152), (176, 166), (186, 196), (174, 180), (150, 170), (126, 180), (114, 196)], fill=rgb(hair, 255), outline=rgb((24, 16, 18), 200), width=1.4)
    # eyes with kohl
    for sx in (-1, 1):
        ex = 150 + sx * 11
        c.ellipse((ex - 7, 184, ex + 7, 193), fill=rgb((244, 236, 220), 255), outline=rgb((40, 26, 30), 240), width=1.4)
        c.circle(ex + sx * 1.2, 188.5, 3.4, fill=rgb((64, 108, 120) if spade_queen else (56, 72, 46), 255))
        c.circle(ex + sx * 1.2, 188.5, 1.4, fill=rgb((14, 12, 14), 255))
        c.circle(ex - 1.5, 187, 0.9, fill=rgb((255, 255, 255), 220))
        c.line([(ex - 8, 186 + sx * 0), (ex - 12 * 1, 182)] if sx == -1 else [(ex + 8, 186), (ex + 12, 182)], rgb((30, 20, 24), 240), 1.8)
        c.line([(ex - 7, 179), (ex + 7, 176 + sx * 0.2)], rgb((64, 38, 28), 240), 1.6)
    # nose & lips
    c.line([(150, 189), (147, 201), (152, 203)], rgb((126, 82, 64), 200), 1.5)
    c.polygon([(142, 210), (150, 208), (158, 210), (150, 216)], fill=rgb((150, 32, 46), 245), outline=rgb((80, 20, 26), 220), width=1.0)
    # earrings
    for sx in (-1, 1):
        c.circle(150 + sx * 26, 206, 3.2, fill=rgb(GOLD_LIGHT, 250), outline=rgb((80, 52, 20), 220), width=1.0)
        c.circle(150 + sx * 26, 214, 2.2, fill=rgb((60, 130, 220) if spade_queen else (150, 30, 40), 240))
    # crown
    if spade_queen:
        # black iron crown with crimson jewels and a tiny skull motif
        cc = (34, 28, 40)
        c.polygon([(120, 162), (114, 130), (131, 144), (150, 116), (169, 144), (186, 130), (180, 162)], fill=rgb(cc, 255), outline=rgb(GOLD, 245), width=2.2)
        c.ellipse((118, 154, 182, 170), fill=rgb(mix(cc, GOLD, 0.25), 255), outline=rgb(GOLD, 240), width=1.8)
        for bx, by, col in [(132, 160, (174, 32, 44)), (150, 158, (200, 46, 52)), (168, 160, (174, 32, 44)), (150, 134, (90, 150, 230))]:
            c.circle(bx, by, 4.0, fill=rgb(col, 250), outline=rgb((20, 12, 18), 230), width=1.0)
        for bx, by in [(114, 130), (150, 116), (186, 130)]:
            c.circle(bx, by, 3.2, fill=rgb(GOLD_LIGHT, 250))
    else:
        c.polygon([(121, 162), (112, 124), (131, 141), (150, 108), (169, 141), (188, 124), (179, 162)], fill=rgb(crown_col, 255), outline=rgb((76, 48, 18), 255), width=2.1)
        c.ellipse((119, 154, 181, 169), fill=rgb(mix(crown_col, (90, 58, 20), 0.25), 255), outline=rgb((70, 42, 16), 240), width=1.8)
        for bx, by, col in [(132, 160, accent), (150, 158, mix(SUIT_COLORS[suit_key], (200, 40, 60), 0.5)), (168, 160, accent), (150, 132, accent)]:
            c.circle(bx, by, 3.6, fill=rgb(col, 250), outline=rgb((40, 24, 14), 230), width=1.0)
        for bx, by in [(112, 124), (150, 108), (188, 124)]:
            c.circle(bx, by, 3.2, fill=rgb(GOLD_LIGHT, 255), outline=rgb((76, 48, 18), 240), width=1.0)
    # hand holding a small orb of suit energy (bottom center-left)
    ocx, ocy = 150, 302
    g = Canvas(c.w, c.h)
    g.circle(ocx, ocy, 20, fill=rgb(accent if not spade_queen else (180, 40, 54), 130))
    c.paste(g.blur(9))
    c.circle(ocx, ocy, 12.5, fill=rgb((24, 34, 78) if spade_queen else mix(SUIT_COLORS[suit_key], (240, 230, 210), 0.25), 255), outline=rgb(GOLD_LIGHT, 240), width=1.8)
    draw_suit(c, "spades", ocx, ocy, 17, rgb((246, 224, 160), 250) if spade_queen else rgb(GOLD_LIGHT, 240))


def draw_king(c, suit_key):
    accent = SUIT_ACCENTS[suit_key]
    draw_arch(c, suit_key, accent)
    # heavy robe
    robe = mix(SUIT_COLORS[suit_key], (30, 24, 36), 0.15)
    body = [(78, 324), (88, 278), (112, 258), (150, 248), (188, 258), (212, 278), (222, 324)]
    c.polygon(body, fill=rgb(robe, 255), outline=rgb((24, 18, 24), 255), width=2.2)
    # fur collar
    for i in range(9):
        ang = math.pi + math.pi * i / 8
        x = 150 + 64 * math.cos(ang)
        y = 266 - 14 * math.sin(ang)
        c.circle(x, y, 10.5, fill=rgb((226, 206, 168), 255), outline=rgb((78, 52, 30), 235), width=1.4)
        c.circle(x + 2, y + 2, 4.5, fill=rgb((176, 148, 108), 160))
    # robe trim
    for i in range(5):
        c.line([(104 + i * 3, 284 + i * 8), (140 + i * 2, 282 + i * 8)], rgb(GOLD, 150), 1.4)
        c.line([(196 - i * 3, 284 + i * 8), (160 - i * 2, 282 + i * 8)], rgb(GOLD, 150), 1.4)
    # neck
    c.rect((138, 226, 162, 256), fill=rgb((206, 168, 128), 255), outline=rgb((84, 50, 34), 230), width=1.5)
    # face
    shade_face(c, 150, 190, 28, 33, base=(226, 192, 152), side=(176, 132, 96))
    # hair sides
    for sx in (-1, 1):
        c.polygon([(150 + sx * 24, 174), (150 + sx * 38, 190), (150 + sx * 36, 216), (150 + sx * 28, 206), (150 + sx * 26, 186)], fill=rgb((82, 62, 48), 255))
    # eyes / brows
    for sx in (-1, 1):
        c.ellipse((150 + sx * 12 - 7, 186, 150 + sx * 12 + 7, 193), fill=rgb((244, 234, 212), 255), outline=rgb((50, 32, 24), 230), width=1.3)
        c.circle(150 + sx * 12 + sx * 1, 189.5, 2.8, fill=rgb((44, 30, 24), 255))
        c.line([(150 + sx * 5, 180), (150 + sx * 21, 183 + sx * 0.5)], rgb((228, 220, 202), 240), 3.2)
    # nose
    c.line([(150, 188), (146, 202), (153, 204)], rgb((120, 78, 56), 220), 1.8)
    # beard
    beard = [(122, 198), (132, 202), (145, 200), (150, 206), (155, 200), (168, 202), (178, 198), (186, 220), (172, 242), (160, 260), (150, 270), (140, 260), (128, 242), (114, 220)]
    c.polygon(beard, fill=rgb((206, 196, 176), 255), outline=rgb((92, 74, 58), 240), width=1.8)
    for i in range(-3, 4):
        c.line([(150 + i * 7, 214), (150 + i * 5.2, 250 - abs(i) * 3)], rgb((146, 128, 108), 120), 1.2)
    # moustache
    c.polygon([(150, 206), (134, 200), (124, 208), (140, 212), (150, 210)], fill=rgb((220, 212, 194), 255), outline=rgb((92, 74, 58), 200), width=1.0)
    c.polygon([(150, 206), (166, 200), (176, 208), (160, 212), (150, 210)], fill=rgb((220, 212, 194), 255), outline=rgb((92, 74, 58), 200), width=1.0)
    c.line([(140, 217), (160, 217)], rgb((112, 56, 44), 230), 2.0)
    # crown (tall)
    crown = [(119, 166), (110, 119), (130, 136), (140, 104), (150, 124), (160, 104), (170, 136), (190, 119), (181, 166)]
    c.polygon(crown, fill=rgb(GOLD, 255), outline=rgb((72, 44, 16), 255), width=2.3)
    c.ellipse((117, 156, 183, 174), fill=rgb(mix(GOLD, (90, 58, 20), 0.25), 255), outline=rgb((68, 40, 14), 245), width=2.0)
    for i, (bx, col) in enumerate([(131, accent), (141, (150, 32, 40)), (150, SUIT_COLORS[suit_key]), (159, (150, 32, 40)), (169, accent)]):
        if i % 2 == 0:
            diamond(c, bx, 164, 4.4, rgb(col if col != accent else GOLD_LIGHT, 250), rgb((60, 36, 18), 230))
        else:
            c.circle(bx, 164, 3.6, fill=rgb(col, 250), outline=rgb((40, 24, 14), 230), width=1.0)
    c.circle(150, 164, 5.2, fill=rgb(accent, 250), outline=rgb((60, 36, 18), 240), width=1.2)
    for bx, by in [(110, 119), (140, 104), (160, 104), (190, 119)]:
        c.circle(bx, by, 3.4, fill=rgb(GOLD_LIGHT, 255), outline=rgb((72, 44, 16), 240), width=1.0)
    # scepter at right
    c.line([(205, 264), (198, 322)], rgb((72, 48, 26), 255), 3.2)
    c.circle(207, 252, 9.5, fill=rgb(GOLD_LIGHT, 255), outline=rgb((72, 44, 16), 240), width=1.8)
    draw_suit(c, suit_key, 207, 252, 13, rgb(SUIT_COLORS[suit_key], 255))


# ----------------------------------------------------------------------------
# The Court: every Jack, Queen and King gets its own special dark card, palette
# and illustrated scene (Cursed Queen keeps her own special path in make_card).
# ----------------------------------------------------------------------------
COURT_META = {
    (10, "spades"): {"label": "JACK'S GUESS", "tint": (50, 56, 110), "glow": (116, 170, 255)},
    (12, "spades"): {"label": "KING'S HEX", "tint": (42, 34, 70), "glow": (96, 224, 172)},
    (10, "hearts"): {"label": "JACK'S VOW", "tint": (106, 34, 48), "glow": (255, 154, 146)},
    (11, "hearts"): {"label": "QUEEN'S MERCY", "tint": (126, 64, 62), "glow": (255, 214, 148)},
    (12, "hearts"): {"label": "KING'S GIFT", "tint": (100, 34, 40), "glow": (255, 190, 98)},
    (10, "diamonds"): {"label": "JACK'S WINDFALL", "tint": (18, 76, 72), "glow": (255, 208, 86)},
    (11, "diamonds"): {"label": "QUEEN'S GAZE", "tint": (18, 52, 104), "glow": (92, 214, 240)},
    (12, "diamonds"): {"label": "KING'S RANSOM", "tint": (72, 40, 88), "glow": (255, 186, 82)},
    (10, "clubs"): {"label": "JACK'S SHAKEDOWN", "tint": (34, 64, 42), "glow": (238, 168, 84)},
    (11, "clubs"): {"label": "QUEEN'S COMMAND", "tint": (14, 76, 54), "glow": (255, 194, 84)},
    (12, "clubs"): {"label": "KING'S STANDARD", "tint": (36, 48, 58), "glow": (255, 172, 74)},
}


def court_canvas(tint):
    """Dark, richly tinted card canvas for a unique court card."""
    import numpy as np
    c, W, H = card_canvas(is_dark=True)
    arr = np.asarray(c.img).astype(np.float32)
    yy = np.linspace(1.12, 0.66, H * S, dtype=np.float32)[:, None, None]
    tint_arr = np.array(tint, dtype=np.float32)[None, None, :] * yy
    arr[..., :3] = np.clip(arr[..., :3] * 0.48 + tint_arr * 0.56, 0, 255)
    c.img = Image.fromarray(arr.astype(np.uint8)).convert("RGBA")
    c.d = ImageDraw.Draw(c.img, "RGBA")
    return c, W, H


def _glow(c, blur, fn):
    g = Canvas(c.w, c.h)
    fn(g)
    c.paste(g.blur(blur))


def _star(c, cx, cy, r, fill, inner=0.30):
    c.polygon(four_point_star(cx, cy, r, inner), fill=fill)


def _heart(c, cx, cy, size, fill=None, outline=None, width=1.3, rot=0.0):
    for poly in suit_points("hearts", cx, cy, size, rot):
        c.polygon(poly, fill=fill, outline=outline, width=width)


def _spade(c, cx, cy, size, fill, outline=None, width=1.3, rot=0.0):
    for poly in suit_points("spades", cx, cy, size, rot):
        c.polygon(poly, fill=fill, outline=outline, width=width)


def _club(c, cx, cy, size, fill, outline=None, width=1.3, rot=0.0):
    for poly in suit_points("clubs", cx, cy, size, rot):
        c.polygon(poly, fill=fill, outline=outline, width=width)


def _coin(c, cx, cy, r, face=(245, 202, 88), rim=(120, 78, 26), hi=(255, 240, 176), alpha=255, mark=True):
    c.circle(cx, cy, r, fill=rgb(mix(rim, (20, 12, 8), 0.25), alpha), outline=rgb((36, 22, 10), alpha), width=max(1.0, r * 0.14))
    c.circle(cx, cy, r * 0.82, fill=rgb(face, alpha), outline=rgb(rim, alpha), width=max(0.8, r * 0.09))
    if mark:
        c.circle(cx, cy, r * 0.5, outline=rgb(rim, int(alpha * 0.8)), width=0.9)
        c.polygon(four_point_star(cx, cy, r * 0.46, 0.34), fill=rgb(hi, alpha))
    c.ellipse((cx - r * 0.55, cy - r * 0.62, cx - r * 0.15, cy - r * 0.30), fill=rgb(hi, int(alpha * 0.5)))


def _mini_card(c, cx, cy, w, h, rot_deg, face, border, mark=None):
    r = math.radians(rot_deg)

    def tr(px, py, s=1.0):
        return (cx + (px * s) * math.cos(r) - (py * s) * math.sin(r), cy + (px * s) * math.sin(r) + (py * s) * math.cos(r))

    corners = [(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)]
    pts = [tr(x, y) for x, y in corners]
    c.polygon(pts, fill=rgb(face, 255), outline=rgb(border, 255), width=1.7)
    inner = [tr(x, y, 0.78) for x, y in corners]
    c.polygon(inner, outline=rgb(border, 190), width=0.9)
    if mark is not None:
        c.polygon(four_point_star(cx, cy, min(w, h) * 0.22, 0.32), fill=rgb(mark, 245))


def _eye(c, cx, cy, w, h, iris, lid=(22, 20, 30), sclera=(246, 240, 224), glow=None, glow_blur=9):
    if glow is not None:
        _glow(c, glow_blur, lambda g: g.ellipse((cx - w * 1.15, cy - h * 1.4, cx + w * 1.15, cy + h * 1.4), fill=rgb(glow, 125)))
    pts = []
    for i in range(17):
        t = i / 16
        x = cx - w + 2 * w * t
        pts.append((x, cy - h * (math.sin(math.pi * t) ** 0.9)))
    for i in range(16, -1, -1):
        t = i / 16
        x = cx - w + 2 * w * t
        pts.append((x, cy + h * (math.sin(math.pi * t) ** 0.9)))
    c.polygon(pts, fill=rgb(sclera, 255), outline=rgb(lid, 255), width=2.0)
    c.circle(cx, cy, h * 0.80, fill=rgb(iris, 255), outline=rgb(mix(iris, (10, 12, 20), 0.5), 255), width=1.2)
    c.ellipse((cx - h * 0.30, cy - h * 0.72, cx + h * 0.30, cy + h * 0.72), fill=rgb((12, 12, 18), 255))
    c.circle(cx - h * 0.30, cy - h * 0.30, max(1.2, h * 0.16), fill=rgb((255, 255, 255), 225))
    c.line([(cx - w, cy), (cx - w - 7, cy - 5)], rgb(lid, 255), 2.0)
    c.line([(cx + w, cy), (cx + w + 7, cy - 5)], rgb(lid, 255), 2.0)


def _orb(c, cx, cy, r, inner, outer, glow=None, glow_r=None):
    def gfn(g):
        g.circle(cx, cy, glow_r or r * 2.0, fill=rgb(glow or inner, 130))
    _glow(c, 8, gfn)
    c.circle(cx, cy, r, fill=rgb(outer, 255), outline=rgb(mix(outer, (255, 240, 200), 0.55), 240), width=1.8)
    c.circle(cx, cy, r * 0.68, fill=rgb(inner, 255))
    c.ellipse((cx - r * 0.52, cy - r * 0.58, cx - r * 0.12, cy - r * 0.18), fill=rgb((255, 255, 255), 150))


def _court_arch(c, base, glow, trim=GOLD, inner_mix=0.24, stars=14, seed=9):
    def quad(p0, p1, p2, n=16):
        return [((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t ** 2 * p2[0],
                 (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t ** 2 * p2[1]) for t in [i / n for i in range(n + 1)]]

    outer = quad((64, 210), (68, 118), (150, 74)) + quad((150, 74), (232, 118), (236, 210))[1:] + [(236, 322), (64, 322)]
    inner = quad((73, 300), (77, 127), (150, 86)) + quad((150, 86), (223, 127), (227, 300))[1:] + [(227, 318), (73, 318)]
    _glow(c, 12, lambda g: g.polygon(outer + [(236, 322), (64, 322)], fill=rgb(glow, 65)))
    c.polygon(outer, fill=rgb(base, 242))
    c.polygon(inner, fill=rgb(mix(base, glow, inner_mix), 255), outline=rgb(trim, 215), width=1.9)
    for i in range(9):
        ang = math.pi + math.pi * i / 8
        c.line([(150, 232), (150 + 72 * math.cos(ang), 232 + 88 * math.sin(ang))], rgb(glow, 52), 1.4)
    rng = random.Random(seed)
    for _ in range(stars):
        x, y = rng.uniform(86, 214), rng.uniform(94, 228)
        c.circle(x, y, rng.uniform(0.7, 1.6), fill=rgb(mix(trim, (255, 255, 255), 0.4), rng.randint(80, 185)))
    c.line([(72, 320), (228, 320)], rgb(trim, 185), 1.6)


def _jack_face(c, base=(232, 202, 170), side=(178, 136, 106), dark=(82, 50, 36), eye_col=(60, 46, 38), wink_right=False):
    """Neutral smiling Jack face at (150, 194); same geometry as classic Jack."""
    # ears
    c.ellipse((117, 186, 128, 204), fill=rgb(mix(base, (0, 0, 0), 0.06), 255), outline=rgb(dark, 225), width=1.3)
    c.ellipse((172, 186, 183, 204), fill=rgb(side, 255), outline=rgb(dark, 225), width=1.3)
    # hair tufts
    for sx in (-1, 1):
        c.polygon([(150 + sx * 22, 172), (150 + sx * 37, 190), (150 + sx * 38, 218), (150 + sx * 28, 204), (150 + sx * 24, 186)], fill=rgb((84, 52, 32), 255))
    shade_face(c, 150, 194, 27, 33, base=base, side=side, dark=dark)
    for sx in (-1, 1):
        if wink_right and sx == 1:
            c.arc((150 + sx * 12 - 8, 184, 150 + sx * 12 + 8, 197), 200, 340, rgb(dark, 255), 2.4)
            c.line([(150 + sx * 6, 179), (150 + sx * 20, 177)], rgb((68, 40, 26), 255), 2.2)
            continue
        c.ellipse((150 + sx * 12 - 6, 188, 150 + sx * 12 + 6, 196), fill=rgb((248, 238, 214), 255))
        c.circle(150 + sx * 12 + 1.5, 192, 2.7, fill=rgb(eye_col, 255))
        c.circle(150 + sx * 12 + 0.7, 191, 0.9, fill=rgb((255, 255, 255), 225))
        c.line([(150 + sx * 7, 183), (150 + sx * 20, 180)], rgb((68, 40, 26), 255), 2.2)
    c.line([(150, 192), (146, 206), (152, 207)], rgb((120, 78, 54), 220), 1.8)
    c.arc((136, 202, 164, 220), 20, 160, rgb((110, 38, 36), 240), 2.2)


# ---- J♠ · Jack's Guess : the whispering spy --------------------------------

def draw_jack_guess(c):
    blue, glow, trim = (18, 24, 56), (116, 170, 255), (204, 222, 252)
    _court_arch(c, blue, glow, trim=trim, inner_mix=0.22, seed=21)
    _glow(c, 12, lambda g: g.circle(150, 190, 58, fill=rgb((110, 160, 250), 100)))
    c.circle(150, 190, 52, outline=rgb((170, 206, 255), 120), width=1.5)
    c.circle(150, 190, 58, outline=rgb((96, 144, 224), 70), width=1.0)
    for (qx, qy, qs, qa) in [(96, 122, 26, 190), (206, 140, 20, 170), (194, 100, 14, 150)]:
        c.text((qx, qy), "?", font("Cinzel.ttf", qs, 800), rgb((188, 218, 255), qa), anchor="mm", stroke=0.6, stroke_fill=rgb((20, 28, 64), 220))
    _mini_card(c, 88, 166, 20, 28, -20, (32, 44, 86), (150, 186, 246), mark=glow)
    _mini_card(c, 212, 168, 20, 28, 18, (238, 228, 204), (150, 186, 246), mark=glow)
    _star(c, 110, 96, 4.5, rgb((222, 234, 255), 220))
    _star(c, 196, 110, 3.6, rgb((222, 234, 255), 205))
    # tunic
    body = [(84, 324), (92, 276), (118, 256), (150, 246), (182, 256), (208, 276), (216, 324)]
    c.polygon(body, fill=rgb((28, 40, 80), 255), outline=rgb((10, 14, 30), 255), width=2.2)
    for iy, yy in enumerate(range(266, 326, 18)):
        for ix, xx in enumerate(range(80, 226, 20)):
            if 84 < xx < 216 and abs(xx - 150) < (yy - 232) * 1.25:
                col = (168, 190, 228) if (ix + iy) % 2 == 0 else (224, 214, 188)
                diamond(c, xx, yy, 7.5, rgb(mix(col, (24, 34, 66), 0.15), 225))
    for i in range(7):
        x = 108 + i * 14
        c.circle(x, 250 + abs(3 - i) * 1.0, 8.5, fill=rgb((228, 220, 204), 255), outline=rgb((46, 54, 88), 240), width=1.4)
    c.rect((139, 224, 161, 252), fill=rgb((206, 170, 136), 255), outline=rgb((56, 40, 36), 230), width=1.6, radius=4)
    _jack_face(c)
    # indigo domino mask
    mask = [(116, 186), (150, 180), (184, 186), (188, 201), (166, 204), (150, 197), (134, 204), (112, 201)]
    c.polygon(mask, fill=rgb((16, 22, 48), 246), outline=rgb((160, 192, 244), 235), width=1.8)
    for sx in (-1, 1):
        ex = 150 + sx * 12
        c.ellipse((ex - 7, 188, ex + 7, 196), fill=rgb((246, 244, 232), 255), outline=rgb((16, 22, 44), 255), width=1.2)
        c.circle(ex + sx * 1.3, 192, 3.0, fill=rgb((80, 136, 224), 255), outline=rgb((14, 20, 40), 255), width=0.9)
        c.circle(ex + sx * 1.3, 192, 1.2, fill=rgb((14, 16, 28), 255))
    # secretive finger-to-lips hand
    skin, skin_s, ink = (232, 202, 170), (168, 126, 96), (40, 34, 44)
    c.ellipse((166, 204, 190, 222), fill=rgb(skin, 255), outline=rgb(ink, 230), width=1.5)
    c.line([(174, 212), (168, 196)], rgb(ink, 230), 6.0)
    c.line([(174, 212), (168, 196)], rgb(skin, 255), 3.8)
    c.line([(180, 216), (176, 206)], rgb(ink, 230), 4.8)
    c.line([(180, 216), (176, 206)], rgb(skin_s, 255), 2.8)
    # pointed night hood (three jester points, star tips)
    hood, hood2 = (24, 34, 70), (184, 204, 240)
    p1 = [(122, 182), (98, 142), (66, 122), (82, 158), (102, 178), (118, 178)]
    p2 = [(136, 176), (150, 118), (150, 86), (166, 120), (164, 176)]
    p3 = [(178, 182), (202, 142), (234, 122), (218, 158), (198, 178), (182, 178)]
    for pts, col in [(p1, hood), (p3, hood), (p2, (34, 46, 90))]:
        c.polygon(pts, fill=rgb(col, 255), outline=rgb((8, 10, 24), 255), width=2.0)
    c.ellipse((114, 164, 186, 184), fill=rgb((44, 60, 108), 255), outline=rgb(hood2, 240), width=2.0)
    c.ellipse((122, 169, 178, 178), fill=rgb((28, 38, 74), 255))
    for tx, ty in [(66, 120), (150, 84), (234, 120)]:
        _star(c, tx, ty, 6.0, rgb((220, 234, 255), 255))
        c.circle(tx, ty, 2.4, fill=rgb(glow, 255))
    # glowing eye sigil on chest
    diamond(c, 150, 300, 15, rgb((22, 32, 68), 255), rgb((160, 194, 246), 230))
    _eye(c, 150, 300, 9, 5, glow, lid=(220, 234, 255), sclera=(238, 244, 255), glow=glow, glow_blur=6)


# ---- K♠ · King's Hex : the hexer -------------------------------------------

def draw_kings_hex(c):
    base, glow, trim = (14, 14, 32), (96, 224, 172), (156, 230, 198)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.18, seed=31)
    cx, cy, rad = 150, 192, 80
    _glow(c, 8, lambda g: g.circle(cx, cy, rad, outline=rgb(glow, 120), width=4.0))
    for off in (0, 60):
        tri = [(cx + rad * math.cos(math.radians(off + 90 + k * 120)), cy + rad * math.sin(math.radians(off + 90 + k * 120))) for k in range(3)]
        c.polygon(tri, outline=rgb(glow, 150), width=2.0)
    c.circle(cx, cy, rad + 8, outline=rgb(mix(glow, GOLD, 0.4), 105), width=1.2)
    for k in range(16):
        a = 2 * math.pi * k / 16
        r0, r1 = rad + 4, rad + (12 if k % 2 == 0 else 8)
        c.line([(cx + r0 * math.cos(a), cy + r0 * math.sin(a)), (cx + r1 * math.cos(a), cy + r1 * math.sin(a))], rgb(glow, 130), 1.4)
    for (wx, wy, wr) in [(86, 146, 20), (214, 160, 16), (88, 238, 15), (216, 122, 12)]:
        _glow(c, 5, lambda g, wx=wx, wy=wy, wr=wr: g.circle(wx, wy, wr * 0.6, fill=rgb(glow, 95)))
        c.polygon([(wx, wy - wr), (wx + wr * 0.45, wy), (wx + wr * 0.3, wy + wr * 0.55), (wx, wy + wr), (wx - wr * 0.35, wy + wr * 0.5), (wx - wr * 0.45, wy + wr * 0.1)], fill=rgb(mix(glow, (16, 30, 34), 0.35), 185), outline=rgb(glow, 190), width=1.0)
    # robe
    body = [(80, 324), (88, 278), (112, 258), (150, 248), (188, 258), (212, 278), (220, 324)]
    c.polygon(body, fill=rgb((36, 28, 54), 255), outline=rgb((8, 8, 18), 255), width=2.3)
    # high collar wings
    c.polygon([(112, 260), (86, 222), (132, 246)], fill=rgb((48, 36, 70), 255), outline=rgb(trim, 230), width=1.8)
    c.polygon([(188, 260), (214, 222), (168, 246)], fill=rgb((48, 36, 70), 255), outline=rgb(trim, 230), width=1.8)
    c.polygon([(128, 264), (150, 304), (172, 264)], fill=rgb((18, 44, 40), 255), outline=rgb(glow, 195), width=1.6)
    for i in range(4):
        c.line([(94 + i * 2, 294 + i * 8), (128 + i * 2, 286 + i * 8)], rgb(glow, 105), 1.3)
        c.line([(206 - i * 2, 294 + i * 8), (172 - i * 2, 286 + i * 8)], rgb(glow, 105), 1.3)
    c.rect((139, 224, 161, 256), fill=rgb((200, 192, 196), 255), outline=rgb((40, 32, 46), 235), width=1.6)
    # gaunt pale face
    shade_face(c, 150, 192, 27, 33, base=(206, 198, 204), side=(126, 120, 148), dark=(30, 24, 44))
    for sx in (-1, 1):
        c.polygon([(150 + sx * 24, 174), (150 + sx * 38, 190), (150 + sx * 36, 216), (150 + sx * 28, 206), (150 + sx * 26, 188)], fill=rgb((48, 46, 66), 255))
    for sx in (-1, 1):
        ex = 150 + sx * 12
        c.polygon([(ex - 9, 188), (ex + 9, 188), (ex + 7, 198), (ex, 197), (ex - 7, 198)], fill=rgb((26, 26, 40), 255))
        c.ellipse((ex - 6, 189, ex + 6, 196), fill=rgb((220, 242, 226), 255), outline=rgb((12, 18, 24), 255), width=1.0)
        c.circle(ex + sx * 1, 192.5, 2.7, fill=rgb(glow, 255))
        c.circle(ex + sx * 1, 192.5, 1.1, fill=rgb((8, 14, 16), 255))
        c.line([(ex - 8, 183 + sx * 1), (ex + 9, 179 - sx * 1.5)], rgb((24, 22, 34), 255), 2.6)
    # cheek hollows + nose
    c.arc((126, 198, 140, 220), 290, 80, rgb((90, 84, 112), 150), 1.3)
    c.arc((160, 198, 174, 220), 100, 250, rgb((90, 84, 112), 150), 1.3)
    c.line([(150, 191), (145, 204), (152, 205)], rgb((104, 92, 112), 230), 1.8)
    # dark goatee with teal edge
    beard = [(128, 200), (140, 203), (150, 207), (160, 203), (172, 200), (180, 224), (166, 248), (150, 278), (134, 248), (120, 224)]
    c.polygon(beard, fill=rgb((34, 34, 52), 255), outline=rgb((118, 180, 160), 180), width=1.8)
    for i in range(-2, 3):
        c.line([(150 + i * 7, 218), (150 + i * 4, 256 - abs(i) * 5)], rgb((104, 168, 152), 110), 1.2)
    c.line([(138, 214), (162, 214)], rgb((16, 16, 26), 255), 2.2)
    # black iron crown with jagged spires
    crown = [(119, 166), (106, 116), (129, 138), (138, 96), (150, 122), (162, 96), (171, 138), (194, 116), (181, 166)]
    c.polygon(crown, fill=rgb((24, 22, 38), 255), outline=rgb(trim, 245), width=2.3)
    c.ellipse((117, 156, 183, 174), fill=rgb((40, 34, 58), 255), outline=rgb(trim, 238), width=2.0)
    for bx in (132, 150, 168):
        diamond(c, bx, 164, 4.2 if bx != 150 else 5.4, rgb(glow if bx == 150 else (58, 150, 128), 250), rgb((10, 16, 16), 240))
    for bx, by in [(106, 116), (138, 96), (162, 96), (194, 116)]:
        c.circle(bx, by, 3.4, fill=rgb(trim, 255), outline=rgb((20, 26, 30), 240), width=1.0)
    # third-eye sigil between brows
    _glow(c, 4, lambda g: g.circle(150, 177, 8, fill=rgb(glow, 160)))
    diamond(c, 150, 177, 4.2, rgb((214, 255, 236), 255), rgb(glow, 255))
    # glowing hex orb cradled in front
    _orb(c, 150, 300, 15.5, (22, 62, 54), (20, 30, 38), glow=glow, glow_r=30)
    c.circle(150, 300, 11.5, outline=rgb(glow, 230), width=1.4)
    for off in (0, 60):
        tri = [(150 + 8.5 * math.cos(math.radians(off + 90 + k * 120)), 300 + 8.5 * math.sin(math.radians(off + 90 + k * 120))) for k in range(3)]
        c.polygon(tri, outline=rgb((190, 255, 228), 240), width=1.1)
    c.ellipse((128, 304, 144, 320), fill=rgb((198, 190, 198), 255), outline=rgb((34, 28, 44), 235), width=1.5)
    c.ellipse((156, 304, 172, 320), fill=rgb((166, 158, 176), 255), outline=rgb((34, 28, 44), 235), width=1.5)


# ---- J♥ · Jack's Vow : the oathbound troubadour ----------------------------

def draw_jacks_vow(c):
    base, glow, trim = (44, 14, 28), (255, 150, 146), (255, 216, 166)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.24, seed=41)
    _glow(c, 12, lambda g: g.circle(150, 188, 56, fill=rgb((255, 142, 130), 112)))
    c.circle(150, 188, 54, outline=rgb((255, 206, 174), 130), width=1.5)
    for (hx, hy, hs, rot, a) in [(82, 128, 18, -18, 200), (218, 122, 16, 16, 190), (72, 200, 12, -8, 150), (228, 196, 13, 10, 150), (96, 246, 10, -12, 130), (206, 250, 10, 12, 130)]:
        _heart(c, hx, hy, hs, fill=rgb((255, 148, 150), a), outline=rgb((255, 224, 188), min(230, a + 20)), width=1.2, rot=math.radians(rot))
    _star(c, 112, 102, 4.2, rgb((255, 234, 204), 215))
    _star(c, 194, 104, 3.4, rgb((255, 234, 204), 200))
    # tunic: crimson with cream/gold diamonds
    body = [(84, 324), (92, 276), (118, 256), (150, 246), (182, 256), (208, 276), (216, 324)]
    c.polygon(body, fill=rgb((116, 26, 44), 255), outline=rgb((34, 12, 20), 255), width=2.2)
    for iy, yy in enumerate(range(266, 326, 18)):
        for ix, xx in enumerate(range(80, 226, 20)):
            if 84 < xx < 216 and abs(xx - 150) < (yy - 232) * 1.25:
                col = (242, 204, 158) if (ix + iy) % 2 == 0 else (250, 228, 190)
                diamond(c, xx, yy, 7.5, rgb(mix(col, (118, 24, 42), 0.14), 232))
    # ribbon sash
    c.line([(90, 284), (150, 314), (210, 284)], rgb((250, 212, 152), 210), 3.0)
    for i in range(7):
        x = 108 + i * 14
        c.circle(x, 250 + abs(3 - i) * 1.0, 8.5, fill=rgb((250, 230, 198), 255), outline=rgb((104, 46, 30), 240), width=1.4)
    c.rect((139, 224, 161, 252), fill=rgb((222, 184, 148), 255), outline=rgb((84, 50, 34), 230), width=1.6, radius=4)
    _jack_face(c, base=(238, 208, 176), side=(186, 142, 110), dark=(84, 50, 34), eye_col=(96, 62, 40))
    # warm auburn curls framing the cheeks
    for sx in (-1, 1):
        for k in range(3):
            cxh = 150 + sx * (29 + k * 2)
            c.circle(cxh, 180 + k * 15, 11 - k * 1.5, fill=rgb((112, 58, 34), 255), outline=rgb((54, 26, 18), 230), width=1.3)
    # soft crimson troubadour cap with gold band
    cap = [(118, 168), (124, 132), (146, 112), (170, 120), (186, 144), (184, 168), (150, 158)]
    c.polygon(cap, fill=rgb((128, 28, 48), 255), outline=rgb((44, 14, 22), 255), width=2.2)
    c.ellipse((114, 164, 188, 184), fill=rgb((152, 34, 54), 255), outline=rgb(trim, 235), width=2.0)
    c.ellipse((124, 170, 178, 179), fill=rgb((244, 206, 150), 235))
    # sweeping cream feather
    feather = [(172, 148), (188, 116), (220, 88), (232, 92), (214, 122), (192, 150), (178, 158)]
    c.polygon(feather, fill=rgb((246, 230, 200), 255), outline=rgb((112, 70, 40), 230), width=1.8)
    c.line([(176, 152), (224, 94)], rgb((190, 140, 86), 220), 1.8)
    for i in range(4):
        c.line([(192 + i * 7, 132 - i * 8), (204 + i * 6, 128 - i * 8)], rgb((196, 152, 104), 180), 1.2)
    _heart(c, 178, 166, 11, fill=rgb((255, 226, 168), 255), outline=rgb((120, 30, 40), 255), width=1.2)
    # glowing heart pledge cradled at the chest
    _glow(c, 9, lambda g: g.circle(150, 300, 26, fill=rgb((255, 160, 140), 135)))
    _heart(c, 150, 299, 28, fill=rgb((238, 70, 82), 255), outline=rgb((255, 222, 168), 250), width=2.0)
    _heart(c, 144, 294, 10, fill=rgb((255, 190, 174), 170))
    c.ellipse((124, 304, 142, 320), fill=rgb((236, 204, 170), 255), outline=rgb((82, 48, 34), 235), width=1.5)
    c.ellipse((158, 304, 176, 320), fill=rgb((208, 170, 136), 255), outline=rgb((82, 48, 34), 235), width=1.5)


# ---- Q♥ · Queen's Mercy : the dawn mother ----------------------------------

def draw_queens_mercy(c):
    base, glow, trim = (54, 24, 34), (255, 216, 152), (255, 228, 172)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.26, seed=51)
    _glow(c, 14, lambda g: g.circle(150, 184, 66, fill=rgb((255, 212, 146), 150)))
    c.circle(150, 184, 63, outline=rgb((255, 236, 190), 135), width=1.6)
    c.circle(150, 184, 72, outline=rgb((255, 206, 136), 75), width=1.2)
    for k in range(20):
        a = 2 * math.pi * k / 20
        r0, r1 = 66, 82 if k % 2 == 0 else 74
        c.line([(150 + r0 * math.cos(a), 184 + r0 * math.sin(a)), (150 + r1 * math.cos(a), 184 + r1 * math.sin(a))], rgb((255, 232, 178), 140), 1.4)
    # gentle doves in the upper corners
    for (dx, dy, flip) in [(86, 126, 1), (214, 122, -1)]:
        _glow(c, 5, lambda g, dx=dx, dy=dy: g.circle(dx, dy, 12, fill=rgb((255, 246, 220), 110)))
        c.ellipse((dx - 11, dy - 5, dx + 11, dy + 7), fill=rgb((250, 242, 226), 255), outline=rgb((140, 110, 84), 220), width=1.2)
        c.circle(dx + flip * 11, dy - 4, 5.2, fill=rgb((252, 246, 232), 255), outline=rgb((140, 110, 84), 220), width=1.1)
        c.polygon([(dx + flip * 15, dy - 4), (dx + flip * 22, dy - 2), (dx + flip * 15, dy - 1)], fill=rgb((236, 172, 82), 255))
        c.polygon([(dx - flip * 2, dy - 2), (dx - flip * 6, dy - 20), (dx + flip * 8, dy - 10)], fill=rgb((246, 236, 218), 255), outline=rgb((140, 110, 84), 200), width=1.0)
        c.line([(dx + flip * 3, dy), (dx + flip * 16, dy - 9)], rgb((112, 148, 94), 230), 1.8)
    for (hx, hy, hs, rot, a) in [(72, 186, 12, -14, 160), (228, 190, 12, 12, 160), (90, 250, 9, -12, 140), (212, 254, 9, 10, 140)]:
        _heart(c, hx, hy, hs, fill=rgb((255, 174, 152), a), outline=rgb((255, 236, 194), min(230, a + 20)), width=1.1, rot=math.radians(rot))
    # ivory gown with rose panel
    body = [(80, 324), (92, 278), (114, 262), (150, 252), (186, 262), (208, 278), (220, 324)]
    c.polygon(body, fill=rgb((244, 226, 204), 255), outline=rgb((66, 34, 38), 255), width=2.2)
    c.polygon([(131, 260), (150, 308), (169, 260)], fill=rgb((206, 106, 108), 255), outline=rgb(trim, 235), width=1.8)
    c.line([(150, 308), (150, 324)], rgb(trim, 220), 1.9)
    for i in range(4):
        c.line([(92 + i * 2, 294 + i * 8), (128 + i * 2, 286 + i * 8)], rgb((214, 168, 106), 140), 1.4)
        c.line([(208 - i * 2, 294 + i * 8), (172 - i * 2, 286 + i * 8)], rgb((214, 168, 106), 140), 1.4)
    # long auburn waves behind shoulders
    for sx in (-1, 1):
        c.polygon([(150 + sx * 24, 158), (150 + sx * 48, 182), (150 + sx * 54, 250), (150 + sx * 42, 282), (150 + sx * 26, 250), (150 + sx * 30, 190)], fill=rgb((148, 88, 48), 255), outline=rgb((64, 32, 18), 230), width=1.8)
    c.rect((140, 226, 160, 258), fill=rgb((240, 210, 178), 255), outline=rgb((94, 58, 40), 230), width=1.5)
    shade_face(c, 150, 188, 25, 33, base=(248, 224, 198), side=(206, 158, 128), dark=(84, 50, 34))
    c.polygon([(126, 164), (150, 150), (174, 164), (184, 194), (172, 178), (150, 168), (128, 178), (116, 194)], fill=rgb((152, 90, 50), 255), outline=rgb((62, 30, 16), 210), width=1.4)
    for sx in (-1, 1):
        ex = 150 + sx * 11
        c.ellipse((ex - 7, 185, ex + 7, 193), fill=rgb((250, 244, 228), 255), outline=rgb((54, 34, 28), 235), width=1.3)
        c.circle(ex + sx * 1.0, 188.8, 3.4, fill=rgb((86, 132, 86), 255), outline=rgb((28, 48, 30), 235), width=0.9)
        c.circle(ex + sx * 1.0, 188.8, 1.5, fill=rgb((12, 14, 12), 255))
        c.circle(ex - 1.4, 187.2, 0.9, fill=rgb((255, 255, 255), 230))
        c.arc((ex - 8, 178, ex + 8, 188), 204, 336, rgb((108, 64, 38), 225), 1.6)
    c.line([(150, 189), (147, 201), (152, 203)], rgb((134, 88, 66), 210), 1.5)
    _heart(c, 150, 211, 11, fill=rgb((188, 56, 62), 255), outline=rgb((104, 28, 34), 235), width=1.0)
    # pearl earrings
    for sx in (-1, 1):
        c.circle(150 + sx * 25, 205, 3.2, fill=rgb((255, 238, 206), 255), outline=rgb((128, 86, 44), 230), width=1.0)
        c.circle(150 + sx * 25, 213, 2.4, fill=rgb((255, 214, 160), 245))
    # golden crown of mercy with ruby heart
    crown_col = (236, 190, 92)
    c.polygon([(122, 162), (114, 128), (132, 143), (150, 112), (168, 143), (186, 128), (178, 162)], fill=rgb(crown_col, 255), outline=rgb((96, 62, 24), 255), width=2.0)
    c.ellipse((120, 154, 180, 169), fill=rgb((252, 222, 146), 255), outline=rgb((96, 62, 24), 245), width=1.8)
    _heart(c, 150, 158, 13, fill=rgb((204, 56, 66), 255), outline=rgb((112, 28, 34), 245), width=1.0)
    for bx, by in [(128, 161), (172, 161)]:
        c.circle(bx, by, 3.2, fill=rgb((255, 242, 206), 255), outline=rgb((128, 86, 44), 230), width=0.9)
    for bx, by in [(114, 128), (150, 112), (186, 128)]:
        c.circle(bx, by, 3.4, fill=rgb((255, 246, 214), 255), outline=rgb((110, 72, 28), 235), width=1.0)
    # golden heart-chalice of mercy cradled below
    _glow(c, 9, lambda g: g.circle(150, 298, 28, fill=rgb((255, 212, 146), 140)))
    c.polygon([(132, 284), (168, 284), (162, 306), (150, 314), (138, 306)], fill=rgb((248, 208, 112), 255), outline=rgb((112, 72, 24), 245), width=1.9)
    c.rect((146, 310, 154, 320), fill=rgb((248, 208, 112), 255), outline=rgb((112, 72, 24), 240), width=1.2)
    c.ellipse((136, 318, 164, 325), fill=rgb((248, 208, 112), 255), outline=rgb((112, 72, 24), 240), width=1.4)
    _heart(c, 150, 275, 22, fill=rgb((252, 236, 190), 255), outline=rgb((255, 244, 214), 255), width=1.2)
    _heart(c, 150, 276, 15, fill=rgb((224, 92, 92), 255), outline=rgb((112, 30, 36), 220), width=1.1)
    c.ellipse((122, 304, 140, 320), fill=rgb((246, 220, 194), 255), outline=rgb((84, 50, 34), 235), width=1.5)
    c.ellipse((160, 304, 178, 320), fill=rgb((214, 176, 144), 255), outline=rgb((84, 50, 34), 235), width=1.5)


# ---- K♥ · King's Gift : the gift-giver -------------------------------------

def draw_kings_gift(c):
    base, glow, trim = (42, 14, 22), (255, 190, 102), (252, 224, 172)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.25, seed=61)
    _glow(c, 12, lambda g: g.circle(150, 186, 60, fill=rgb((255, 178, 96), 125)))
    c.circle(150, 186, 56, outline=rgb((255, 224, 164), 120), width=1.5)
    # curling ribbon streamers + floating hearts
    for sgn in (-1, 1):
        pts = [(150 + sgn * 62, 98), (150 + sgn * 84, 110), (150 + sgn * 74, 126), (150 + sgn * 96, 140), (150 + sgn * 82, 154)]
        c.line(pts, rgb((255, 206, 128), 190), 3.2)
        c.line(pts, rgb((148, 32, 44), 220), 1.6)
    for (hx, hy, hs, rot, a) in [(78, 152, 12, -15, 180), (222, 156, 12, 15, 180), (68, 216, 9, -10, 140), (232, 214, 9, 10, 140)]:
        _heart(c, hx, hy, hs, fill=rgb((244, 122, 112), a), outline=rgb((255, 228, 176), min(230, a + 25)), width=1.1, rot=math.radians(rot))
    _star(c, 108, 102, 4.0, rgb((255, 238, 198), 210))
    _star(c, 202, 104, 3.4, rgb((255, 238, 198), 200))
    # crimson robe with fur
    body = [(78, 324), (88, 278), (112, 258), (150, 248), (188, 258), (212, 278), (222, 324)]
    c.polygon(body, fill=rgb((96, 28, 42), 255), outline=rgb((34, 12, 18), 255), width=2.3)
    for i in range(9):
        ang = math.pi + math.pi * i / 8
        x = 150 + 64 * math.cos(ang)
        y = 266 - 14 * math.sin(ang)
        c.circle(x, y, 10.5, fill=rgb((246, 224, 186), 255), outline=rgb((96, 60, 34), 235), width=1.4)
        c.circle(x + 2, y + 2, 4.2, fill=rgb((204, 142, 108), 185))
    for i in range(5):
        c.line([(104 + i * 3, 284 + i * 8), (140 + i * 2, 282 + i * 8)], rgb((240, 192, 120), 160), 1.4)
        c.line([(196 - i * 3, 284 + i * 8), (160 - i * 2, 282 + i * 8)], rgb((240, 192, 120), 160), 1.4)
    c.rect((138, 226, 162, 256), fill=rgb((222, 184, 144), 255), outline=rgb((84, 50, 34), 230), width=1.5)
    # face (silver-gold beard, kind eyes)
    shade_face(c, 150, 190, 28, 33, base=(232, 198, 160), side=(184, 138, 100), dark=(82, 48, 32))
    for sx in (-1, 1):
        c.polygon([(150 + sx * 24, 174), (150 + sx * 38, 190), (150 + sx * 36, 216), (150 + sx * 28, 206), (150 + sx * 26, 186)], fill=rgb((198, 186, 166), 255))
    for sx in (-1, 1):
        ex = 150 + sx * 12
        c.ellipse((ex - 7, 185, ex + 7, 193), fill=rgb((248, 238, 218), 255), outline=rgb((50, 32, 24), 230), width=1.3)
        c.circle(ex + sx * 0.8, 189, 2.9, fill=rgb((114, 76, 42), 255))
        c.circle(ex + sx * 0.8, 189, 1.2, fill=rgb((20, 12, 10), 255))
        c.circle(ex - 1.2, 187.5, 0.8, fill=rgb((255, 255, 255), 220))
        c.arc((ex - 9, 179, ex + 9, 187), 204, 336, rgb((224, 214, 196), 230), 2.0)
    c.line([(150, 188), (146, 201), (153, 203)], rgb((120, 78, 56), 220), 1.8)
    beard = [(122, 198), (132, 202), (145, 200), (150, 206), (155, 200), (168, 202), (178, 198), (186, 220), (172, 244), (160, 262), (150, 274), (140, 262), (128, 244), (114, 220)]
    c.polygon(beard, fill=rgb((242, 234, 218), 255), outline=rgb((112, 88, 64), 245), width=1.8)
    for i in range(-3, 4):
        c.line([(150 + i * 7, 214), (150 + i * 5, 250 - abs(i) * 3)], rgb((188, 160, 128), 140), 1.2)
    c.polygon([(150, 206), (132, 199), (122, 208), (140, 213), (150, 211)], fill=rgb((250, 240, 222), 255), outline=rgb((112, 88, 64), 215), width=1.0)
    c.polygon([(150, 206), (168, 199), (178, 208), (160, 213), (150, 211)], fill=rgb((246, 238, 220), 255), outline=rgb((112, 88, 64), 215), width=1.0)
    c.arc((136, 211, 164, 225), 20, 160, rgb((122, 58, 46), 235), 2.2)
    # gold crown with heart ruby
    crown = [(119, 166), (110, 120), (130, 137), (140, 104), (150, 124), (160, 104), (170, 137), (190, 120), (181, 166)]
    c.polygon(crown, fill=rgb((240, 196, 98), 255), outline=rgb((82, 50, 18), 255), width=2.3)
    c.ellipse((117, 156, 183, 174), fill=rgb((250, 216, 136), 255), outline=rgb((82, 50, 18), 245), width=2.0)
    _heart(c, 150, 164, 14, fill=rgb((206, 44, 58), 255), outline=rgb((246, 226, 190), 240), width=1.0)
    for bx in (131, 169):
        c.circle(bx, 164, 3.4, fill=rgb((248, 226, 170), 255), outline=rgb((90, 54, 20), 235), width=1.0)
    for bx, by in [(110, 120), (140, 104), (160, 104), (190, 120)]:
        c.circle(bx, by, 3.4, fill=rgb((255, 244, 204), 255), outline=rgb((82, 50, 18), 240), width=1.0)
    # glowing gift box held out
    _glow(c, 10, lambda g: g.rect((116, 274, 184, 324), fill=rgb((255, 172, 96), 120), radius=8))
    c.rect((120, 284, 180, 322), fill=rgb((152, 32, 46), 255), outline=rgb((60, 18, 22), 255), width=2.0, radius=4)
    c.rect((114, 272, 186, 288), fill=rgb((176, 40, 54), 255), outline=rgb((60, 18, 22), 255), width=2.0, radius=4)
    c.rect((146, 272, 154, 322), fill=rgb((250, 224, 168), 255), outline=rgb((112, 70, 30), 230), width=1.0)
    # bow
    for sgn in (-1, 1):
        c.polygon([(150, 274), (150 + sgn * 20, 258), (150 + sgn * 24, 270), (150 + sgn * 10, 278)], fill=rgb((252, 228, 176), 255), outline=rgb((108, 68, 28), 240), width=1.5)
        c.polygon([(150, 274), (150 + sgn * 16, 262), (150 + sgn * 17, 270), (150 + sgn * 8, 275)], fill=rgb((166, 32, 44), 255))
    c.circle(150, 274, 5.2, fill=rgb((252, 228, 176), 255), outline=rgb((108, 68, 28), 245), width=1.4)
    _star(c, 150, 302, 6.0, rgb((255, 236, 180), 210))
    c.ellipse((102, 300, 122, 318), fill=rgb((234, 202, 164), 255), outline=rgb((82, 48, 34), 235), width=1.5)
    c.ellipse((178, 300, 198, 318), fill=rgb((204, 164, 128), 255), outline=rgb((82, 48, 34), 235), width=1.5)


# ---- J♦ · Jack's Windfall : the lucky gambler ------------------------------

def draw_jacks_windfall(c):
    base, glow, trim = (12, 46, 48), (255, 208, 86), (255, 234, 166)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.24, seed=71)
    _glow(c, 12, lambda g: g.circle(150, 188, 60, fill=rgb((255, 198, 80), 130)))
    c.circle(150, 188, 55, outline=rgb((255, 236, 180), 130), width=1.5)
    for k in range(16):
        a = 2 * math.pi * k / 16
        c.line([(150 + 58 * math.cos(a), 188 + 58 * math.sin(a)), (150 + (72 if k % 2 == 0 else 66) * math.cos(a), 188 + (72 if k % 2 == 0 else 66) * math.sin(a))], rgb((255, 226, 146), 155), 1.4)
    # raining gold coins behind the figure
    for (cx_, cy_, cr, rot) in [(82, 124, 8, 0), (104, 102, 6, 0), (197, 110, 8.5, 0), (220, 140, 6.5, 0), (72, 176, 7, 0), (228, 196, 8, 0), (92, 230, 6, 0), (212, 242, 7, 0), (100, 92, 4.5, 0), (190, 150, 5, 0)]:
        _coin(c, cx_, cy_, cr)
    _star(c, 126, 92, 5.0, rgb((255, 242, 190), 230))
    _star(c, 180, 84, 4.0, rgb((255, 242, 190), 215))
    _star(c, 68, 208, 4.2, rgb((255, 242, 190), 200))
    # teal-and-gold tunic
    body = [(84, 324), (92, 276), (118, 256), (150, 246), (182, 256), (208, 276), (216, 324)]
    c.polygon(body, fill=rgb((20, 72, 76), 255), outline=rgb((6, 22, 24), 255), width=2.2)
    for iy, yy in enumerate(range(266, 326, 18)):
        for ix, xx in enumerate(range(80, 226, 20)):
            if 84 < xx < 216 and abs(xx - 150) < (yy - 232) * 1.25:
                col = (246, 204, 92) if (ix + iy) % 2 == 0 else (248, 230, 188)
                diamond(c, xx, yy, 7.5, rgb(mix(col, (24, 60, 60), 0.10), 238))
    for i in range(7):
        x = 108 + i * 14
        c.circle(x, 250 + abs(3 - i) * 1.0, 8.5, fill=rgb((252, 238, 202), 255), outline=rgb((96, 66, 24), 240), width=1.4)
    c.rect((139, 224, 161, 252), fill=rgb((218, 178, 136), 255), outline=rgb((66, 42, 30), 230), width=1.6, radius=4)
    _jack_face(c, base=(232, 198, 158), side=(180, 134, 94), dark=(78, 48, 30), eye_col=(58, 92, 86), wink_right=True)
    # wide-brim teal cavalier hat with gold band and three lucky cards
    for (cx_, cy_, rot, face, border) in [(133, 100, -28, (246, 236, 210), (116, 86, 30)), (150, 92, 0, (248, 224, 150), (122, 82, 24)), (167, 100, 28, (246, 236, 210), (116, 86, 30))]:
        _mini_card(c, cx_, cy_, 19, 27, rot, face, border, mark=(216, 76, 62) if rot == 0 else (32, 104, 104))
    brim = [(78, 170), (96, 156), (122, 150), (150, 148), (178, 150), (204, 156), (222, 170), (204, 180), (150, 174), (96, 180)]
    c.polygon(brim, fill=rgb((22, 80, 84), 255), outline=rgb((6, 24, 26), 255), width=2.2)
    c.polygon([(110, 158), (126, 124), (150, 116), (174, 124), (190, 158), (150, 148)], fill=rgb((28, 94, 96), 255), outline=rgb((6, 24, 26), 255), width=2.1)
    c.line([(112, 154), (150, 160), (188, 154)], rgb((250, 212, 104), 240), 4.0)
    c.circle(150, 157, 5.0, fill=rgb((208, 56, 48), 255), outline=rgb((90, 28, 20), 240), width=1.2)
    # fanned cards + coins shower in the foreground
    _glow(c, 9, lambda g: g.circle(150, 300, 28, fill=rgb((255, 200, 86), 125)))
    for (cx_, dw, rot) in [(127, 26, -28), (150, 32, 0), (173, 26, 28)]:
        _mini_card(c, cx_, 304, 20, 28, rot, (250, 238, 208), (126, 86, 26), mark=(210, 70, 58) if rot == 0 else (30, 100, 100))
    for (cx_, cy_, cr) in [(106, 302, 8.5), (194, 300, 9.0), (118, 284, 6.0), (184, 282, 6.0), (150, 322, 6.5)]:
        _coin(c, cx_, cy_, cr)
    c.ellipse((108, 304, 124, 319), fill=rgb((228, 192, 152), 255), outline=rgb((70, 44, 30), 235), width=1.4)
    c.ellipse((176, 304, 192, 319), fill=rgb((198, 158, 120), 255), outline=rgb((70, 44, 30), 235), width=1.4)


# ---- Q♦ · Queen's Gaze : the sapphire seer --------------------------------

def draw_queens_gaze(c):
    base, glow, trim = (8, 26, 58), (92, 214, 240), (204, 232, 252)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.22, seed=81)
    # starfield + constellation
    rng = random.Random(81)
    for _ in range(26):
        x, y = rng.uniform(84, 218), rng.uniform(94, 250)
        _star(c, x, y, rng.uniform(2.0, 4.4), rgb((206, 238, 255), rng.randint(150, 240)))
    const = [(94, 136), (112, 118), (138, 124), (126, 150), (102, 158)]
    for a, b in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0)]:
        c.line([const[a], const[b]], rgb((150, 226, 248), 115), 1.1)
    # crescent moon upper right
    c.circle(204, 122, 15, fill=rgb((228, 242, 250), 230))
    c.circle(210, 117, 13, fill=rgb(mix(base, glow, 0.24), 255))
    # huge translucent watching eye behind the crown
    _glow(c, 10, lambda g: g.ellipse((78, 148, 222, 230), fill=rgb((74, 186, 226), 100)))
    lid_pts = []
    for i in range(21):
        t = i / 20
        lid_pts.append((74 + 152 * t, 190 - 34 * math.sin(math.pi * t) ** 0.85))
    for i in range(20, -1, -1):
        t = i / 20
        lid_pts.append((74 + 152 * t, 190 + 34 * math.sin(math.pi * t) ** 0.85))
    c.polygon(lid_pts, fill=rgb((132, 218, 244), 34), outline=rgb((156, 232, 252), 150), width=2.0)
    c.circle(150, 190, 24, outline=rgb((176, 238, 255), 105), width=1.6)
    c.ellipse((138, 174, 162, 208), fill=rgb((18, 42, 74), 95), outline=rgb((176, 238, 255), 110), width=1.2)
    # gown: deep sapphire with silver-teal panel
    body = [(82, 324), (92, 278), (114, 262), (150, 252), (186, 262), (208, 278), (218, 324)]
    c.polygon(body, fill=rgb((20, 62, 104), 255), outline=rgb((6, 18, 36), 255), width=2.2)
    c.polygon([(126, 260), (150, 308), (174, 260)], fill=rgb((96, 190, 212), 255), outline=rgb(trim, 235), width=1.8)
    c.line([(150, 308), (150, 324)], rgb(trim, 220), 1.8)
    for i in range(4):
        c.line([(92 + i * 2, 294 + i * 8), (128 + i * 2, 286 + i * 8)], rgb((154, 212, 236), 140), 1.4)
        c.line([(208 - i * 2, 294 + i * 8), (172 - i * 2, 286 + i * 8)], rgb((154, 212, 236), 140), 1.4)
    # long midnight-blue hair with star glints
    for sx in (-1, 1):
        c.polygon([(150 + sx * 24, 158), (150 + sx * 48, 180), (150 + sx * 52, 250), (150 + sx * 40, 278), (150 + sx * 25, 244), (150 + sx * 30, 190)], fill=rgb((22, 36, 66), 255), outline=rgb((6, 12, 26), 230), width=1.8)
        for k in range(3):
            _star(c, 150 + sx * (32 + k * 5), 208 + k * 18, 2.4, rgb((126, 224, 248), 205))
    c.rect((140, 226, 160, 258), fill=rgb((244, 220, 198), 255), outline=rgb((70, 48, 48), 230), width=1.5)
    shade_face(c, 150, 188, 25, 33, base=(242, 224, 206), side=(176, 146, 146), dark=(38, 32, 52))
    c.polygon([(126, 164), (150, 150), (174, 164), (186, 194), (172, 176), (150, 166), (128, 176), (114, 194)], fill=rgb((24, 38, 68), 255), outline=rgb((8, 14, 28), 220), width=1.4)
    for sx in (-1, 1):
        ex = 150 + sx * 11
        c.polygon([(ex - 8, 186), (ex + 8, 185), (ex + 7, 193), (ex - 7, 193)], fill=rgb((20, 28, 44), 245))
        c.ellipse((ex - 6.5, 185, ex + 6.5, 193), fill=rgb((238, 248, 252), 255))
        c.circle(ex + sx * 1.0, 189, 3.7, fill=rgb((64, 206, 236), 255), outline=rgb((12, 44, 62), 250), width=1.0)
        c.circle(ex + sx * 1.0, 189, 1.5, fill=rgb((8, 14, 24), 255))
        c.circle(ex - 1.4, 187.2, 1.0, fill=rgb((255, 255, 255), 235))
        c.arc((ex - 9, 178, ex + 9, 187), 204, 336, rgb((24, 32, 54), 250), 1.9)
    c.line([(150, 189), (147, 201), (152, 203)], rgb((120, 92, 92), 210), 1.5)
    c.polygon([(142, 209), (150, 208), (158, 209), (150, 215)], fill=rgb((154, 64, 96), 245), outline=rgb((64, 24, 44), 230), width=1.0)
    # sapphire earrings
    for sx in (-1, 1):
        c.circle(150 + sx * 25, 204, 3.2, fill=rgb((212, 240, 250), 255), outline=rgb((50, 90, 120), 235), width=1.0)
        diamond(c, 150 + sx * 25, 214, 4.2, rgb((84, 206, 236), 245), rgb((14, 50, 72), 240))
    # silver crown with crescent and eye jewel
    silver, silver_d, silver_l = (198, 222, 236), (74, 102, 124), (242, 250, 255)
    c.polygon([(121, 162), (112, 122), (131, 140), (140, 108), (150, 126), (160, 108), (169, 140), (188, 122), (179, 162)], fill=rgb(silver, 255), outline=rgb(silver_d, 255), width=2.2)
    c.ellipse((119, 154, 181, 169), fill=rgb((226, 240, 248), 255), outline=rgb(silver_d, 245), width=1.8)
    # crescent moon finial + central eye gem
    c.circle(150, 111, 9.0, fill=rgb(silver_l, 255), outline=rgb(silver_d, 240), width=1.2)
    c.circle(154, 107, 7.6, fill=rgb(mix(base, glow, 0.25), 255))
    c.ellipse((140, 157, 160, 167), fill=rgb((236, 250, 255), 255), outline=rgb((22, 62, 88), 255), width=1.1)
    c.circle(150, 162, 4.0, fill=rgb((64, 204, 238), 255), outline=rgb((10, 40, 58), 250), width=0.8)
    c.ellipse((148.2, 159.6, 150.2, 164.4), fill=rgb((10, 16, 26), 255))
    for bx in (131, 169):
        diamond(c, bx, 162, 4.2, rgb((86, 204, 238), 250), rgb((14, 48, 70), 240))
    for bx, by in [(112, 122), (140, 108), (160, 108), (188, 122), (150, 110)]:
        c.circle(bx, by, 3.0, fill=rgb(silver_l, 255), outline=rgb(silver_d, 235), width=0.9)
    # crystal scrying orb with a watching eye
    _orb(c, 150, 298, 16.5, (54, 180, 216), (16, 48, 84), glow=(80, 210, 242), glow_r=34)
    c.ellipse((132, 299, 168, 313), fill=rgb((230, 248, 255), 255), outline=rgb((18, 70, 96), 255), width=1.6)
    c.circle(150, 306, 6.0, fill=rgb((34, 160, 206), 255), outline=rgb((10, 40, 60), 250), width=1.0)
    c.ellipse((147.6, 300.5, 152.4, 311.5), fill=rgb((6, 14, 28), 255))
    c.circle(142, 292, 3.2, fill=rgb((236, 252, 255), 180))
    c.ellipse((124, 302, 142, 320), fill=rgb((242, 222, 204), 255), outline=rgb((54, 48, 62), 235), width=1.5)
    c.ellipse((158, 302, 176, 320), fill=rgb((190, 166, 162), 255), outline=rgb((54, 48, 62), 235), width=1.5)


# ---- K♦ · King's Ransom : the plum king ------------------------------------

def draw_kings_ransom(c):
    base, glow, trim = (34, 14, 46), (255, 186, 82), (255, 222, 154)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.24, seed=91)
    _glow(c, 12, lambda g: g.circle(150, 188, 60, fill=rgb((255, 178, 78), 115)))
    # hanging chains and coin rain
    for sgn in (-1, 1):
        for k in range(4):
            lx = 150 + sgn * (78 + k * 3)
            ly = 104 + k * 16
            c.ellipse((lx - 4, ly - 6, lx + 4, ly + 6), outline=rgb((246, 208, 120), 190), width=1.6)
        c.line([(150 + sgn * 84, 160), (150 + sgn * 70, 150)], rgb((255, 210, 110), 190), 1.8)
    for (cx_, cy_, cr) in [(84, 176, 7), (220, 184, 8), (76, 218, 6), (226, 228, 6.5), (94, 244, 5), (208, 256, 5.5), (110, 100, 5.5), (194, 102, 6.5)]:
        _coin(c, cx_, cy_, cr)
    # crossed keys behind shoulders
    for sgn in (-1, 1):
        c.line([(150 - sgn * 4, 286), (150 + sgn * 38, 232)], rgb((92, 60, 26), 255), 4.0)
        c.line([(150 - sgn * 4, 286), (150 + sgn * 38, 232)], rgb((244, 204, 108), 240), 2.2)
        c.circle(150 + sgn * 40, 228, 7.0, outline=rgb((250, 214, 122), 245), width=2.2)
    # plum robe with teal sash
    body = [(78, 324), (88, 278), (112, 258), (150, 248), (188, 258), (212, 278), (222, 324)]
    c.polygon(body, fill=rgb((66, 28, 78), 255), outline=rgb((22, 8, 28), 255), width=2.3)
    c.polygon([(128, 264), (150, 306), (172, 264)], fill=rgb((24, 78, 78), 255), outline=rgb(trim, 230), width=1.7)
    for i in range(5):
        c.line([(102 + i * 3, 286 + i * 8), (140 + i * 2, 283 + i * 8)], rgb((246, 196, 104), 165), 1.4)
        c.line([(198 - i * 3, 286 + i * 8), (160 - i * 2, 283 + i * 8)], rgb((246, 196, 104), 165), 1.4)
    # heavy gold collar
    for i in range(9):
        ang = math.pi + math.pi * i / 8
        c.circle(150 + 62 * math.cos(ang), 266 - 12 * math.sin(ang), 8.0, fill=rgb((242, 200, 104), 255), outline=rgb((84, 52, 18), 240), width=1.4)
    c.rect((138, 226, 162, 256), fill=rgb((216, 176, 136), 255), outline=rgb((72, 46, 32), 230), width=1.5)
    # face with sly raised-brow look
    shade_face(c, 150, 190, 28, 33, base=(224, 188, 148), side=(172, 128, 92), dark=(74, 44, 30))
    for sx in (-1, 1):
        c.polygon([(150 + sx * 24, 174), (150 + sx * 38, 190), (150 + sx * 36, 216), (150 + sx * 28, 206), (150 + sx * 26, 186)], fill=rgb((62, 40, 30), 255))
    for sx in (-1, 1):
        ex = 150 + sx * 12
        c.ellipse((ex - 7, 185, ex + 7, 193), fill=rgb((246, 236, 214), 255), outline=rgb((42, 28, 22), 230), width=1.3)
        c.circle(ex + sx * 1.4, 189, 2.9, fill=rgb((96, 62, 30), 255))
        c.circle(ex + sx * 1.4, 189, 1.2, fill=rgb((16, 10, 8), 255))
        c.circle(ex - 1.2, 187.5, 0.8, fill=rgb((255, 255, 255), 220))
        # asymmetric brows: one arched high
        if sx == 1:
            c.arc((ex - 9, 175, ex + 9, 188), 198, 332, rgb((58, 36, 24), 245), 2.4)
        else:
            c.line([(ex - 8, 181), (ex + 9, 184)], rgb((216, 206, 188), 240), 3.2)
    c.line([(150, 188), (146, 201), (153, 203)], rgb((114, 74, 54), 220), 1.8)
    # dark neatly-trimmed beard with two gold rings
    beard = [(122, 199), (132, 203), (145, 201), (150, 207), (155, 201), (168, 203), (178, 199), (185, 218), (172, 242), (160, 256), (150, 264), (140, 256), (128, 242), (115, 218)]
    c.polygon(beard, fill=rgb((66, 44, 36), 255), outline=rgb((22, 12, 10), 245), width=1.8)
    for i in range(-3, 4):
        c.line([(150 + i * 7, 214), (150 + i * 5, 248 - abs(i) * 3)], rgb((128, 92, 64), 140), 1.2)
    for bx in (136, 164):
        c.circle(bx, 236, 2.6, fill=rgb((252, 214, 120), 255), outline=rgb((80, 48, 16), 240), width=0.8)
    c.line([(138, 217), (147, 214), (153, 214), (163, 211)], rgb((24, 14, 12), 245), 2.2)
    # crown, slightly tilted, loaded with gems
    crown = [(118, 165), (107, 116), (129, 136), (139, 100), (150, 123), (162, 98), (171, 136), (194, 118), (182, 166)]
    c.polygon(crown, fill=rgb((244, 196, 94), 255), outline=rgb((82, 48, 16), 255), width=2.3)
    c.ellipse((116, 155, 184, 174), fill=rgb((252, 216, 130), 255), outline=rgb((82, 48, 16), 245), width=2.0)
    diamond(c, 150, 164, 6.0, rgb((74, 200, 156), 255), rgb((14, 48, 36), 245))
    for bx, col in [(131, (198, 48, 62)), (169, (198, 48, 62))]:
        c.circle(bx, 164, 3.8, fill=rgb(col, 255), outline=rgb((64, 18, 22), 240), width=1.0)
    for bx, by in [(107, 116), (139, 100), (162, 98), (194, 118)]:
        c.circle(bx, by, 3.4, fill=rgb((255, 244, 204), 255), outline=rgb((82, 48, 16), 240), width=1.0)
    # overflowing treasure chest
    _glow(c, 10, lambda g: g.rect((112, 272, 188, 324), fill=rgb((255, 176, 72), 120), radius=10))
    c.ellipse((116, 262, 184, 294), fill=rgb((92, 50, 30), 255), outline=rgb((30, 14, 10), 255), width=2.2)
    c.ellipse((121, 266, 179, 288), fill=rgb((44, 22, 16), 255))
    for (cx_, cy_, cr) in [(132, 276, 7.5), (146, 268, 8.5), (160, 270, 7.0), (172, 278, 6.5), (140, 284, 6.0), (158, 284, 7.0)]:
        _coin(c, cx_, cy_, cr)
    c.rect((116, 286, 184, 322), fill=rgb((112, 62, 34), 255), outline=rgb((30, 14, 10), 255), width=2.2, radius=3)
    for bx in (122, 178):
        c.rect((bx - 4, 286, bx + 4, 322), fill=rgb((244, 198, 98), 255), outline=rgb((82, 48, 16), 245), width=1.4)
    c.rect((116, 298, 184, 304), fill=rgb((244, 198, 98), 255), outline=rgb((82, 48, 16), 245), width=1.4)
    diamond(c, 150, 301, 6.5, rgb((80, 206, 160), 255), rgb((14, 48, 36), 250))
    _coin(c, 150, 314, 6.0)
    # another coin spilling over
    _coin(c, 102, 316, 7.0)
    _coin(c, 196, 314, 6.0)
    c.ellipse((98, 300, 116, 316), fill=rgb((224, 188, 150), 255), outline=rgb((70, 44, 30), 235), width=1.4)
    c.ellipse((184, 300, 202, 316), fill=rgb((190, 152, 116), 255), outline=rgb((70, 44, 30), 235), width=1.4)


# ---- J♣ · Jack's Shakedown : the alley bruiser -----------------------------

def draw_jacks_shakedown(c):
    base, glow, trim = (14, 34, 22), (238, 168, 84), (226, 200, 152)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.22, seed=101)
    _glow(c, 12, lambda g: g.circle(150, 188, 58, fill=rgb((224, 152, 70), 105)))
    # rough wooden/diamond lattice and a big ghosted club behind
    for k in range(-4, 5):
        c.line([(150 + k * 34, 90), (150 + k * 34 + 90, 250)], rgb((220, 170, 100), 30), 2.0)
        c.line([(150 + k * 34, 90), (150 + k * 34 - 90, 250)], rgb((220, 170, 100), 30), 2.0)
    _club(c, 150, 178, 112, rgb((140, 190, 130), 38))
    for (cx_, cy_, cr) in [(84, 160, 7.0), (218, 158, 7.5), (96, 112, 5.0), (202, 108, 5.5), (72, 210, 5.5)]:
        _coin(c, cx_, cy_, cr, alpha=190)
    # two slightly bent cards being shaken loose
    _mini_card(c, 86, 226, 18, 26, -32, (224, 216, 192), (78, 64, 40), mark=(48, 96, 62))
    _mini_card(c, 214, 234, 18, 26, 28, (224, 216, 192), (78, 64, 40), mark=(180, 62, 50))
    # ragged leather doublet
    body = [(84, 324), (92, 274), (118, 256), (150, 246), (182, 256), (208, 274), (216, 324)]
    c.polygon(body, fill=rgb((34, 64, 42), 255), outline=rgb((8, 18, 12), 255), width=2.3)
    for iy, yy in enumerate(range(266, 326, 18)):
        for ix, xx in enumerate(range(80, 226, 20)):
            if 84 < xx < 216 and abs(xx - 150) < (yy - 232) * 1.25:
                col = (196, 150, 84) if (ix + iy) % 2 == 0 else (72, 104, 72)
                diamond(c, xx, yy, 7.5, rgb(mix(col, (20, 38, 24), 0.18), 225))
    # stitched patch
    c.rect((168, 280, 190, 300), fill=rgb((122, 88, 54), 250), outline=rgb((52, 34, 20), 245), width=1.4, radius=2)
    for k in range(3):
        c.line([(171 + k * 6, 282), (171 + k * 6, 298)], rgb((224, 200, 152), 190), 1.1)
    # rough fur collar (brown scallops)
    for i in range(7):
        x = 108 + i * 14
        c.circle(x, 250 + abs(3 - i) * 1.4, 9.2, fill=rgb((126, 92, 58), 255), outline=rgb((38, 24, 14), 240), width=1.5)
        c.circle(x + 2, 252, 4.0, fill=rgb((168, 132, 88), 185))
    c.rect((139, 224, 161, 252), fill=rgb((194, 152, 114), 255), outline=rgb((48, 32, 22), 230), width=1.6, radius=4)
    # face: tan, eyepatch, scar, stubble
    shade_face(c, 150, 194, 27, 33, base=(214, 178, 138), side=(160, 120, 86), dark=(62, 38, 26))
    for sx in (-1, 1):
        c.polygon([(150 + sx * 22, 172), (150 + sx * 37, 190), (150 + sx * 38, 216), (150 + sx * 28, 204), (150 + sx * 24, 186)], fill=rgb((66, 44, 28), 255))
    # stubble
    for _ in range(26):
        sx_, sy_ = random.Random(7 + _).uniform(-18, 18), random.Random(17 + _).uniform(203, 222)
        if abs(sx_) < 22 and sy_ < 224:
            c.circle(150 + sx_, sy_, 0.9, fill=rgb((74, 50, 36), 120))
    # right eye (viewer left) normal, left eye covered by patch
    ex = 138
    c.ellipse((ex - 6, 188, ex + 6, 196), fill=rgb((246, 236, 216), 255), outline=rgb((38, 24, 18), 230), width=1.2)
    c.circle(ex + 1, 192, 2.8, fill=rgb((74, 52, 34), 255))
    c.line([(ex - 8, 183), (ex + 9, 187)], rgb((44, 28, 18), 255), 2.6)
    patch = [(155, 184), (171, 185), (172, 199), (160, 203), (153, 196)]
    c.polygon(patch, fill=rgb((24, 24, 24), 255), outline=rgb((8, 8, 8), 255), width=1.8)
    c.line([(156, 186), (126, 178)], rgb((18, 18, 18), 245), 2.2)
    c.line([(170, 186), (182, 180)], rgb((18, 18, 18), 245), 2.2)
    # crooked nose + scar + toothy grin
    c.line([(150, 192), (145, 206), (152, 207)], rgb((108, 72, 50), 225), 1.8)
    c.line([(130, 202), (138, 214)], rgb((188, 120, 106), 220), 1.5)
    c.line([(132, 208), (140, 219)], rgb((188, 120, 106), 200), 1.2)
    c.polygon([(134, 211), (150, 215), (166, 209), (162, 220), (150, 223), (138, 220)], fill=rgb((64, 34, 30), 250), outline=rgb((26, 14, 12), 255), width=1.6)
    c.rect((140, 215, 160, 219), fill=rgb((244, 234, 206), 245))
    # torn green flat cap + flopped point with one bent bell
    c.ellipse((112, 162, 190, 184), fill=rgb((30, 66, 42), 255), outline=rgb((8, 18, 12), 255), width=2.2)
    c.polygon([(118, 170), (126, 140), (152, 132), (180, 142), (186, 168), (150, 160)], fill=rgb((40, 82, 52), 255), outline=rgb((8, 18, 12), 255), width=2.0)
    c.polygon([(178, 154), (208, 134), (224, 148), (204, 156), (196, 172)], fill=rgb((34, 72, 46), 255), outline=rgb((8, 18, 12), 255), width=1.8)
    c.line([(114, 166), (188, 168)], rgb((196, 158, 92), 235), 3.4)
    c.circle(224, 152, 7.5, fill=rgb((224, 174, 92), 255), outline=rgb((70, 46, 20), 245), width=1.7)
    c.line([(219, 154), (229, 154)], rgb((92, 58, 24), 230), 1.2)
    # wooden cudgel over the right shoulder, studded
    handle = [(188, 300), (214, 188), (224, 192), (200, 306)]
    c.polygon(handle, fill=rgb((108, 68, 38), 255), outline=rgb((32, 18, 10), 255), width=2.2)
    c.line([(200, 286), (220, 200)], rgb((166, 116, 68), 160), 2.2)
    head = [(204, 186), (206, 158), (222, 146), (242, 152), (248, 174), (238, 196), (218, 200)]
    c.polygon(head, fill=rgb((126, 82, 46), 255), outline=rgb((32, 18, 10), 255), width=2.3)
    for (sx_, sy_) in [(216, 162), (232, 158), (240, 174), (226, 188), (212, 180)]:
        c.circle(sx_, sy_, 2.8, fill=rgb((188, 192, 196), 255), outline=rgb((40, 40, 44), 240), width=0.9)
    for k in range(3):
        c.line([(213 + k * 5, 154 + k * 2), (226 + k * 5, 160 + k * 2)], rgb((64, 36, 18), 220), 1.2)
    # gripping hand on the cudgel
    c.ellipse((188, 262, 212, 284), fill=rgb((214, 176, 136), 255), outline=rgb((52, 34, 22), 235), width=1.6)
    # coin pouch turned upside down at lower left, coins falling
    c.polygon([(82, 300), (108, 294), (116, 318), (98, 330), (76, 322)], fill=rgb((144, 104, 62), 255), outline=rgb((48, 28, 16), 255), width=2.0)
    c.line([(84, 300), (104, 296)], rgb((226, 190, 128), 235), 2.2)
    for (cx_, cy_, cr) in [(76, 336, 4.8), (92, 338, 5.2), (108, 334, 4.6), (116, 322, 4.2), (72, 322, 4.0)]:
        _coin(c, cx_, cy_, cr, alpha=245)


# ---- Q♣ · Queen's Command : the emerald sovereign --------------------------

def draw_queens_command(c):
    base, glow, trim = (6, 34, 26), (255, 196, 86), (255, 224, 146)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.24, seed=111)
    _glow(c, 14, lambda g: g.circle(150, 186, 64, fill=rgb((255, 188, 78), 140)))
    # radiant gold sunburst
    c.circle(150, 186, 60, outline=rgb((255, 228, 158), 125), width=1.5)
    for k in range(24):
        a = 2 * math.pi * k / 24
        r0, r1 = 64, 96 if k % 2 == 0 else 80
        c.line([(150 + r0 * math.cos(a), 186 + r0 * math.sin(a)), (150 + r1 * math.cos(a), 186 + r1 * math.sin(a))], rgb((255, 224, 142), 135 if k % 3 else 190), 1.6 if k % 3 else 2.2)
    # hanging crimson banners with gold trim
    for sgn in (-1, 1):
        x0 = 150 + sgn * 74
        c.polygon([(x0, 96), (x0 + sgn * 18, 100), (x0 + sgn * 18, 150), (x0 + sgn * 9, 140), (x0, 150)], fill=rgb((148, 30, 40), 230), outline=rgb((255, 212, 128), 200), width=1.3)
        _star(c, x0 + sgn * 9, 122, 4.6, rgb((255, 228, 160), 240))
    # emerald gown with gold brocade + crimson sash
    body = [(82, 324), (92, 278), (114, 262), (150, 252), (186, 262), (208, 278), (218, 324)]
    c.polygon(body, fill=rgb((10, 66, 48), 255), outline=rgb((4, 18, 14), 255), width=2.2)
    c.polygon([(128, 262), (150, 310), (172, 262)], fill=rgb((24, 104, 72), 255), outline=rgb(trim, 240), width=1.8)
    c.polygon([(100, 284), (184, 262), (188, 276), (106, 300)], fill=rgb((152, 30, 40), 235), outline=rgb((74, 14, 20), 250), width=1.4)
    c.line([(150, 310), (150, 324)], rgb(trim, 225), 1.8)
    for i in range(4):
        c.line([(92 + i * 2, 296 + i * 8), (126 + i * 2, 288 + i * 8)], rgb((246, 200, 102), 160), 1.4)
        c.line([(208 - i * 2, 296 + i * 8), (174 - i * 2, 288 + i * 8)], rgb((246, 200, 102), 160), 1.4)
        diamond(c, 102 + i * 2, 296 + i * 8, 2.5, rgb((252, 218, 128), 225))
        diamond(c, 198 - i * 2, 296 + i * 8, 2.5, rgb((252, 218, 128), 225))
    # high pointed gold collar behind the neck
    c.polygon([(120, 252), (92, 214), (132, 232)], fill=rgb((22, 88, 62), 255), outline=rgb(trim, 235), width=1.8)
    c.polygon([(180, 252), (208, 214), (168, 232)], fill=rgb((22, 88, 62), 255), outline=rgb(trim, 235), width=1.8)
    # dark updo with gold pins
    c.ellipse((118, 140, 182, 180), fill=rgb((38, 24, 24), 255), outline=rgb((12, 8, 8), 245), width=1.8)
    c.circle(150, 136, 16, fill=rgb((42, 26, 26), 255), outline=rgb((12, 8, 8), 240), width=1.6)
    for bx in (126, 174):
        c.line([(bx, 150), (bx - (6 if bx < 150 else -6), 170)], rgb((250, 212, 122), 240), 2.2)
        c.circle(bx, 148, 3.2, fill=rgb((255, 236, 190), 255), outline=rgb((92, 58, 22), 235), width=0.9)
    c.rect((140, 224, 160, 254), fill=rgb((222, 184, 146), 255), outline=rgb((74, 46, 32), 230), width=1.5)
    # face: stern, arched brows, deep red lips
    shade_face(c, 150, 188, 25, 33, base=(238, 206, 168), side=(190, 142, 106), dark=(70, 40, 28))
    c.polygon([(126, 164), (150, 150), (174, 164), (184, 194), (172, 178), (150, 168), (128, 178), (116, 194)], fill=rgb((42, 26, 26), 255), outline=rgb((12, 8, 8), 220), width=1.4)
    for sx in (-1, 1):
        ex = 150 + sx * 11
        c.ellipse((ex - 7, 185, ex + 7, 193), fill=rgb((252, 242, 222), 255), outline=rgb((34, 22, 18), 245), width=1.5)
        c.circle(ex + sx * 1.4, 188.8, 3.4, fill=rgb((84, 54, 26), 255))
        c.circle(ex + sx * 1.4, 188.8, 1.5, fill=rgb((12, 8, 8), 255))
        c.circle(ex - 1.6, 187.2, 0.9, fill=rgb((255, 255, 255), 230))
        c.line([(ex - 8, 184), (ex - 15, 180)] if sx == -1 else [(ex + 8, 184), (ex + 15, 180)], rgb((28, 18, 16), 250), 1.9)
        c.line([(ex - 8, 181), (ex + 9, 177)], rgb((38, 24, 18), 250), 2.4)
    c.line([(150, 189), (146, 201), (152, 203)], rgb((118, 82, 62), 215), 1.5)
    c.polygon([(141, 208), (150, 206), (159, 208), (155, 215), (150, 217), (145, 215)], fill=rgb((156, 28, 42), 255), outline=rgb((66, 12, 22), 245), width=1.0)
    # deep green drop earrings + gold torc
    for sx in (-1, 1):
        c.circle(150 + sx * 25, 204, 3.2, fill=rgb((255, 230, 166), 255), outline=rgb((96, 62, 22), 230), width=1.0)
        diamond(c, 150 + sx * 25, 215, 4.6, rgb((40, 172, 118), 255), rgb((8, 44, 30), 245))
    c.arc((132, 224, 168, 248), 20, 160, rgb((248, 206, 108), 250), 2.4)
    c.circle(150, 238, 3.2, fill=rgb((198, 44, 58), 255), outline=rgb((74, 16, 22), 240), width=0.9)
    # tall gold crown with emerald centre
    crown_col, crown_d = (244, 198, 94), (82, 50, 16)
    c.polygon([(120, 162), (108, 112), (130, 133), (140, 98), (150, 120), (160, 98), (170, 133), (192, 112), (180, 162)], fill=rgb(crown_col, 255), outline=rgb(crown_d, 255), width=2.3)
    c.ellipse((118, 154, 182, 170), fill=rgb((252, 218, 134), 255), outline=rgb(crown_d, 245), width=2.0)
    diamond(c, 150, 162, 6.2, rgb((46, 196, 132), 255), rgb((8, 46, 32), 245))
    for bx, col in [(131, (196, 44, 58)), (169, (196, 44, 58))]:
        c.circle(bx, 162, 3.8, fill=rgb(col, 255), outline=rgb((64, 16, 22), 240), width=1.0)
    for bx, by in [(108, 112), (140, 98), (160, 98), (192, 112)]:
        c.circle(bx, by, 3.4, fill=rgb((255, 246, 208), 255), outline=rgb(crown_d, 240), width=1.0)
    # ruby-flame scepter on the right
    c.line([(200, 322), (210, 236)], rgb((84, 52, 22), 255), 4.2)
    c.line([(200, 322), (210, 236)], rgb((250, 208, 112), 255), 2.4)
    c.circle(211, 226, 7.5, fill=rgb((250, 208, 112), 255), outline=rgb(crown_d, 245), width=1.6)
    _glow(c, 7, lambda g: g.circle(214, 204, 16, fill=rgb((255, 128, 52), 155)))
    c.polygon([(214, 188), (224, 206), (218, 220), (208, 220), (202, 206)], fill=rgb((216, 48, 44), 255), outline=rgb((255, 206, 104), 240), width=1.6)
    c.polygon([(214, 198), (219, 210), (214, 220), (209, 210)], fill=rgb((255, 180, 72), 255))
    # sealed edict scroll on the left
    c.polygon([(82, 288), (104, 278), (120, 320), (98, 330)], fill=rgb((242, 226, 194), 255), outline=rgb((94, 68, 38), 250), width=1.8)
    c.ellipse((78, 282, 96, 296), fill=rgb((226, 204, 164), 255), outline=rgb((94, 68, 38), 245), width=1.4)
    c.ellipse((112, 316, 130, 330), fill=rgb((226, 204, 164), 255), outline=rgb((94, 68, 38), 245), width=1.4)
    for k in range(3):
        c.line([(92 + k * 2, 294 + k * 8), (108 + k * 2, 288 + k * 8)], rgb((110, 78, 46), 170), 1.2)
    c.circle(105, 308, 6.0, fill=rgb((188, 34, 46), 255), outline=rgb((78, 14, 22), 250), width=1.2)
    _star(c, 105, 308, 4.2, rgb((255, 220, 140), 255))
    c.ellipse((188, 300, 208, 316), fill=rgb((230, 196, 160), 255), outline=rgb((70, 44, 30), 235), width=1.5)
    c.ellipse((84, 300, 104, 316), fill=rgb((198, 160, 124), 255), outline=rgb((70, 44, 30), 235), width=1.5)


# ---- K♣ · King's Standard : the iron standard-bearer ------------------------

def draw_kings_standard(c):
    base, glow, trim = (18, 26, 32), (255, 172, 74), (232, 212, 174)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.20, seed=121)
    _glow(c, 12, lambda g: g.circle(150, 186, 62, fill=rgb((255, 166, 68), 125)))
    # rising sun rays and battle smoke
    for k in range(18):
        a = math.pi + math.pi * k / 17
        c.line([(150, 232), (150 + 92 * math.cos(a), 232 + 104 * math.sin(a))], rgb((255, 182, 86), 105), 1.8)
    c.circle(150, 190, 58, outline=rgb((255, 208, 132), 90), width=1.3)
    # crossed spears behind
    for sgn in (-1, 1):
        c.line([(150 - sgn * 58, 112), (150 + sgn * 46, 250)], rgb((86, 66, 42), 235), 4.0)
        c.polygon([(150 - sgn * 58, 112), (150 - sgn * 68, 104), (150 - sgn * 52, 92), (150 - sgn * 46, 110)], fill=rgb((196, 208, 218), 250), outline=rgb((36, 46, 56), 250), width=1.4)
        c.polygon([(150 - sgn * 58, 116), (150 - sgn * 46, 110), (150 - sgn * 48, 128)], fill=rgb((152, 30, 40), 240))
    # crimson cape flying from the shoulders
    c.polygon([(104, 262), (78, 278), (66, 316), (92, 324), (112, 322)], fill=rgb((128, 26, 36), 255), outline=rgb((44, 10, 16), 250), width=1.9)
    c.polygon([(196, 262), (222, 278), (234, 316), (208, 324), (188, 322)], fill=rgb((150, 30, 40), 255), outline=rgb((44, 10, 16), 250), width=1.9)
    # steel plate + green tabard
    body = [(82, 324), (90, 280), (112, 260), (150, 250), (188, 260), (210, 280), (218, 324)]
    c.polygon(body, fill=rgb((68, 82, 94), 255), outline=rgb((16, 22, 28), 255), width=2.3)
    # steel breastplate highlights
    for (x0, y0, x1, y1) in [(102, 286, 116, 272), (110, 296, 132, 270), (190, 282, 174, 266), (186, 300, 166, 274)]:
        c.line([(x0, y0), (x1, y1)], rgb((154, 170, 182), 180), 2.0)
    # green tabard with gold border + club crest
    c.polygon([(128, 264), (150, 310), (172, 264), (166, 258), (134, 258)], fill=rgb((24, 74, 48), 255), outline=rgb(trim, 235), width=1.8)
    _club(c, 150, 286, 26, rgb((246, 206, 108), 255), rgb((90, 56, 18), 245), width=1.0)
    # pauldrons (steel round plates, gold rims)
    for sx in (-1, 1):
        c.ellipse((150 + sx * 58 - 22, 252, 150 + sx * 58 + 22, 292), fill=rgb((88, 104, 118), 255), outline=rgb((18, 24, 30), 255), width=2.2)
        c.ellipse((150 + sx * 58 - 15, 258, 150 + sx * 58 + 15, 284), fill=rgb((118, 136, 150), 255), outline=rgb((246, 208, 118), 225), width=1.6)
        for k in (-1, 0, 1):
            c.circle(150 + sx * 58 + k * 8, 271, 2.2, fill=rgb((244, 208, 124), 255))
    # chainmail neck guard + neck
    c.ellipse((126, 246, 174, 268), fill=rgb((104, 118, 130), 255), outline=rgb((22, 28, 34), 245), width=1.8)
    c.rect((139, 222, 161, 250), fill=rgb((208, 172, 136), 255), outline=rgb((66, 42, 30), 230), width=1.5, radius=3)
    # weathered face
    shade_face(c, 150, 188, 28, 33, base=(214, 180, 142), side=(162, 122, 88), dark=(64, 40, 28))
    for sx in (-1, 1):
        c.polygon([(150 + sx * 24, 172), (150 + sx * 38, 188), (150 + sx * 36, 214), (150 + sx * 28, 204), (150 + sx * 26, 184)], fill=rgb((122, 118, 112), 255))
    # grey brow, steely eyes
    for sx in (-1, 1):
        ex = 150 + sx * 12
        c.ellipse((ex - 7, 184, ex + 7, 192), fill=rgb((240, 234, 220), 255), outline=rgb((38, 26, 20), 240), width=1.3)
        c.circle(ex + sx * 0.8, 188, 2.8, fill=rgb((76, 102, 116), 255))
        c.circle(ex + sx * 0.8, 188, 1.2, fill=rgb((14, 12, 10), 255))
        c.line([(ex - 9, 182 + sx * 1), (ex + 9, 179 - sx * 1)], rgb((206, 198, 184), 250), 2.8)
        c.line([(ex - 8, 178), (ex + 8, 174)], rgb((74, 66, 58), 235), 1.6)
    c.line([(150, 187), (145, 201), (153, 203)], rgb((110, 72, 52), 225), 1.8)
    # full grey beard with braided ends
    beard = [(122, 196), (132, 200), (145, 198), (150, 204), (155, 198), (168, 200), (178, 196), (186, 220), (174, 248), (164, 268), (150, 282), (136, 268), (126, 248), (114, 220)]
    c.polygon(beard, fill=rgb((196, 196, 188), 255), outline=rgb((86, 82, 74), 245), width=1.8)
    for i in range(-3, 4):
        c.line([(150 + i * 7, 212), (150 + i * 5, 252 - abs(i) * 4)], rgb((150, 146, 136), 150), 1.2)
    c.polygon([(150, 204), (132, 197), (122, 206), (140, 211), (150, 209)], fill=rgb((216, 212, 202), 255), outline=rgb((86, 82, 74), 225), width=1.0)
    c.polygon([(150, 204), (168, 197), (178, 206), (160, 211), (150, 209)], fill=rgb((208, 204, 194), 255), outline=rgb((86, 82, 74), 225), width=1.0)
    c.line([(138, 217), (162, 217)], rgb((96, 50, 40), 235), 2.2)
    for bx in (140, 160):
        c.circle(bx, 252, 3.0, fill=rgb((246, 206, 110), 255), outline=rgb((82, 52, 18), 240), width=0.9)
    # steel war-crown with gold trim and club crest
    crown, steel_h, steel_d = [(119, 164), (108, 118), (130, 137), (140, 104), (150, 124), (160, 104), (170, 137), (192, 118), (181, 164)], (178, 194, 206), (44, 56, 68)
    c.polygon(crown, fill=rgb((112, 128, 142), 255), outline=rgb(steel_d, 255), width=2.3)
    c.ellipse((117, 154, 183, 172), fill=rgb((154, 170, 184), 255), outline=rgb((246, 208, 120), 248), width=2.2)
    # nose guard
    c.polygon([(145, 166), (155, 166), (153, 190), (150, 196), (147, 190)], fill=rgb((138, 154, 168), 255), outline=rgb(steel_d, 245), width=1.5)
    _club(c, 150, 160, 18, rgb((246, 204, 104), 255), rgb((84, 52, 18), 245), width=1.0)
    for bx in (130, 170):
        diamond(c, bx, 162, 4.2, rgb((64, 168, 112), 255), rgb((14, 50, 34), 245))
    for bx, by in [(108, 118), (140, 104), (160, 104), (192, 118)]:
        c.circle(bx, by, 3.4, fill=rgb((236, 242, 248), 255), outline=rgb(steel_d, 240), width=1.0)
    # round shield at lower left
    c.circle(98, 304, 23, fill=rgb((54, 70, 80), 255), outline=rgb((18, 24, 30), 255), width=2.4)
    c.circle(98, 304, 19.5, fill=rgb((24, 74, 48), 255), outline=rgb((246, 206, 110), 250), width=2.2)
    _club(c, 98, 304, 25, rgb((246, 206, 110), 255), rgb((84, 52, 18), 240), width=1.0)
    for k in range(8):
        a = 2 * math.pi * k / 8
        c.circle(98 + 23 * math.cos(a), 304 + 23 * math.sin(a), 1.8, fill=rgb((232, 218, 184), 255))
    # great standard pole + crimson-and-green banner at the right
    c.line([(214, 326), (234, 96)], rgb((54, 36, 20), 255), 5.0)
    c.line([(214, 326), (234, 96)], rgb((204, 160, 88), 255), 3.0)
    c.polygon([(234, 94), (243, 108), (233, 116), (224, 108)], fill=rgb((246, 210, 126), 255), outline=rgb((80, 50, 18), 250), width=1.6)
    c.circle(234, 68, 5.0, fill=rgb((255, 224, 146), 255), outline=rgb((80, 50, 18), 250), width=1.3)
    flag = [(233, 112), (250, 128), (248, 166), (240, 158), (232, 168), (196, 158), (186, 140), (204, 122)]
    c.polygon(flag, fill=rgb((154, 28, 38), 255), outline=rgb((44, 10, 14), 255), width=2.2)
    c.line([(232, 114), (198, 140), (230, 164)], rgb((246, 206, 108), 235), 3.0)
    c.line([(232, 114), (230, 164)], rgb((246, 206, 108), 235), 2.4)
    _club(c, 218, 142, 28, rgb((248, 212, 120), 255), rgb((86, 54, 18), 250), width=1.1)
    # raised gauntlet gripping the pole
    c.ellipse((206, 258, 232, 282), fill=rgb((126, 142, 156), 255), outline=rgb((22, 28, 34), 250), width=2.0)
    for k in range(3):
        c.line([(211 + k * 6, 262), (211 + k * 6, 278)], rgb((58, 72, 84), 235), 1.6)
    c.ellipse((212, 280, 232, 300), fill=rgb((88, 102, 116), 255), outline=rgb((22, 28, 34), 250), width=2.0)


COURT_DRAWERS = {
    (10, "spades"): draw_jack_guess,
    (12, "spades"): draw_kings_hex,
    (10, "hearts"): draw_jacks_vow,
    (11, "hearts"): draw_queens_mercy,
    (12, "hearts"): draw_kings_gift,
    (10, "diamonds"): draw_jacks_windfall,
    (11, "diamonds"): draw_queens_gaze,
    (12, "diamonds"): draw_kings_ransom,
    (10, "clubs"): draw_jacks_shakedown,
    (11, "clubs"): draw_queens_command,
    (12, "clubs"): draw_kings_standard,
}


def draw_court_scene(c, rank_idx, suit_key):
    COURT_DRAWERS[(rank_idx, suit_key)](c)


def draw_joker_art(c, variant):
    # dark arcane background (not arch) with rays and stars
    accent1, accent2 = ((220, 72, 48), (238, 194, 94)) if variant == 0 else ((64, 168, 220), (238, 194, 94))
    g = Canvas(c.w, c.h)
    g.circle(150, 208, 96, fill=rgb(accent1, 80))
    c.paste(g.blur(22))
    cx, cy = 150, 206
    for r, w, a in [(98, 1.6, 130), (90, 0.9, 100), (64, 1.2, 110)]:
        c.circle(cx, cy, r, outline=rgb(accent2, a), width=w)
    for i in range(24):
        ang = 2 * math.pi * i / 24
        r0, r1 = 98, 108 if i % 2 == 0 else 104
        c.line([(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))], rgb(accent2, 180), 1.2)
    # tiny stars
    rng = random.Random(51 + variant)
    for _ in range(26):
        ang = rng.uniform(0, 2 * math.pi)
        r = rng.uniform(86, 118)
        x, y = cx + r * math.cos(ang), cy + 4 + r * 0.9 * math.sin(ang)
        if 48 < x < 252 and 62 < y < 346:
            c.polygon(four_point_star(x, y, rng.uniform(2.0, 4.2)), fill=rgb(accent2, rng.randint(120, 230)))
    # shoulders: dramatic high-collar robe
    robe = (78, 26, 58) if variant == 0 else (22, 52, 92)
    c.polygon([(86, 330), (92, 284), (118, 262), (150, 252), (182, 262), (208, 284), (214, 330)], fill=rgb(mix(robe, (16, 12, 22), 0.3), 255), outline=rgb((18, 12, 20), 255), width=2.2)
    # high collar points
    c.polygon([(114, 266), (92, 230), (128, 248)], fill=rgb(accent1, 255), outline=rgb((26, 16, 22), 255), width=2.0)
    c.polygon([(186, 266), (208, 230), (172, 248)], fill=rgb(accent1, 255), outline=rgb((26, 16, 22), 255), width=2.0)
    # ruff
    for i in range(9):
        x = 102 + i * 12
        c.circle(x, 258 + abs(4 - i) * 0.9, 8.5, fill=rgb(mix(accent2, (250, 238, 204), 0.35), 255), outline=rgb((56, 34, 20), 235), width=1.3)
    # neck
    c.rect((140, 234, 160, 258), fill=rgb((218, 186, 152), 255), outline=rgb((68, 44, 34), 230), width=1.5)
    # face - mask-like jester with glowing eyes
    face_base = (238, 222, 202) if variant == 0 else (212, 222, 236)
    shade_face(c, 150, 198, 27, 31, base=face_base, side=(164, 134, 122), dark=(46, 30, 36))
    # eye diamonds (harlequin makeup)
    for sx in (-1, 1):
        ex = 150 + sx * 12
        c.polygon([(ex, 185), (ex + 8, 194), (ex, 203), (ex - 8, 194)], fill=rgb(accent1, 200))
        c.ellipse((ex - 5.8, 190, ex + 5.8, 198), fill=rgb((250, 244, 224), 255), outline=rgb((30, 20, 26), 240), width=1.2)
        c.circle(ex + sx * 1.2, 194, 3.0, fill=rgb(mix(accent1, (20, 16, 26), 0.35), 255))
        c.circle(ex - 1.2, 193, 1.0, fill=rgb((255, 255, 255), 230))
    c.line([(150, 196), (147, 208), (152, 209)], rgb((108, 74, 64), 210), 1.6)
    # painted grin
    c.polygon([(134, 212), (150, 218), (166, 212), (158, 223), (150, 226), (142, 223)], fill=rgb((142, 30, 40), 245), outline=rgb((54, 20, 26), 230), width=1.2)
    # three-pointed jester hat with bells, floppy
    hat1 = mix(accent1, (120, 20, 30), 0.15)
    hat2 = mix(accent1, (20, 40, 100), 0.35)
    pts_left = [(124, 184), (96, 156), (66, 144), (78, 124), (98, 132), (120, 152), (136, 174)]
    pts_mid = [(134, 174), (150, 126), (150, 92), (166, 126), (166, 174)]
    pts_right = [(176, 184), (204, 156), (234, 144), (222, 124), (202, 132), (180, 152), (164, 174)]
    for pts, col in [(pts_left, hat2), (pts_right, hat2), (pts_mid, hat1)]:
        c.polygon(pts, fill=rgb(col, 255), outline=rgb((22, 14, 24), 255), width=2.2)
    # stripes on points
    c.line([(104, 146), (116, 168), (130, 178)], rgb(accent2, 200), 2.2)
    c.line([(196, 146), (184, 168), (170, 178)], rgb(accent2, 200), 2.2)
    c.ellipse((116, 168, 184, 188), fill=rgb(accent2, 245), outline=rgb((46, 28, 16), 255), width=2.0)
    c.ellipse((123, 174, 177, 184), fill=rgb(mix(accent2, (90, 56, 20), 0.25), 255))
    for bx, by, dirx in [(78, 124, -4), (150, 92, 0), (222, 124, 4)]:
        c.line([(bx - dirx, by + 12), (bx, by + 4)], rgb(accent2, 235), 2.0)
        c.circle(bx, by, 9.5, fill=rgb(mix(accent2, (255, 246, 214), 0.2), 255), outline=rgb((66, 42, 18), 255), width=1.9)
        c.circle(bx, by + 5, 2.3, fill=rgb((50, 30, 16), 255))
        c.line([(bx - 6, by + 2.5), (bx + 6, by + 2.5)], rgb((90, 58, 24), 230), 1.3)
    # glowing orb held in front, with flame
    ox, oy = 150, 304
    g2 = Canvas(c.w, c.h)
    g2.circle(ox, oy, 26, fill=rgb(accent1, 150))
    c.paste(g2.blur(11))
    c.circle(ox, oy, 15.5, fill=rgb(mix(accent1, (30, 24, 40), 0.25), 255), outline=rgb(accent2, 250), width=2.2)
    c.circle(ox, oy, 8.5, fill=rgb(mix(accent1, (255, 240, 190), 0.55), 255))
    c.circle(ox - 5, oy - 5, 3.2, fill=rgb((255, 250, 225), 220))
    # hands cupping orb
    c.ellipse((126, 300, 144, 318), fill=rgb((222, 188, 152), 255), outline=rgb((62, 40, 30), 230), width=1.5)
    c.ellipse((156, 300, 174, 318), fill=rgb((222, 188, 152), 255), outline=rgb((62, 40, 30), 230), width=1.5)


def draw_ace(c, suit_key):
    col = SUIT_COLORS[suit_key]
    accent = SUIT_ACCENTS[suit_key]
    cx, cy = 150, 216
    # fiery aura for all aces
    g = Canvas(c.w, c.h)
    g.circle(cx, cy, 86, fill=(255, 136, 48, 95))
    c.paste(g.blur(18))
    ink = (92, 56, 26)
    for r, w, a in [(92, 1.8, 125), (83, 0.9, 100), (68, 1.2, 110), (42, 1.0, 90)]:
        c.circle(cx, cy, r, outline=rgb(ink, a), width=w)
    # star points
    for k in range(2):
        pts = []
        for i in range(8):
            ang = -math.pi / 2 + 2 * math.pi * i * 3 / 8 + k * math.pi / 8
            pts.append((cx + 90 * math.cos(ang), cy + 90 * math.sin(ang)))
        c.polygon(pts, outline=rgb(INK_SOFT, 85), width=1.1)
    for i in range(24):
        ang = 2 * math.pi * i / 24
        r0, r1 = 92, 100 if i % 2 == 0 else 96
        c.line([(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))], rgb(ink, 135), 1.1)
    # flame motifs beneath suit
    for sx in (-1, 1):
        fx, fy = cx + sx * 40, cy + 56
        c.polygon([(fx, fy - 20), (fx + 12, fy), (fx + 4, fy + 16), (fx - 8, fy + 14), (fx - 14, fy - 2)], fill=rgb((236, 132, 44), 150), outline=rgb((120, 56, 20), 150), width=1.1)
        c.polygon([(fx, fy - 8), (fx + 6, fy + 2), (fx + 1, fy + 10), (fx - 5, fy + 7)], fill=rgb((250, 200, 92), 170))
    # shadow + big suit
    draw_suit(c, suit_key, cx + 3, cy + 4, 112, rgb((30, 16, 12), 60), rot=0)
    draw_suit(c, suit_key, cx, cy, 112, rgb(col, 255), outline=rgb(mix(col, (0, 0, 0), 0.35), 220), hi=rgb((255, 255, 255), 95))
    # gold inner glint, small gem on top
    draw_suit(c, suit_key, cx - 1, cy - 1, 60, rgb(mix(col, (255, 230, 170), 0.22), 255))
    c.circle(cx + 33, cy - 37, 7.5, fill=rgb((255, 150, 56), 240), outline=rgb((110, 50, 18), 220), width=1.4)
    c.circle(cx + 31.5, cy - 38.5, 2.6, fill=rgb((255, 240, 190), 240))


def draw_joker_card(c, variant):
    # specialised dark background with stars and corner accents
    W, H = 300, 420
    accent1, accent2 = ((222, 76, 50), (244, 206, 112)) if variant == 0 else ((68, 172, 224), (244, 206, 112))
    # outer frame
    c.rect((7, 7, W - 7, H - 7), outline=rgb((222, 184, 108), 240), width=2.6, radius=12)
    c.rect((14, 14, W - 14, H - 14), outline=rgb(accent1, 205), width=1.3, radius=8)
    c.rect((20, 20, W - 20, H - 20), outline=rgb(accent2, 110), width=0.8, radius=6)
    # corner stars + JOKER text
    for (x, y) in [(34, 34), (W - 34, 34), (34, H - 34), (W - 34, H - 34)]:
        c.polygon(four_point_star(x, y, 8, 0.3), fill=rgb(accent2, 220))
    f_j = font("Cinzel.ttf", 20, 900)
    c.text((40, 40), "J", f_j, rgb((244, 222, 166)), anchor="mm")
    c.text((W - 40, H - 40), "J", f_j, rgb((244, 222, 166)), anchor="mm")
    draw_sparkle(c, 40, 62, 3.2, rgb(accent2, 200))
    draw_sparkle(c, W - 40, H - 62, 3.2, rgb(accent2, 200))
    # vertical JOKER lettering along left/right
    f_v = font("Cinzel.ttf", 12.5, 900)
    for i, ch in enumerate("JOKER"):
        c.text((29, 112 + i * 20), ch, f_v, rgb(accent_light(accent2), 235), anchor="mm")
    # art
    draw_joker_art(c, variant)
    # ribbon — same large fit-to-width treatment as every other card
    _draw_ribbon(
        c,
        "MASTER VELEHO · JOKER",
        rgb(mix(accent1, (20, 14, 26), 0.35), 240),
        rgb((250, 232, 184), 255),
        rgb(accent2, 225),
        22.0,
        278.0,
        354.0,
        396.0,
        max_fs=18.5,
    )


def accent_light(c):
    return mix(c, (255, 244, 208), 0.28)


def make_card(card_id, path):
    W, H = 300, 420
    if card_id >= 52:
        variant = card_id - 52
        c, _, _ = card_canvas(is_dark=True)
        # deep purple/blue gradient tint
        import numpy as np
        arr = np.asarray(c.img).astype(np.float32)
        tint = np.array([64, 40, 96] if variant == 0 else [22, 54, 96], dtype=np.float32)
        arr[..., :3] = arr[..., :3] * 0.62 + tint[None, None, :] * 0.38
        # stars in background
        rng = random.Random(120 + variant)
        for _ in range(55):
            x, y = rng.uniform(26, W - 26), rng.uniform(26, H - 26)
            c.circle(x, y, rng.uniform(0.6, 1.6), fill=rgb(GOLD_LIGHT, rng.randint(50, 150)))
        c.d = ImageDraw.Draw(c.img, "RGBA")
        draw_joker_card(c, variant)
        finish_card(c, W, H, path)
        return
    suit_idx, rank_idx = card_id // 13, card_id % 13
    suit_key = SUITS[suit_idx]
    rank_glyph, _ = RANK_INFO[rank_idx]
    dark = False
    special_dark = (suit_key == "spades" and rank_idx == 11)  # Cursed Queen
    if special_dark:
        c, _, _ = card_canvas(is_dark=True)
        import numpy as np
        arr = np.asarray(c.img).astype(np.float32)
        tint = np.array([64, 22, 44], dtype=np.float32)
        arr[..., :3] = arr[..., :3] * 0.65 + tint[None, None, :] * 0.35
        c.d = ImageDraw.Draw(c.img, "RGBA")
        dark = True
        accent = SUIT_ACCENTS[suit_key]
        card_common_frame(c, W, H, suit_key, dark=dark)
        g = Canvas(W, H)
        g.circle(150, 212, 105, fill=rgb(accent if dark else SUIT_COLORS[suit_key], 40 if dark else 24))
        c.paste(g.blur(26))
        draw_rank_index(c, rank_glyph, suit_key, dark=dark)
        draw_queen(c, suit_key, spade_queen=True)
        draw_ribbon_label(c, "CURSED QUEEN", dark=True, suit_key=suit_key)
        finish_card(c, W, H, path)
        return
    if rank_idx >= 10:
        # Every other court card has its own dark special card, palette and scene.
        meta = COURT_META[(rank_idx, suit_key)]
        c, _, _ = court_canvas(meta["tint"])
        accent = meta["glow"]
        card_common_frame(c, W, H, suit_key, dark=True, accent=accent)
        g = Canvas(W, H)
        g.circle(150, 212, 105, fill=rgb(accent, 30))
        c.paste(g.blur(28))
        draw_rank_index(c, rank_glyph, suit_key, dark=True)
        draw_court_scene(c, rank_idx, suit_key)
        draw_ribbon_label(c, meta["label"], dark=True, suit_key=suit_key)
        finish_card(c, W, H, path)
        return
    c, _, _ = card_canvas(is_dark=False)
    accent = SUIT_ACCENTS[suit_key]
    card_common_frame(c, W, H, suit_key, dark=dark)
    # soft radial background aura based on suit
    g = Canvas(W, H)
    g.circle(150, 212, 105, fill=rgb(accent if dark else SUIT_COLORS[suit_key], 40 if dark else 24))
    c.paste(g.blur(26))
    draw_rank_index(c, rank_glyph, suit_key, dark=dark)
    if rank_idx == 0:  # Ace
        draw_ace(c, suit_key)
        draw_ribbon_label(c, "FIREBALL", dark=dark, suit_key=suit_key)
    elif 1 <= rank_idx <= 9:
        rank_num = rank_idx + 1
        aura = None
        if 3 <= rank_num <= 7:
            aura = (46, 48, 92) if suit_key in ("spades", "clubs") else (172, 40, 36)
        draw_pip_layout(c, rank_num, suit_key, aura=aura)
        if rank_num == 2:
            draw_ribbon_label(c, "DUEL · 2", dark=dark, suit_key=suit_key)
        elif 3 <= rank_num <= 7:
            if suit_key in ("spades", "clubs"):
                draw_ribbon_label(c, f"BLACK MAGIC · {rank_num}", dark=dark, suit_key=suit_key)
            else:
                draw_ribbon_label(c, f"PROTECTION · {rank_num}", dark=dark, suit_key=suit_key)
        elif rank_num == 8:
            draw_ribbon_label(c, "WARD · 3", dark=dark, suit_key=suit_key)
        elif rank_num == 9:
            draw_ribbon_label(c, "NINTH WAVE · 9", dark=dark, suit_key=suit_key)
        else:  # 10
            draw_ribbon_label(c, "DRAW 2 · BOTTOM 1", dark=dark, suit_key=suit_key)
    finish_card(c, W, H, path)

def make_cards(only_missing=False):
    os.makedirs(os.path.join(OUT, "cards"), exist_ok=True)
    back = os.path.join(OUT, "ui", "card_back.png")
    os.makedirs(os.path.dirname(back), exist_ok=True)
    if not (only_missing and os.path.exists(back)):
        make_card_back(back)
        print("card_back")
    for cid in range(54):
        p = os.path.join(OUT, "cards", f"card_{cid:02d}.png")
        if only_missing and os.path.exists(p):
            continue
        make_card(cid, p)
        print("card", cid)


# ----------------------------------------------------------------------------
# PORTRAITS
# ----------------------------------------------------------------------------
def make_portrait(pid, path):
    W = H = 180
    c = Canvas(W, H)
    cx, cy = W / 2, H / 2
    # transparent circular alpha mask
    mask = Image.new("L", (W * S, H * S), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, W * S - 1, H * S - 1), fill=255)

    specs = [
        dict(key="player", bg1=(92, 28, 26), bg2=(22, 12, 20), accent=(236, 190, 96), robe=(132, 28, 34), trim=(232, 186, 86), skin=(232, 198, 158), hair=(188, 180, 164), hat="wizard", eyes=(62, 42, 28)),
        dict(key="morvan", bg1=(20, 74, 66), bg2=(8, 22, 26), accent=(100, 218, 170), robe=(26, 84, 68), trim=(198, 168, 88), skin=(210, 174, 134), hair=(44, 34, 26), hat="hood", eyes=(128, 224, 168)),
        dict(key="selene", bg1=(30, 64, 112), bg2=(8, 16, 36), accent=(160, 214, 255), robe=(36, 78, 132), trim=(214, 224, 236), skin=(242, 216, 186), hair=(214, 220, 232), hat="crown", eyes=(88, 164, 232)),
        dict(key="azrael", bg1=(66, 30, 102), bg2=(14, 10, 24), accent=(196, 132, 250), robe=(46, 30, 72), trim=(142, 180, 224), skin=(174, 162, 186), hair=(26, 20, 34), hat="hood", eyes=(210, 130, 255)),
    ]
    sp = specs[pid]
    # background gradient
    import numpy as np
    yy, xx = np.mgrid[0:H * S, 0:W * S].astype(np.float32)
    d = np.sqrt(((xx - cx * S) / (W * S * 0.55)) ** 2 + ((yy - cy * S) / (H * S * 0.55)) ** 2)
    t = np.clip(d, 0, 1)[..., None]
    arr = np.array(sp["bg1"], dtype=np.float32)[None, None, :] * (1 - t) + np.array(sp["bg2"], dtype=np.float32)[None, None, :] * t
    n = noise_layer(W * S, H * S, 400 + pid, scales=((1.2, 7), (4, 5)))
    arr = np.clip(arr + n[..., None] * 7, 0, 255).astype(np.uint8)
    c.img = Image.fromarray(arr, "RGB").convert("RGBA")
    c.d = ImageDraw.Draw(c.img, "RGBA")
    # magic circle / rays behind figure
    g = Canvas(W, H)
    g.circle(cx, cy, 70, fill=rgb(sp["accent"], 65))
    c.paste(g.blur(18))
    for r, w, a in [(76, 1.6, 130), (68, 0.9, 100), (52, 1.0, 90)]:
        c.circle(cx, cy, r, outline=rgb(sp["accent"], a), width=w)
    for i in range(36):
        ang = 2 * math.pi * i / 36
        r0, r1 = 68, 76 if i % 3 == 0 else 72
        c.line([(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))], rgb(sp["accent"], 130), 1.1)
    for i in range(8):
        ang = -math.pi / 2 + 2 * math.pi * i * 3 / 8
        pts = []
        for r in (52, 40):
            pass
    # star polygon
    pts = [(cx + 56 * math.cos(-math.pi / 2 + 2 * math.pi * i * 3 / 8), cy + 56 * math.sin(-math.pi / 2 + 2 * math.pi * i * 3 / 8)) for i in range(8)]
    c.polygon(pts, outline=rgb(sp["accent"], 85), width=1.1)
    rng = random.Random(500 + pid)
    for _ in range(16):
        x, y = rng.uniform(22, W - 22), rng.uniform(18, H - 30)
        if ((x - cx) ** 2 + (y - 62) ** 2) > 42 ** 2:
            c.circle(x, y, rng.uniform(0.7, 1.8), fill=rgb(sp["accent"], rng.randint(90, 200)))

    robe, trim, skin, hair, accent = sp["robe"], sp["trim"], sp["skin"], sp["hair"], sp["accent"]
    # shoulders
    c.ellipse((22, 118, 158, 218), fill=rgb(mix(robe, (12, 10, 18), 0.25), 255), outline=rgb((16, 12, 18), 255), width=2.2)
    # inner robe center / V trim
    c.polygon([(72, 132), (90, 164), (108, 132), (118, 210), (62, 210)], fill=rgb(mix(robe, accent, 0.16), 255), outline=rgb(trim, 210), width=2.0)
    c.line([(90, 164), (90, 204)], rgb(trim, 190), 1.8)
    # neck
    c.rect((80, 108, 100, 136), fill=rgb(mix(skin, (90, 60, 44), 0.2), 255), outline=rgb((40, 26, 20), 220), width=1.6, radius=4)

    def coat_of_arms_trim():
        pass

    if pid == 2:
        # Selene: long silver hair behind shoulders + gown
        for sx in (-1, 1):
            c.polygon([(cx + sx * 22, 68), (cx + sx * 50, 92), (cx + sx * 56, 150), (cx + sx * 42, 174), (cx + sx * 28, 138), (cx + sx * 28, 96)], fill=rgb(hair, 255), outline=rgb((60, 74, 98), 230), width=1.8)
            c.line([(cx + sx * 36, 102), (cx + sx * 43, 144)], rgb((138, 156, 184), 170), 1.8)
        # face
        shade_face(c, 90, 88, 22, 28, base=skin, side=(196, 160, 132), dark=(66, 48, 44))
        # hair front
        c.polygon([(66, 72), (90, 54), (114, 72), (122, 98), (110, 84), (90, 74), (70, 84), (58, 98)], fill=rgb(hair, 255), outline=rgb((104, 122, 146), 230), width=1.6)
        # tiara / crescent crown
        c.polygon([(66, 68), (58, 42), (76, 56), (90, 32), (104, 56), (122, 42), (114, 68)], fill=rgb((222, 232, 244), 255), outline=rgb((60, 76, 104), 255), width=2.0)
        c.ellipse((68, 62, 112, 74), fill=rgb((196, 212, 232), 255), outline=rgb((60, 76, 104), 240), width=1.6)
        c.circle(90, 64, 4.4, fill=rgb((70, 145, 228), 250), outline=rgb((40, 60, 96), 240), width=1.0)
        # crescent above
        c.circle(90, 34, 14, fill=rgb((226, 236, 248), 240), outline=rgb((70, 90, 124), 220), width=1.4)
        c.circle(96, 30, 12, fill=rgb(mix(sp["bg1"], sp["bg2"], 0.4), 255))
        # eyes
        for sx in (-1, 1):
            ex = 90 + sx * 9.5
            c.ellipse((ex - 6, 84, ex + 6, 91), fill=rgb((246, 244, 238), 255), outline=rgb((40, 34, 40), 240), width=1.3)
            c.circle(ex + sx * 1, 87.5, 3.0, fill=rgb((62, 132, 214), 255))
            c.circle(ex + sx * 1, 87.5, 1.2, fill=rgb((12, 14, 24), 255))
            c.line([(ex - 6, 79), (ex + 6, 78)], rgb((98, 84, 80), 230), 1.6)
        c.line([(90, 89), (87, 99), (92, 100)], rgb((152, 108, 92), 210), 1.5)
        c.polygon([(83, 104), (90, 102), (97, 104), (90, 109)], fill=rgb((152, 44, 58), 240))
        # earrings / necklace
        for sx in (-1, 1):
            c.circle(90 + sx * 22, 97, 3.0, fill=rgb((180, 216, 250), 250), outline=rgb((54, 76, 110), 220), width=1.0)
        c.circle(90, 126, 4.0, fill=rgb((180, 216, 250), 250), outline=rgb(trim, 240), width=1.2)
    else:
        # hooded / hatted wizard figures
        if pid == 0:
            # red wizard hat
            # cone behind head base
            c.polygon([(48, 80), (46, 56), (60, 38), (86, 16), (102, 22), (104, 46), (118, 78)], fill=rgb(mix(robe, (150, 36, 38), 0.55), 255), outline=rgb((36, 18, 20), 255), width=2.4)
            # floppy tip
            c.polygon([(78, 26), (88, 10), (112, 4), (120, 14), (106, 22), (102, 36)], fill=rgb(mix(robe, (150, 36, 38), 0.55), 255), outline=rgb((36, 18, 20), 255), width=2.2)
            c.line([(60, 54), (78, 48), (96, 54)], rgb((92, 22, 24), 160), 2.0)
            # brim
            c.ellipse((40, 66, 140, 92), fill=rgb(mix(robe, (150, 36, 38), 0.5), 255), outline=rgb((32, 18, 20), 255), width=2.2)
            c.ellipse((44, 70, 136, 86), fill=rgb(trim, 235))
            c.circle(90, 78, 6.0, fill=rgb(CRIMSON, 255), outline=rgb((52, 28, 16), 240), width=1.4)
            draw_sparkle(c, 72, 46, 3.4, rgb(GOLD_LIGHT, 220))
            draw_sparkle(c, 104, 34, 2.8, rgb(GOLD_LIGHT, 200))
            # grey hair sides
            for sx in (-1, 1):
                c.polygon([(90 + sx * 22, 80), (90 + sx * 32, 92), (90 + sx * 30, 116), (90 + sx * 22, 106)], fill=rgb(hair, 255), outline=rgb((80, 74, 66), 210), width=1.3)
        else:
            # pointed hood frames face
            hood_col = mix(robe, (sp["bg1"]), 0.25)
            c.polygon([(42, 132), (46, 82), (60, 44), (90, 20), (120, 44), (134, 82), (138, 132), (118, 116), (112, 78), (90, 62), (68, 78), (62, 116)], fill=rgb(hood_col, 255), outline=rgb((14, 12, 20), 255), width=2.3)
            # inner hood shadow
            c.ellipse((64, 54, 116, 130), fill=rgb(mix(sp["bg2"], (0, 0, 0), 0.35), 255), outline=rgb(trim, 170), width=1.4)
        # face
        shade_face(c, 90, 90, 21, 26, base=skin, side=mix(skin, (80, 50, 44), 0.35), dark=(50, 34, 30) if pid != 2 else (66, 48, 44))
        # eyes - wizard 0 normal, others glowing
        if pid == 0:
            for sx in (-1, 1):
                ex = 90 + sx * 8.5
                c.ellipse((ex - 5.2, 86, ex + 5.2, 92), fill=rgb((244, 234, 214), 255), outline=rgb((52, 36, 28), 230), width=1.2)
                c.circle(ex + sx * 0.9, 89, 2.5, fill=rgb(sp["eyes"], 255))
                c.line([(ex - 6, 81 + (1 if sx == 1 else 0)), (ex + 6, 81)], rgb((196, 190, 176), 240), 3.0)
            c.line([(90, 91), (87, 100), (92, 101)], rgb((130, 88, 66), 210), 1.5)
            # big grey beard
            c.polygon([(68, 100), (78, 104), (90, 102), (102, 104), (112, 100), (116, 118), (104, 138), (96, 154), (90, 160), (84, 154), (76, 138), (64, 118)], fill=rgb((214, 206, 190), 255), outline=rgb((104, 92, 80), 240), width=1.8)
            for i in range(-2, 3):
                c.line([(90 + i * 6, 108), (90 + i * 4, 148 - abs(i) * 4)], rgb((158, 146, 128), 140), 1.2)
            c.polygon([(90, 103), (78, 99), (72, 106), (84, 108)], fill=rgb((232, 224, 208), 255), outline=rgb((104, 92, 80), 180), width=1.0)
            c.polygon([(90, 103), (102, 99), (108, 106), (96, 108)], fill=rgb((232, 224, 208), 255), outline=rgb((104, 92, 80), 180), width=1.0)
        else:
            # hooded: glowing eyes, beard / gaunt features
            for sx in (-1, 1):
                ex = 90 + sx * 8.5
                g2 = Canvas(W, H)
                g2.circle(ex, 89, 6.5, fill=rgb(sp["eyes"], 140))
                c.paste(g2.blur(4))
                c.ellipse((ex - 5.5, 86, ex + 5.5, 92), fill=rgb(mix(sp["eyes"], (0, 0, 0), 0.55), 255), outline=rgb(mix(sp["eyes"], (255, 255, 255), 0.3), 230), width=1.1)
                c.circle(ex + sx * 0.8, 89, 2.2, fill=rgb(sp["eyes"], 255))
                c.line([(ex - 6, 82), (ex + 6, 80 + sx * 0.5)], rgb((32, 26, 32), 240), 2.4)
            c.line([(90, 91), (87, 100), (92, 101)], rgb((70, 48, 44), 220), 1.5)
            if pid == 1:
                # dark beard, moustache
                c.polygon([(70, 102), (80, 104), (90, 103), (100, 104), (110, 102), (112, 116), (102, 138), (90, 152), (78, 138), (68, 116)], fill=rgb((38, 30, 24), 255), outline=rgb((16, 12, 12), 240), width=1.8)
                for i in range(-2, 3):
                    c.line([(90 + i * 5.5, 108), (90 + i * 4, 142 - abs(i) * 5)], rgb((84, 66, 48), 160), 1.2)
                c.polygon([(90, 104), (78, 100), (72, 108), (84, 109)], fill=rgb((48, 38, 30), 255))
                c.polygon([(90, 104), (102, 100), (108, 108), (96, 109)], fill=rgb((48, 38, 30), 255))
            else:
                # Azrael: gaunt, sharp goatee, dark veins
                c.polygon([(80, 108), (90, 106), (100, 108), (96, 124), (90, 138), (84, 124)], fill=rgb((28, 22, 34), 255), outline=rgb((12, 10, 16), 240), width=1.6)
                c.line([(90, 106), (90, 112)], rgb((80, 64, 84), 180), 1.2)
                c.line([(76, 82), (72, 92), (76, 98)], rgb(mix(sp["eyes"], (20, 16, 28), 0.5), 150), 1.0)
                c.line([(104, 84), (108, 92)], rgb(mix(sp["eyes"], (20, 16, 28), 0.5), 150), 1.0)
            # hood rim foreground
            c.polygon([(60, 80), (66, 56), (78, 42), (90, 34), (102, 42), (114, 56), (120, 80), (108, 64), (90, 56), (72, 64)], fill=rgb(hood_col, 255), outline=rgb(trim, 160), width=1.4)
            # amulet / trim
            c.circle(90, 126, 4.2, fill=rgb(sp["eyes"], 230), outline=rgb(trim, 240), width=1.2)
    # decorative trim on robes
    c.line([(50, 156), (66, 140)], rgb(trim, 200), 2.2)
    c.line([(130, 156), (114, 140)], rgb(trim, 200), 2.2)
    c.line([(52, 166), (68, 150)], rgb(trim, 110), 1.2)
    c.line([(128, 166), (112, 150)], rgb(trim, 110), 1.2)
    # outer gold ring + dark edge
    c.circle(cx, cy, 87.5, outline=rgb((8, 12, 20), 255), width=5.0)
    c.circle(cx, cy, 86.0, outline=rgb(GOLD, 255), width=2.8)
    c.circle(cx, cy, 81.0, outline=rgb(GOLD_DARK, 180), width=1.0)
    # gap ring ornaments
    for i in range(24):
        ang = 2 * math.pi * i / 24
        c.circle(cx + 86 * math.cos(ang), cy + 86 * math.sin(ang), 1.6, fill=rgb(GOLD_LIGHT if i % 2 == 0 else GOLD_DARK, 230))
    # apply mask
    c.img.putalpha(mask)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    c.finish(W, H).save(path, "PNG", optimize=True)


def make_portraits():
    for pid in range(4):
        p = os.path.join(OUT, "portraits", f"player_{pid}.png")
        make_portrait(pid, p)
        print("portrait", pid)


# ----------------------------------------------------------------------------
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", choices=["board", "cards", "portraits"], default=None)
    ap.add_argument("--missing-cards", action="store_true")
    args = ap.parse_args()
    os.makedirs(OUT, exist_ok=True)
    if args.only in (None, "board"):
        make_board(os.path.join(OUT, "ui", "board_bg.png"))
        print("board")
    if args.only in (None, "cards"):
        make_cards(only_missing=args.missing_cards)
    if args.only in (None, "portraits"):
        make_portraits()


if __name__ == "__main__":
    main()
