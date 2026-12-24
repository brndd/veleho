#!/usr/bin/env python3
"""Procedural art generator for VELEHO 2.0.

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
PIP_LABELS = {
    2: ("COMPARE", "VERTAA KÄSIKORTIT"),
    3: ("MUSTA MAGIA · 3", "BLACK MAGIC PAIR"),
    4: ("MUSTA MAGIA · 4", "BLACK MAGIC PAIR"),
    5: ("MUSTA MAGIA · 5", "BLACK MAGIC PAIR"),
    6: ("MUSTA MAGIA · 6", "BLACK MAGIC PAIR"),
    7: ("MUSTA MAGIA · 7", "BLACK MAGIC PAIR"),
    8: ("IMMUNITY", "UNTIL YOUR NEXT TURN"),
    9: ("MANDATORY", "PLAY IF HOLDING 3–7"),
    10: ("DRAW 2 · RETURN 2", "TO THE BOTTOM OF THE DECK"),
}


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


def card_common_frame(c, W, H, suit_key, dark=False):
    accent = SUIT_ACCENTS.get(suit_key, GOLD)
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


def draw_ribbon_label(c, text, sub=None, dark=False, suit_key="spades"):
    W, H = 300, 420
    accent = SUIT_ACCENTS.get(suit_key, GOLD)
    if dark:
        bg = rgb((12, 11, 20), 205)
        fg = rgb((242, 214, 148), 245)
        line = rgb(accent, 170)
    else:
        bg = rgb(SUIT_COLORS[suit_key], 225)
        fg = rgb((246, 226, 178), 250)
        line = rgb(GOLD_LIGHT, 175)
    y0, y1 = 360, 394
    c.rect((34, y0, W - 34, y1), fill=bg, outline=line, width=1.0, radius=8)
    # ribbon tails
    for sgn in (-1, 1):
        x = W / 2 + sgn * (W / 2 - 30)
        c.polygon([(x, y0 + 5), (x + sgn * 13, y0 + 5), (x + sgn * 8, (y0 + y1) / 2), (x + sgn * 13, y1 - 5), (x, y1 - 5)], fill=bg, outline=line, width=1.0)
    fs = 13.0 if len(text) <= 16 else 11.2
    f = font("Cinzel.ttf", fs, 800)
    c.text((W / 2, (y0 + y1) / 2 - 0.5), text, f, fg, anchor="mm")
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
    # ribbon
    y0, y1 = 358, 394
    c.rect((30, y0, W - 30, y1), fill=rgb(mix(accent1, (20, 14, 26), 0.35), 235), outline=rgb(accent2, 220), width=1.2, radius=8)
    f = font("Cinzel.ttf", 11.4, 800)
    c.text((W / 2, (y0 + y1) / 2), "MASTER VELEHO · JOKER", f, rgb((248, 226, 170), 250), anchor="mm")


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
    special_dark = (suit_key == "spades" and rank_idx == 11)  # Pata Q
    if special_dark:
        c, _, _ = card_canvas(is_dark=True)
        import numpy as np
        arr = np.asarray(c.img).astype(np.float32)
        tint = np.array([64, 22, 44], dtype=np.float32)
        arr[..., :3] = arr[..., :3] * 0.65 + tint[None, None, :] * 0.35
        c.d = ImageDraw.Draw(c.img, "RGBA")
        dark = True
    else:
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
            draw_ribbon_label(c, "COMPARE", dark=dark, suit_key=suit_key)
        elif 3 <= rank_num <= 7:
            if suit_key in ("spades", "clubs"):
                draw_ribbon_label(c, f"BLACK MAGIC · {rank_num}", dark=dark, suit_key=suit_key)
            else:
                draw_ribbon_label(c, f"PROTECTION · {rank_num}", dark=dark, suit_key=suit_key)
        elif rank_num == 8:
            draw_ribbon_label(c, "IMMUNITY · 8", dark=dark, suit_key=suit_key)
        elif rank_num == 9:
            draw_ribbon_label(c, "MANDATORY · 9", dark=dark, suit_key=suit_key)
        else:  # 10
            draw_ribbon_label(c, "DRAW 2 · RETURN 2", dark=dark, suit_key=suit_key)
    elif rank_idx == 10:  # Jack
        draw_jack(c, suit_key)
        # corner mini pips already top-left; ribbon
        draw_ribbon_label(c, "GUESS · J", dark=dark, suit_key=suit_key)
    elif rank_idx == 11:  # Queen
        draw_queen(c, suit_key, spade_queen=special_dark)
        if special_dark:
            draw_ribbon_label(c, "PATA Q · HIGHEST", dark=True, suit_key=suit_key)
        else:
            draw_ribbon_label(c, "PEEK · Q", dark=dark, suit_key=suit_key)
    elif rank_idx == 12:  # King
        draw_king(c, suit_key)
        draw_ribbon_label(c, "SWAP · K", dark=dark, suit_key=suit_key)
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
