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
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "generated")
FONTS = os.path.join(ROOT, "assets", "fonts")

# Supersampling factor: every canvas is authored in design pixels and rendered
# at S x resolution before being downsampled with Lanczos.
S = 3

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
# Suit glyphs (single closed-contour vector shapes, size = full height in design px)
# ----------------------------------------------------------------------------
def _circle_intersections(x0, y0, r0, x1, y1, r1):
    """Two intersection points of circles (x0,y0,r0) and (x1,y1,r1)."""
    dx, dy = x1 - x0, y1 - y0
    d = math.hypot(dx, dy)
    a = (r0 * r0 - r1 * r1 + d * d) / (2.0 * d)
    h = math.sqrt(max(0.0, r0 * r0 - a * a))
    xm = x0 + a * dx / d
    ym = y0 + a * dy / d
    rx = -dy * (h / d)
    ry = dx * (h / d)
    return (xm + rx, ym + ry), (xm - rx, ym - ry)


def _arc_points(cx, cy, r, a0, a1, n=18, ccw=True):
    """Sample circular arc from angle a0 to a1 in chosen winding direction."""
    if ccw:
        while a1 <= a0:
            a1 += 2.0 * math.pi
    else:
        while a1 >= a0:
            a1 -= 2.0 * math.pi
    return [(cx + r * math.cos(a0 + (a1 - a0) * i / n), cy + r * math.sin(a0 + (a1 - a0) * i / n)) for i in range(n + 1)]


def _quad_pts(p0, p1, p2, n=10):
    return [
        (
            (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t ** 2 * p2[0],
            (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t ** 2 * p2[1],
        )
        for t in (i / n for i in range(n + 1))
    ]


def _cubic_pts(p0, p1, p2, p3, n=16):
    return [
        (
            (1 - t) ** 3 * p0[0] + 3 * (1 - t) ** 2 * t * p1[0] + 3 * (1 - t) * t ** 2 * p2[0] + t ** 3 * p3[0],
            (1 - t) ** 3 * p0[1] + 3 * (1 - t) ** 2 * t * p1[1] + 3 * (1 - t) * t ** 2 * p2[1] + t ** 3 * p3[1],
        )
        for t in (i / n for i in range(n + 1))
    ]


def _raw_suit_contour(suit):
    """Unit-space ([-1, 1]) single closed contour for each suit symbol."""
    if suit in ("diamond", "diamonds"):
        # Classic slightly concave-faceted playing card diamond
        top, right, bot, left = (0.0, -0.98), (0.74, 0.0), (0.0, 0.98), (-0.74, 0.0)
        c = 0.055
        pts = (
            _quad_pts(top, (0.37 - c, -0.49 + c), right, 10)[:-1]
            + _quad_pts(right, (0.37 - c, 0.49 - c), bot, 10)[:-1]
            + _quad_pts(bot, (-0.37 + c, 0.49 - c), left, 10)[:-1]
            + _quad_pts(left, (-0.37 + c, -0.49 + c), top, 10)[:-1]
        )
        return pts

    if suit in ("heart", "hearts"):
        # Clean symmetric bezier heart with crisp top cleft and sharp bottom point
        pts = (
            _cubic_pts((0.0, -0.50), (0.16, -0.98), (0.88, -0.96), (0.88, -0.34), 16)[:-1]
            + _cubic_pts((0.88, -0.34), (0.88, 0.16), (0.28, 0.56), (0.0, 0.95), 16)[:-1]
            + _cubic_pts((0.0, 0.95), (-0.28, 0.56), (-0.88, 0.16), (-0.88, -0.34), 16)[:-1]
            + _cubic_pts((-0.88, -0.34), (-0.88, -0.96), (-0.16, -0.98), (0.0, -0.50), 16)[:-1]
        )
        return pts

    if suit in ("spade", "spades"):
        # Single unified spade silhouette: pointed leaf + curved lower lobes + flaring stem
        pts = (
            _cubic_pts((0.0, -0.96), (0.24, -0.58), (0.86, -0.18), (0.86, 0.24), 16)[:-1]
            + _cubic_pts((0.86, 0.24), (0.86, 0.64), (0.32, 0.66), (0.10, 0.34), 12)[:-1]
            + _quad_pts((0.10, 0.34), (0.13, 0.72), (0.36, 0.94), 10)[:-1]
            + _quad_pts((0.36, 0.94), (0.0, 0.87), (-0.36, 0.94), 8)[:-1]
            + _quad_pts((-0.36, 0.94), (-0.13, 0.72), (-0.10, 0.34), 10)[:-1]
            + _cubic_pts((-0.10, 0.34), (-0.32, 0.66), (-0.86, 0.64), (-0.86, 0.24), 12)[:-1]
            + _cubic_pts((-0.86, 0.24), (-0.86, -0.18), (-0.24, -0.58), (0.0, -0.96), 16)[:-1]
        )
        return pts

    if suit in ("club", "clubs"):
        # Single unified trefoil club silhouette: 3 circular lobes + flaring stem
        tc = (0.0, -0.47)
        lc = (-0.43, 0.11)
        rc = (0.43, 0.11)
        rt, rl = 0.43, 0.42
        # Outer cusps between top lobe and side lobes
        p1, p2 = _circle_intersections(lc[0], lc[1], rl, tc[0], tc[1], rt)
        cusp_lt = p1 if p1[0] < p2[0] else p2
        cusp_rt = (-cusp_lt[0], cusp_lt[1])
        # Stem attachment points on the inner-bottom of left and right lobes
        ang_l_end = math.radians(52)
        stem_l = (lc[0] + rl * math.cos(ang_l_end), lc[1] + rl * math.sin(ang_l_end))
        stem_r = (-stem_l[0], stem_l[1])

        a_lt_on_l = math.atan2(cusp_lt[1] - lc[1], cusp_lt[0] - lc[0])
        a_lt_on_t = math.atan2(cusp_lt[1] - tc[1], cusp_lt[0] - tc[0])
        a_rt_on_t = math.atan2(cusp_rt[1] - tc[1], cusp_rt[0] - tc[0])
        a_rt_on_r = math.atan2(cusp_rt[1] - rc[1], cusp_rt[0] - rc[0])
        a_sr_on_r = math.atan2(stem_r[1] - rc[1], stem_r[0] - rc[0])

        # Trace clockwise in screen coords (increasing angle = clockwise when y points down!)
        arc_top = _arc_points(tc[0], tc[1], rt, a_lt_on_t, a_rt_on_t, n=22, ccw=True)
        arc_right = _arc_points(rc[0], rc[1], rl, a_rt_on_r, a_sr_on_r, n=22, ccw=True)
        arc_left = _arc_points(lc[0], lc[1], rl, ang_l_end, a_lt_on_l, n=22, ccw=True)

        pts = (
            arc_top[:-1]
            + arc_right[:-1]
            + _quad_pts(stem_r, (0.14, 0.70), (0.37, 0.94), 9)[:-1]
            + _quad_pts((0.37, 0.94), (0.0, 0.87), (-0.37, 0.94), 8)[:-1]
            + _quad_pts((-0.37, 0.94), (-0.14, 0.70), stem_l, 9)[:-1]
            + arc_left[:-1]
        )
        return pts

    return []


_SUIT_CONTOUR_CACHE = {}


def suit_points(suit, cx, cy, size, rot=0.0):
    """Return a single-element list containing the closed polygon for a suit symbol."""
    if suit not in _SUIT_CONTOUR_CACHE:
        _SUIT_CONTOUR_CACHE[suit] = _raw_suit_contour(suit)
    raw = _SUIT_CONTOUR_CACHE[suit]
    if not raw:
        return []
    s = size / 2.0
    cr, sr = math.cos(rot), math.sin(rot)
    return [[(cx + (x * cr - y * sr) * s, cy + (x * sr + y * cr) * s) for x, y in raw]]


def draw_suit(canvas, suit, cx, cy, size, fill, outline=None, rot=0.0, hi=None):
    polys = suit_points(suit, cx, cy, size, rot)
    if not polys:
        return
    poly = polys[0]
    canvas.polygon(poly, fill=fill)
    if hi is not None:
        # Strictly silhouette-masked inner bevel highlight (never bleeds outside the suit!)
        pad = size * 0.62
        x0 = max(0, int((cx - pad) * S))
        y0 = max(0, int((cy - pad) * S))
        x1 = min(canvas.w * S, int(math.ceil((cx + pad) * S)))
        y1 = min(canvas.h * S, int(math.ceil((cy + pad) * S)))
        if x1 > x0 and y1 > y0:
            bw, bh = x1 - x0, y1 - y0
            local_pts = [(px * S - x0, py * S - y0) for px, py in poly]
            m_full = Image.new("L", (bw, bh), 0)
            ImageDraw.Draw(m_full).polygon(local_pts, fill=255)
            # Offset mask downward-right and subtract to get a crisp upper-left inner rim bevel
            off = max(1, int(round(size * 0.055 * S)))
            inset = max(1, int(round(size * 0.03 * S)))
            m_shifted = ImageChops.offset(m_full, off, off)
            # Zero out wrapped border from offset
            d_sh = ImageDraw.Draw(m_shifted)
            d_sh.rectangle((0, 0, bw - 1, off), fill=0)
            d_sh.rectangle((0, 0, off, bh - 1), fill=0)
            rim = ImageChops.subtract(m_full, m_shifted)
            if inset >= 1:
                m_eroded = m_full.filter(ImageFilter.MinFilter(3))
                rim = ImageChops.multiply(rim, m_eroded)
            rim = rim.filter(ImageFilter.GaussianBlur(max(0.6, size * 0.015 * S)))
            hi_rgba = rgb(hi) if len(hi) == 3 else hi
            hi_layer = Image.new("RGBA", (bw, bh), (hi_rgba[0], hi_rgba[1], hi_rgba[2], 0))
            # Scale alpha by hi_rgba[3]
            rim_scaled = rim.point(lambda p: int(p * hi_rgba[3] / 255))
            hi_layer.putalpha(rim_scaled)
            canvas.img.alpha_composite(hi_layer, (x0, y0))
            canvas.d = ImageDraw.Draw(canvas.img, "RGBA")
    if outline is not None:
        canvas.line(list(poly) + [poly[0]], outline, max(0.9, size * 0.016))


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
    """Seamless responsive arcane parchment tabletop — no sidebars, dividers, or edge props."""
    import numpy as np
    W, H = 1600, 1000
    os.makedirs(os.path.dirname(path), exist_ok=True)

    # Warm medium-light parchment gradient so dark INK labels stay crisp on every screen size.
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    dx = (xx - W * 0.5) / (W * 0.60)
    dy = (yy - H * 0.5) / (H * 0.60)
    t = np.clip(np.sqrt(dx * dx + dy * dy), 0.0, 1.0) ** 1.35
    center = np.array([226.0, 200.0, 152.0], dtype=np.float32)
    edge = np.array([166.0, 130.0, 84.0], dtype=np.float32)
    arr = center[None, None, :] * (1.0 - t[..., None]) + edge[None, None, :] * t[..., None]

    # Layered organic vellum texture: fine paper fiber + soft mottling.
    mottle = noise_layer(W, H, 11, scales=((6, 10), (18, 8), (48, 5)))
    fiber = noise_layer(W, H, 23, scales=((0.9, 14), (2.2, 10)))
    arr = arr + mottle[..., None] * 6.5 + fiber[..., None] * 4.5
    # Subtle warm horizontal laid-paper grain
    grain = (np.sin(yy * 0.42) * 0.5 + np.sin(yy * 1.13 + 0.7) * 0.5) * 1.2
    arr = np.clip(arr + grain[..., None], 0, 255).astype(np.uint8)

    c = Canvas(W, H)
    c.img.paste(Image.fromarray(arr, "RGB").convert("RGBA").resize((W * S, H * S), Image.Resampling.BICUBIC), (0, 0))
    c.d = ImageDraw.Draw(c.img, "RGBA")

    # Refined centered sepia astrolabe / compass rose watermark (zero sidebars, lines, or props).
    cx, cy = W * 0.5, H * 0.5
    # Soft warm inner parchment halo
    halo = Canvas(W, H)
    halo.circle(cx, cy, 240, fill=(248, 228, 186, 36))
    c.paste(halo.blur(26))

    # Concentric double astrolabe rings
    for r, w, a in [
        (256, 1.5, 42),
        (246, 0.9, 32),
        (216, 1.6, 52),
        (206, 0.9, 36),
        (152, 1.2, 42),
        (144, 0.8, 30),
        (82, 1.1, 36),
        (40, 0.9, 30),
    ]:
        c.circle(cx, cy, r, outline=rgb(INK_SOFT, a), width=w)

    # 32-tick outer compass dial
    for i in range(32):
        ang = 2 * math.pi * i / 32
        r0 = 216 if i % 4 == 0 else 224 if i % 2 == 0 else 232
        r1 = 246
        c.line(
            [(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))],
            rgb(INK_SOFT, 46 if i % 4 == 0 else 32),
            1.2 if i % 4 == 0 else 0.8,
        )

    # Subtle {8/3} star polygon & rotated square framing the inner ring
    pts_star = [
        (cx + 152 * math.cos(-math.pi / 2 + 2 * math.pi * i * 3 / 8), cy + 152 * math.sin(-math.pi / 2 + 2 * math.pi * i * 3 / 8))
        for i in range(8)
    ]
    c.polygon(pts_star, outline=rgb(INK_SOFT, 38), width=1.1)
    pts_oct = [
        (cx + 152 * math.cos(-math.pi / 2 + 2 * math.pi * i / 8), cy + 152 * math.sin(-math.pi / 2 + 2 * math.pi * i / 8))
        for i in range(8)
    ]
    c.polygon(pts_oct, outline=rgb(INK_SOFT, 30), width=0.9)

    # 16 fine radial compass spokes
    for i in range(16):
        ang = 2 * math.pi * i / 16
        r0 = 40 if i % 2 == 0 else 82
        r1 = 206
        c.line(
            [(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))],
            rgb(INK_SOFT, 34 if i % 4 == 0 else 26),
            1.0 if i % 4 == 0 else 0.75,
        )

    # 8 cardinal/intercardinal diamond pips
    for i in range(8):
        ang = -math.pi / 2 + i * math.pi / 4
        px, py = cx + 231 * math.cos(ang), cy + 231 * math.sin(ang)
        r_d = 6.2 if i % 2 == 0 else 4.2
        diamond(c, px, py, r_d, rgb(INK_SOFT, 48 if i % 2 == 0 else 36), outline=rgb(INK_SOFT, 54))

    c.finish(W, H).convert("RGB").save(path, "PNG", optimize=True)


def make_card_back(path):
    W, H = 300, 420
    c = Canvas(W, H)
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
    # border lines — crisp double gold frame with dark edge bevel
    c.rect((6, 6, W - 6, H - 6), outline=rgb((6, 10, 18), 255), width=4.0, radius=13)
    c.rect((9, 9, W - 9, H - 9), outline=rgb(GOLD, 245), width=2.8, radius=12)
    c.rect((16, 16, W - 16, H - 16), outline=rgb(GOLD_LIGHT, 168), width=1.1, radius=8)
    c.rect((22, 22, W - 22, H - 22), outline=rgb(GOLD_DARK, 210), width=0.9, radius=6)
    # corner diamonds
    for x, y in [(27, 27), (W - 27, 27), (27, H - 27), (W - 27, H - 27)]:
        diamond(c, x, y, 4.2, rgb(GOLD_LIGHT, 235), outline=rgb(GOLD_DARK, 220))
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
    glow.circle(cx, cy, R + 8, fill=(60, 120, 190, 74))
    c.paste(glow.blur(18))
    ink_g, ink_b, ink_l = rgb(GOLD, 235), rgb((112, 154, 208), 185), rgb(GOLD_LIGHT, 220)
    for r, col, w in [(R, ink_g, 2.4), (R - 8, ink_b, 1.1), (R - 24, ink_g, 1.3), (R - 42, ink_b, 1.25), (32, ink_g, 1.5)]:
        c.circle(cx, cy, r, outline=col, width=w)
    for i in range(72):
        ang = 2 * math.pi * i / 72
        r1 = R - 8
        r2 = R - (17 if i % 3 == 0 else 13)
        c.line([(cx + r1 * math.cos(ang), cy + r1 * math.sin(ang)), (cx + r2 * math.cos(ang), cy + r2 * math.sin(ang))], rgb(GOLD_LIGHT, 155 if i % 3 == 0 else 95), 1.0)
    # star polygon {8/3}
    pts = []
    for i in range(8):
        ang = -math.pi / 2 + 2 * math.pi * i * 3 / 8
        pts.append((cx + (R - 26) * math.cos(ang), cy + (R - 26) * math.sin(ang)))
    c.polygon(pts, outline=ink_l, width=1.8)
    pts = [(cx + (R - 26) * math.cos(-math.pi / 2 + 2 * math.pi * i / 8), cy + (R - 26) * math.sin(-math.pi / 2 + 2 * math.pi * i / 8)) for i in range(8)]
    c.polygon(pts, outline=ink_b, width=1.3)
    # soft warm inner eye aura
    eye_glow = Canvas(W, H)
    eye_glow.ellipse((cx - 32, cy - 18, cx + 32, cy + 18), fill=(246, 196, 88, 92))
    c.paste(eye_glow.blur(9))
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
    c.polygon(eye, fill=rgb((10, 22, 40), 238), outline=rgb(GOLD_LIGHT, 245), width=2.0)
    c.circle(cx, cy, 12.5, fill=rgb((242, 188, 76), 255), outline=rgb(GOLD_DARK, 255), width=1.6)
    c.ellipse((cx - 4.5, cy - 11, cx + 4.5, cy + 11), fill=rgb((16, 18, 30), 255))
    c.circle(cx - 4, cy - 5, 2.3, fill=rgb((255, 248, 220), 245))
    # rays below eye / crescent
    for i in range(12):
        ang = math.pi + 2 * math.pi * i / 12
        r1, r2 = 62, 78
        c.line([(cx + r1 * math.cos(ang), cy + r1 * math.sin(ang)), (cx + r2 * math.cos(ang), cy + r2 * math.sin(ang))], rgb(GOLD, 145), 1.2)
    # corner ornaments inside
    for (x, y, sx, sy) in [(36, 36, 1, 1), (W - 36, 36, -1, 1), (36, H - 36, 1, -1), (W - 36, H - 36, -1, -1)]:
        scroll_corner(c, x, y, sx, sy, rgb(GOLD, 180), size=34, width=1.4)
    # top and bottom crescent/crown emblems
    for yy, flip in ((64, -1), (H - 64, 1)):
        c.polygon(four_point_star(cx, yy, 10, 0.3), fill=rgb(GOLD_LIGHT, 225))
        for sgn in (-1, 1):
            c.line([(cx + sgn * 24, yy), (cx + sgn * 74, yy)], rgb(GOLD, 145), 1.1)
            diamond(c, cx + sgn * 83, yy, 3.2, rgb(GOLD, 195))
    # apply rounded mask and save crisp RGBA so corners never render black triangles
    c.img.putalpha(mask)
    c.finish(W, H).save(path, "PNG", optimize=True)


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
    c.finish(W, H).save(path, "PNG", optimize=True)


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
    primary = SUIT_COLORS[suit_key]
    text_col = (244, 224, 174) if dark else primary
    f = font("Cinzel.ttf", 44, 800)
    # Top-left index only (omits rotated bottom-right index so it never collides with the ribbon).
    if dark:
        c.text((23.5, 49.5), rank_glyph, f, rgb((8, 6, 12), 185), anchor="lm")
        draw_suit(c, suit_key, 45.2, 80.6, 25, rgb((8, 6, 12), 175))
    else:
        c.text((23.0, 49.2), rank_glyph, f, rgb((40, 24, 12), 62), anchor="lm")
        draw_suit(c, suit_key, 45.0, 80.2, 25, rgb((40, 24, 12), 54))
    c.text((22, 48), rank_glyph, f, rgb(text_col, 255), anchor="lm", stroke=0.6, stroke_fill=rgb(text_col, 95))
    draw_suit(c, suit_key, 44, 79, 25, rgb(text_col, 255), hi=rgb((255, 255, 255), 70))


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
    # positions normalized in an area around x 72..228, y 96..338
    layouts = {
        2: [(0.5, 0.14), (0.5, 0.86)],
        3: [(0.5, 0.14), (0.5, 0.50), (0.5, 0.86)],
        4: [(0.24, 0.14), (0.76, 0.14), (0.24, 0.86), (0.76, 0.86)],
        5: [(0.24, 0.14), (0.76, 0.14), (0.50, 0.50), (0.24, 0.86), (0.76, 0.86)],
        6: [(0.24, 0.13), (0.76, 0.13), (0.24, 0.50), (0.76, 0.50), (0.24, 0.87), (0.76, 0.87)],
        7: [(0.24, 0.13), (0.76, 0.13), (0.50, 0.315), (0.24, 0.50), (0.76, 0.50), (0.24, 0.87), (0.76, 0.87)],
        8: [(0.24, 0.12), (0.76, 0.12), (0.50, 0.31), (0.24, 0.50), (0.76, 0.50), (0.50, 0.69), (0.24, 0.88), (0.76, 0.88)],
        9: [(0.23, 0.10), (0.77, 0.10), (0.23, 0.365), (0.77, 0.365), (0.50, 0.50), (0.23, 0.635), (0.77, 0.635), (0.23, 0.90), (0.77, 0.90)],
        10: [(0.23, 0.10), (0.77, 0.10), (0.50, 0.235), (0.23, 0.37), (0.77, 0.37), (0.23, 0.63), (0.77, 0.63), (0.50, 0.765), (0.23, 0.90), (0.77, 0.90)],
    }
    pts = layouts[rank_num]
    area_x0, area_x1, area_y0, area_y1 = 72, 228, 96, 338
    col = SUIT_COLORS[suit_key]
    cx, cy = 150, 218

    # Spell-family central arcane watermark so rank roles read at a glance.
    if aura is not None:
        # 3–7 Black Magic (indigo) or Protection Magic (crimson-gold).
        ring_col = aura
        g = Canvas(c.w, c.h)
        g.circle(cx, cy, 88, fill=rgb(ring_col, 42))
        c.paste(g.blur(18))
        for r, w, a in [(96, 1.8, 128), (85, 0.95, 96), (52, 1.0, 82)]:
            c.circle(cx, cy, r, outline=rgb(ring_col, a), width=w)
        for i in range(12):
            ang = 2 * math.pi * i / 12
            diamond(c, cx + 96 * math.cos(ang), cy + 96 * math.sin(ang), 2.8, rgb(ring_col, 160))
        if suit_key in ("spades", "clubs"):
            for k in range(2):
                tri = [(cx + 84 * math.cos(-math.pi / 2 + k * math.pi / 3 + 2 * math.pi * i / 3), cy + 84 * math.sin(-math.pi / 2 + k * math.pi / 3 + 2 * math.pi * i / 3)) for i in range(3)]
                c.polygon(tri, outline=rgb(ring_col, 98), width=1.2)
        else:
            star = [(cx + (84 if i % 2 == 0 else 44) * math.cos(-math.pi / 2 + math.pi * i / 8), cy + (84 if i % 2 == 0 else 44) * math.sin(-math.pi / 2 + math.pi * i / 8)) for i in range(16)]
            c.polygon(star, outline=rgb(ring_col, 102), width=1.2)
    elif rank_num == 2:
        # Duel: interlocking twin circles.
        duel_col = (146, 86, 40)
        g = Canvas(c.w, c.h)
        g.circle(cx, cy, 74, fill=rgb(duel_col, 28))
        c.paste(g.blur(16))
        c.circle(cx, cy - 22, 54, outline=rgb(duel_col, 96), width=1.6)
        c.circle(cx, cy + 22, 54, outline=rgb(duel_col, 96), width=1.6)
        c.line([(cx - 46, cy), (cx + 46, cy)], rgb(duel_col, 72), 1.2)
    elif rank_num == 8:
        # Octet Ward: teal octagonal shield sigil.
        wcol = (34, 114, 128)
        g = Canvas(c.w, c.h)
        g.circle(cx, cy, 82, fill=rgb(wcol, 32))
        c.paste(g.blur(16))
        for r, w, a in [(90, 2.0, 118), (74, 1.1, 88)]:
            oct_pts = [(cx + r * math.cos(math.pi / 8 + 2 * math.pi * i / 8), cy + r * math.sin(math.pi / 8 + 2 * math.pi * i / 8)) for i in range(8)]
            c.polygon(oct_pts, outline=rgb(wcol, a), width=w)
    elif rank_num == 9:
        # Ninth Wave: radiating amber wave arcs.
        fcol = (176, 82, 28)
        g = Canvas(c.w, c.h)
        g.circle(cx, cy, 88, fill=rgb(fcol, 34))
        c.paste(g.blur(16))
        for r, a in [(40, 110), (62, 95), (84, 80), (102, 62)]:
            c.arc((cx - r, cy - r, cx + r, cy + r), 205, 335, rgb(fcol, a), 1.8)
            c.arc((cx - r, cy - r, cx + r, cy + r), 25, 155, rgb(fcol, a), 1.8)
    elif rank_num == 10:
        # Reclaim: celestial orbit / cycle rings.
        rcol = (74, 88, 126)
        g = Canvas(c.w, c.h)
        g.circle(cx, cy, 84, fill=rgb(rcol, 26))
        c.paste(g.blur(16))
        c.ellipse((cx - 88, cy - 42, cx + 88, cy + 42), outline=rgb(rcol, 92), width=1.4)
        c.ellipse((cx - 46, cy - 92, cx + 46, cy + 92), outline=rgb(rcol, 92), width=1.4)
        c.circle(cx, cy, 62, outline=rgb(rcol, 68), width=1.0)
    else:
        c.circle(cx, cy, 84, outline=rgb(SUIT_COLORS[suit_key], 34), width=1.2)

    size = 46 if len(pts) <= 5 else 40 if len(pts) <= 8 else 36
    for i, (nx, ny) in enumerate(pts):
        x = area_x0 + nx * (area_x1 - area_x0)
        y = area_y0 + ny * (area_y1 - area_y0)
        rot = math.pi if ny > 0.55 else 0.0
        draw_suit(c, suit_key, x + 1.8, y + 2.4, size, rgb((36, 20, 10), 52), rot=rot)
        draw_suit(c, suit_key, x, y, size, rgb(col, 255), outline=rgb(mix(col, (0, 0, 0), 0.42), 205), rot=rot, hi=rgb((255, 248, 232), 86))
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


def crescent_points(cx, cy, r_outer, r_inner, dx, dy):
    """Exact boolean-difference crescent polygon (outer circle minus offset inner circle)."""
    c1x, c1y = cx + dx, cy + dy
    d = math.hypot(dx, dy)
    if d <= abs(r_outer - r_inner) or d >= r_outer + r_inner:
        return [(cx + r_outer * math.cos(2 * math.pi * i / 32), cy + r_outer * math.sin(2 * math.pi * i / 32)) for i in range(32)]
    p_a, p_b = _circle_intersections(cx, cy, r_outer, c1x, c1y, r_inner)

    def ang0(p):
        return math.atan2(p[1] - cy, p[0] - cx)

    def ang1(p):
        return math.atan2(p[1] - c1y, p[0] - c1x)

    arc_try = _arc_points(cx, cy, r_outer, ang0(p_a), ang0(p_b), n=28, ccw=True)
    mid0 = arc_try[len(arc_try) // 2]
    if math.hypot(mid0[0] - c1x, mid0[1] - c1y) < r_inner:
        p_a, p_b = p_b, p_a
        arc_outer = _arc_points(cx, cy, r_outer, ang0(p_a), ang0(p_b), n=28, ccw=True)
    else:
        arc_outer = arc_try

    arc_in_ccw = _arc_points(c1x, c1y, r_inner, ang1(p_b), ang1(p_a), n=24, ccw=True)
    mid_in = arc_in_ccw[len(arc_in_ccw) // 2]
    if math.hypot(mid_in[0] - cx, mid_in[1] - cy) < r_outer:
        arc_inner = arc_in_ccw
    else:
        arc_inner = _arc_points(c1x, c1y, r_inner, ang1(p_b), ang1(p_a), n=24, ccw=False)

    return arc_outer[:-1] + arc_inner[:-1]


def clip_to_poly(c, poly_pts, fn):
    """Render `fn(sub_canvas)` clipped strictly inside `poly_pts`."""
    sub = Canvas(c.w, c.h)
    fn(sub)
    m = Image.new("L", (c.w * S, c.h * S), 0)
    ImageDraw.Draw(m).polygon(c._p(poly_pts), fill=255)
    sub.img.putalpha(ImageChops.multiply(sub.img.getchannel("A"), m))
    c.paste(sub)


def head_contour(cx, cy, rx, ry, jaw=0.78):
    """Sculpted human cranium, cheekbones, jaw taper, and rounded chin."""
    pts = []
    n = 56
    for i in range(n):
        t = 2.0 * math.pi * i / n
        st = math.sin(t)
        v = -math.cos(t)  # -1 at top of cranium, +1 at bottom of chin
        if v <= 0.0:
            w_scale = 1.0 + 0.025 * (st * st)
        else:
            w_scale = 1.0 - (1.0 - jaw) * (v ** 1.35)
        pts.append((cx + st * rx * w_scale, cy + v * ry))
    return pts


def draw_neck_and_ears(c, cx, cy, rx, ry, skin, dark=(74, 44, 32), neck_w=0.44, neck_bot=None, ears=True):
    """Anatomical tapered neck (with trapezius flare & chin shadow) and sculpted ears."""
    shadow_skin = mix(skin, dark, 0.28)
    deep_skin = mix(skin, dark, 0.48)
    y_top = cy + ry * 0.62
    y_bot = neck_bot if neck_bot is not None else (cy + ry * 1.48)
    nw = rx * neck_w
    nw_base = nw * 1.34
    neck_pts = (
        _quad_pts((cx - nw, y_top), (cx - nw * 0.96, (y_top + y_bot) * 0.52), (cx - nw_base, y_bot), 8)
        + [(cx + nw_base, y_bot)]
        + _quad_pts((cx + nw_base, y_bot), (cx + nw * 0.96, (y_top + y_bot) * 0.52), (cx + nw, y_top), 8)[1:]
    )
    def _paint_neck(nc):
        nc.polygon([(0, 0), (c.w, 0), (c.w, c.h), (0, c.h)], fill=rgb(mix(skin, shadow_skin, 0.35), 255))
        sh = Canvas(c.w, c.h)
        # Cast shadow from chin/jaw onto upper neck
        sh.ellipse((cx - nw * 1.3, y_top - ry * 0.1, cx + nw * 1.35, y_top + (y_bot - y_top) * 0.58), fill=rgb(deep_skin, 145))
        # Right-side cylindrical shading
        sh.rect((cx + nw * 0.15, y_top, cx + nw_base * 1.4, y_bot + 10), fill=rgb(shadow_skin, 110))
        nc.paste(sh.blur(max(1.8, rx * 0.12)))

    clip_to_poly(c, neck_pts, _paint_neck)
    c.line(neck_pts[:9], rgb(dark, 220), 1.5)
    c.line(neck_pts[10:], rgb(dark, 220), 1.5)

    if ears:
        ey0, ey1 = cy - ry * 0.08, cy + ry * 0.34
        ew = rx * 0.22
        for sx in (-1, 1):
            ex0 = cx + sx * (rx * 0.93)
            ear_col = mix(skin, shadow_skin, 0.25 if sx == -1 else 0.55)
            ebox = (min(ex0, ex0 + sx * ew), ey0, max(ex0, ex0 + sx * ew), ey1)
            c.ellipse(ebox, fill=rgb(ear_col, 255), outline=rgb(dark, 215), width=1.3)
            ibox = (min(ex0, ex0 + sx * ew * 0.58), ey0 + (ey1 - ey0) * 0.24, max(ex0, ex0 + sx * ew * 0.58), ey1 - (ey1 - ey0) * 0.24)
            c.ellipse(ibox, fill=rgb(mix(ear_col, dark, 0.28), 185))


def shade_face(c, cx, cy, rx, ry, base=(233, 202, 164), side=(178, 132, 94), dark=(84, 50, 34), jaw=0.78, blush=0.18, brow_shadow=True):
    """Smooth painterly 3D head shading clipped to an anatomical jaw/cranium silhouette."""
    pts = head_contour(cx, cy, rx, ry, jaw=jaw)

    # Soft cast shadow beneath chin
    chin_sh = Canvas(c.w, c.h)
    chin_sh.ellipse((cx - rx * 0.48, cy + ry * 0.78, cx + rx * 0.48, cy + ry * 1.16), fill=rgb(dark, 72))
    c.paste(chin_sh.blur(max(1.8, rx * 0.12)))

    def _paint_face(fc):
        fc.rect((cx - rx * 1.4, cy - ry * 1.4, cx + rx * 1.4, cy + ry * 1.4), fill=rgb(base, 255))
        sh = Canvas(c.w, c.h)
        # Smooth 3D side/jaw shadow (right side + subtle left rim for roundness)
        sh.ellipse((cx + rx * 0.12, cy - ry * 1.1, cx + rx * 1.55, cy + ry * 1.25), fill=rgb(side, 115))
        sh.ellipse((cx - rx * 1.48, cy - ry * 0.9, cx - rx * 0.68, cy + ry * 1.1), fill=rgb(side, 52))
        # Lower jaw / under-cheekbone contour
        sh.ellipse((cx - rx * 1.05, cy + ry * 0.56, cx + rx * 1.05, cy + ry * 1.42), fill=rgb(side, 78))
        # Forehead, nose-bridge, and upper-left cheekbone highlight
        hi_col = mix(base, (255, 250, 240), 0.58)
        sh.ellipse((cx - rx * 0.72, cy - ry * 0.78, cx + rx * 0.22, cy - ry * 0.10), fill=rgb(hi_col, 90))
        sh.ellipse((cx - rx * 0.62, cy - ry * 0.12, cx - rx * 0.12, cy + ry * 0.24), fill=rgb(hi_col, 56))
        if blush > 0:
            b_alpha = int(clamp(blush * 255, 0, 120))
            b_col = mix(base, (214, 102, 96), 0.62)
            for sx in (-1, 1):
                bx = cx + sx * rx * 0.48
                sh.ellipse((bx - rx * 0.24, cy + ry * 0.06, bx + rx * 0.24, cy + ry * 0.34), fill=rgb(b_col, b_alpha))
        if brow_shadow:
            sh.ellipse((cx - rx * 1.15, cy - ry * 1.22, cx + rx * 1.15, cy - ry * 0.46), fill=rgb(mix(side, dark, 0.45), 76))
        fc.paste(sh.blur(max(2.4, rx * 0.24)))

    clip_to_poly(c, pts, _paint_face)
    c.line(pts + [pts[0]], rgb(dark, 235), 1.8)
    return pts


def draw_aligned_eyes(
    c,
    cx,
    y,
    sep,
    ew,
    eh,
    iris=(68, 96, 124),
    sclera=(248, 242, 228),
    lid=(38, 24, 22),
    brow_col=(62, 42, 28),
    brow_style="neutral",
     brow_w=2.1,
    gaze=(0.0, 0.0),
    kohl=False,
    glow=None,
    slit=False,
    wink_right=False,
    skip_right=False,
):
    """Focused, aligned eyes (identical gaze vector on both eyes — never wall-eyed or crossed)."""
    gx, gy = gaze
    for sx in (-1, 1):
        ex = cx + sx * sep
        if skip_right and sx == 1:
            continue
        if wink_right and sx == 1:
            w_pts = _quad_pts((ex - ew * 1.05, y + eh * 0.15), (ex, y - eh * 0.85), (ex + ew * 1.08, y + eh * 0.08), 10)
            c.line(w_pts, rgb(lid, 245), 2.2)
            c.line([(ex + ew * 0.9, y), (ex + ew * 1.25, y - eh * 0.35)], rgb(lid, 210), 1.5)
        else:
            if glow is not None:
                _glow(c, max(3.5, ew * 0.7), lambda g, ex=ex: g.ellipse((ex - ew * 1.35, y - eh * 1.5, ex + ew * 1.35, y + eh * 1.5), fill=rgb(glow, 135)))
            in_pt = (ex - sx * ew, y + eh * 0.14)
            out_pt = (ex + sx * ew, y - eh * (0.14 if kohl else 0.02))
            up_arc = _cubic_pts(
                in_pt,
                (ex - sx * ew * 0.42, y - eh * 1.18),
                (ex + sx * ew * 0.48, y - eh * 1.16),
                out_pt,
                12,
            )
            lo_arc = _cubic_pts(
                out_pt,
                (ex + sx * ew * 0.44, y + eh * 1.02),
                (ex - sx * ew * 0.38, y + eh * 1.02),
                in_pt,
                12,
            )
            eye_poly = up_arc[:-1] + lo_arc[:-1]

            def _paint_eyeball(ec, ex=ex, eye_poly=eye_poly):
                ec.polygon(eye_poly, fill=rgb(sclera, 255))
                # Identical horizontal/vertical gaze shift for BOTH eyes!
                icx = ex + gx * ew * 0.28
                icy = y - eh * 0.06 + gy * eh * 0.22
                ir = eh * 0.98
                limbus = mix(iris, (8, 10, 16), 0.52) if glow is None else mix(iris, glow, 0.25)
                ec.circle(icx, icy, ir, fill=rgb(iris, 255), outline=rgb(limbus, 245), width=max(0.9, ir * 0.18))
                # Lower iris luminous bounce
                ec.arc((icx - ir * 0.72, icy - ir * 0.72, icx + ir * 0.72, icy + ir * 0.72), 25, 155, rgb(mix(iris, (255, 250, 230), 0.48), 210), max(1.0, ir * 0.24))
                # Pupil
                if slit:
                    ec.ellipse((icx - ir * 0.22, icy - ir * 0.78, icx + ir * 0.22, icy + ir * 0.78), fill=rgb((10, 12, 18), 255))
                else:
                    pr = ir * (0.42 if glow is not None else 0.46)
                    p_col = mix(glow, (255, 255, 255), 0.55) if glow is not None else (14, 12, 16)
                    ec.circle(icx, icy, pr, fill=rgb(p_col, 255))
                # Soft upper-lid shadow across top of sclera & iris
                ec.polygon(
                    [(ex - ew * 1.4, y - eh * 1.5), (ex + ew * 1.4, y - eh * 1.5), (ex + ew * 1.4, y - eh * 0.24), (ex - ew * 1.4, y - eh * 0.24)],
                    fill=rgb((18, 12, 16), 64 if glow is None else 42),
                )
                # Consistent upper-left specular catchlight on both eyes
                ec.circle(icx - ir * 0.30, icy - ir * 0.26, max(0.85, ir * 0.22), fill=rgb((255, 255, 255), 235))

            clip_to_poly(c, eye_poly, _paint_eyeball)
            # Subtle lower lid & rich upper lash line
            c.line(lo_arc, rgb(mix(lid, (120, 80, 68), 0.35), 185), max(1.0, eh * 0.30))
            c.line(up_arc, rgb(lid, 250), max(1.5, eh * (0.52 if kohl else 0.44)))
            if kohl:
                c.line([out_pt, (ex + sx * (ew * 1.32), y - eh * 0.46)], rgb(lid, 245), max(1.4, eh * 0.42))
            # Subtle upper eyelid crease
            crease = _quad_pts(
                (ex - sx * ew * 0.78, y - eh * 0.72),
                (ex, y - eh * 1.34),
                (ex + sx * ew * 0.82, y - eh * 0.82),
                8,
            )
            c.line(crease, rgb(lid, 78), max(0.8, eh * 0.22))

        # Eyebrows
        by = y - eh * 1.75
        if brow_style == "stern":
            b_pts = _quad_pts((ex - sx * ew * 0.95, by + eh * 0.42), (ex, by - eh * 0.10), (ex + sx * ew * 1.15, by - eh * 0.42), 8)
        elif brow_style == "arched":
            b_pts = _quad_pts((ex - sx * ew * 0.92, by + eh * 0.12), (ex + sx * ew * 0.10, by - eh * 0.58), (ex + sx * ew * 1.12, by + eh * 0.10), 10)
        elif brow_style == "kind":
            b_pts = _quad_pts((ex - sx * ew * 0.92, by - eh * 0.16), (ex, by - eh * 0.42), (ex + sx * ew * 1.08, by + eh * 0.22), 8)
        elif brow_style == "cocked" and sx == 1:
            b_pts = _quad_pts((ex - sx * ew * 0.92, by + eh * 0.10), (ex + sx * ew * 0.15, by - eh * 0.95), (ex + sx * ew * 1.12, by - eh * 0.10), 10)
        else:
            b_pts = _quad_pts((ex - sx * ew * 0.92, by + eh * 0.18), (ex, by - eh * 0.34), (ex + sx * ew * 1.10, by + eh * 0.04), 8)
        c.line(b_pts, rgb(brow_col, 242), brow_w)


def draw_sculpted_nose_and_mouth(
    c,
    cx,
    eye_y,
    nose_y,
    mouth_y,
    skin,
    dark=(84, 50, 34),
    lip_col=None,
    expr="neutral",
    scale=1.0,
):
    """Subtle 3D nose bridge/tip/nostril shadow and natural lips or smile."""
    sh_col = mix(skin, dark, 0.48)
    hi_col = mix(skin, (255, 250, 240), 0.45)
    # Soft subtle shadow strictly beneath nose tip
    c.ellipse((cx - 3.2 * scale, nose_y + 0.4 * scale, cx + 3.2 * scale, nose_y + 2.8 * scale), fill=rgb(sh_col, 42))
    # Gentle highlight along nose bridge
    c.line([(cx - 0.8 * scale, eye_y + 2.2 * scale), (cx - 1.0 * scale, nose_y - 1.5 * scale)], rgb(hi_col, 82), 1.35 * scale)
    # Crisp shaded bridge + tip + nostril wing
    nose_pts = [
        (cx + 0.8 * scale, eye_y + 2.0 * scale),
        (cx + 2.2 * scale, nose_y - 1.1 * scale),
        (cx + 0.2 * scale, nose_y + 1.2 * scale),
        (cx - 2.8 * scale, nose_y + 0.4 * scale),
    ]
    c.line(nose_pts, rgb(sh_col, 195), 1.35 * scale)
    c.circle(cx - 2.0 * scale, nose_y + 0.6 * scale, 0.75 * scale, fill=rgb(dark, 110))

    if expr == "none":
        return
    if lip_col is not None:
        # Full sculpted royal/feminine lips with cupid's bow
        lw = 8.0 * scale
        lh = 3.0 * scale
        up_lip = (
            [(cx - lw, mouth_y)]
            + _quad_pts((cx - lw, mouth_y), (cx - lw * 0.42, mouth_y - lh * 0.95), (cx - lw * 0.16, mouth_y - lh * 0.72), 5)[1:]
            + [(cx, mouth_y - lh * 0.42), (cx + lw * 0.16, mouth_y - lh * 0.72)]
            + _quad_pts((cx + lw * 0.16, mouth_y - lh * 0.72), (cx + lw * 0.42, mouth_y - lh * 0.95), (cx + lw, mouth_y), 5)[1:]
            + [(cx, mouth_y + lh * 0.15)]
        )
        lo_lip = (
            [(cx - lw * 0.92, mouth_y)]
            + _quad_pts((cx - lw * 0.92, mouth_y), (cx, mouth_y + lh * 1.38), (cx + lw * 0.92, mouth_y), 10)[1:]
            + [(cx, mouth_y + lh * 0.12)]
        )
        c.polygon(lo_lip, fill=rgb(mix(lip_col, (255, 215, 210), 0.18), 245))
        c.polygon(up_lip, fill=rgb(mix(lip_col, dark, 0.16), 250))
        c.line([(cx - lw, mouth_y - 0.2 * scale), (cx, mouth_y + lh * 0.18), (cx + lw, mouth_y - 0.2 * scale)], rgb(mix(lip_col, (20, 8, 12), 0.55), 230), 1.1 * scale)
        c.ellipse((cx - lw * 0.28, mouth_y + lh * 0.22, cx + lw * 0.24, mouth_y + lh * 0.58), fill=rgb(mix(lip_col, (255, 235, 235), 0.52), 95))
    elif expr == "smile":
        mw = 9.5 * scale
        pts = _quad_pts((cx - mw, mouth_y - 1.4 * scale), (cx, mouth_y + 4.4 * scale), (cx + mw, mouth_y - 1.8 * scale), 10)
        c.line(pts, rgb(mix(dark, (130, 42, 42), 0.45), 235), 1.8 * scale)
        c.arc((cx - 4.0 * scale, mouth_y + 1.2 * scale, cx + 4.0 * scale, mouth_y + 4.8 * scale), 20, 160, rgb(sh_col, 120), 1.1 * scale)
    elif expr == "smirk":
        mw = 9.0 * scale
        pts = _quad_pts((cx - mw * 0.85, mouth_y + 0.6 * scale), (cx + mw * 0.1, mouth_y + 2.4 * scale), (cx + mw, mouth_y - 2.4 * scale), 10)
        c.line(pts, rgb(mix(dark, (124, 42, 42), 0.4), 238), 1.8 * scale)
    elif expr == "stern":
        mw = 8.0 * scale
        pts = _quad_pts((cx - mw, mouth_y + 0.9 * scale), (cx, mouth_y - 0.8 * scale), (cx + mw, mouth_y + 0.9 * scale), 8)
        c.line(pts, rgb(mix(dark, (110, 46, 46), 0.35), 230), 1.7 * scale)
        c.line([(cx - 3.5 * scale, mouth_y + 2.6 * scale), (cx + 3.5 * scale, mouth_y + 2.6 * scale)], rgb(sh_col, 115), 1.1 * scale)
    else:
        mw = 7.8 * scale
        pts = _quad_pts((cx - mw, mouth_y), (cx, mouth_y + 1.2 * scale), (cx + mw, mouth_y), 8)
        c.line(pts, rgb(mix(dark, (120, 50, 48), 0.4), 225), 1.65 * scale)


def draw_curved_crown(c, cx, brow_y, half_w, peaks, fill_col, band_col, outline_col, gems=(), finials=True):
    """3D crown that curves around the forehead (no hollow upside-down frisbee underside!)."""
    # Soft cast shadow across forehead below the crown band
    sh = Canvas(c.w, c.h)
    sh.ellipse((cx - half_w * 0.96, brow_y - 2, cx + half_w * 0.96, brow_y + 11), fill=rgb((12, 8, 12), 95))
    c.paste(sh.blur(3.2))

    # Upper crown body from left temple through peaks to right temple
    left_base = (cx - half_w, brow_y + 3.5)
    right_base = (cx + half_w, brow_y + 3.5)
    lower_rim = _quad_pts(right_base, (cx, brow_y - 4.5), left_base, 14)
    body_pts = [left_base] + list(peaks) + [right_base] + lower_rim[1:]
    c.polygon(body_pts, fill=rgb(fill_col, 255))
    # Subtle cylindrical metallic shading on crown spires
    hi_band = [(cx - half_w * 0.45, brow_y), (cx - half_w * 0.25, min(p[1] for p in peaks)), (cx + half_w * 0.05, min(p[1] for p in peaks)), (cx - half_w * 0.1, brow_y)]
    clip_to_poly(c, body_pts, lambda sc: sc.polygon(hi_band, fill=rgb(mix(fill_col, (255, 252, 230), 0.35), 95)))
    clip_to_poly(c, body_pts, lambda sc: sc.rect((cx + half_w * 0.32, min(p[1] for p in peaks) - 4, cx + half_w * 1.2, brow_y + 10), fill=rgb(mix(fill_col, (20, 12, 8), 0.35), 90)))
    c.line([left_base] + list(peaks) + [right_base], rgb(outline_col, 255), 2.1)

    # Curved jeweled brow band wrapping snugly around the forehead
    band_top = _quad_pts((cx - half_w * 1.03, brow_y - 3.5), (cx, brow_y - 9.5), (cx + half_w * 1.03, brow_y - 3.5), 14)
    band_bot = _quad_pts((cx + half_w * 1.01, brow_y + 5.5), (cx, brow_y + 0.5), (cx - half_w * 1.01, brow_y + 5.5), 14)
    band_poly = band_top + band_bot
    c.polygon(band_poly, fill=rgb(band_col, 255), outline=rgb(outline_col, 250), width=1.9)

    for gx_off, g_col, g_kind, g_sz in gems:
        u = gx_off / max(1.0, half_w)
        gy = (brow_y - 4.5) + 4.8 * (u * u)
        gx = cx + gx_off
        if g_kind == "diamond":
            diamond(c, gx, gy, g_sz, rgb(g_col, 255), rgb(outline_col, 240))
        elif g_kind == "heart":
            _heart(c, gx, gy, g_sz * 2.4, fill=rgb(g_col, 255), outline=rgb(outline_col, 240), width=1.0)
        elif g_kind == "club":
            _club(c, gx, gy - 1.0, g_sz * 2.6, rgb(g_col, 255), rgb(outline_col, 245), width=1.0)
        else:
            c.circle(gx, gy, g_sz, fill=rgb(g_col, 255), outline=rgb(outline_col, 235), width=1.0)
            c.circle(gx - g_sz * 0.3, gy - g_sz * 0.3, max(0.7, g_sz * 0.28), fill=rgb((255, 255, 255), 190))

    if finials:
        for i, (px, py) in enumerate(peaks):
            if i % 2 == 0:
                c.circle(px, py, 3.1, fill=rgb(mix(fill_col, (255, 250, 224), 0.55), 255), outline=rgb(outline_col, 240), width=1.0)


def draw_sleeved_hands(c, lx, ly, rx, ry, skin, sleeve_col, cuff_col, dark=(54, 34, 24), scale=1.0):
    """Articulated sleeves, cuffs, and sculpted hands cupping/holding a central prop."""
    sh_skin = mix(skin, dark, 0.24)
    for sx, hx, hy in ((-1, lx, ly), (1, rx, ry)):
        h_fill = skin if sx == -1 else mix(skin, sh_skin, 0.45)
        # Forearm sleeve emerging from lower outer cloak
        sl_pts = [
            (hx + sx * 30 * scale, 324),
            (hx + sx * 8 * scale, 324),
            (hx - sx * 2 * scale, hy + 7 * scale),
            (hx + sx * 12 * scale, hy - 5 * scale),
        ]
        c.polygon(sl_pts, fill=rgb(mix(sleeve_col, (12, 10, 16), 0.18 if sx == 1 else 0.0), 255), outline=rgb((18, 12, 18), 245), width=1.8)
        # Embroidered cuff band
        cuff_pts = [
            (hx - sx * 3 * scale, hy + 6 * scale),
            (hx + sx * 11 * scale, hy - 6 * scale),
            (hx + sx * 15 * scale, hy - 2 * scale),
            (hx + sx * 1 * scale, hy + 10 * scale),
        ]
        c.polygon(cuff_pts, fill=rgb(cuff_col, 255), outline=rgb(dark, 230), width=1.2)
        # Sculpted palm + thumb + 3 curled fingers cupping inward
        palm = (
            _quad_pts((hx + sx * 7 * scale, hy - 5 * scale), (hx - sx * 3 * scale, hy - 9 * scale), (hx - sx * 10 * scale, hy - 3 * scale), 6)
            + _quad_pts((hx - sx * 10 * scale, hy - 3 * scale), (hx - sx * 13 * scale, hy + 4 * scale), (hx - sx * 6 * scale, hy + 8 * scale), 6)[1:]
            + _quad_pts((hx - sx * 6 * scale, hy + 8 * scale), (hx + sx * 3 * scale, hy + 9 * scale), (hx + sx * 7 * scale, hy - 5 * scale), 6)[1:]
        )
        c.polygon(palm, fill=rgb(h_fill, 255), outline=rgb(dark, 235), width=1.4)
        # Thumb arching slightly above
        thumb = _quad_pts((hx + sx * 4 * scale, hy - 4 * scale), (hx - sx * 2 * scale, hy - 10 * scale), (hx - sx * 8 * scale, hy - 6 * scale), 6)
        c.line(thumb, rgb(dark, 200), 1.2)
        # Subtle finger separation creases
        for fk in (0, 1):
            fy = hy + (0.5 + fk * 3.0) * scale
            c.line([(hx - sx * 9.5 * scale, fy), (hx - sx * 3.0 * scale, fy + 0.8 * scale)], rgb(mix(h_fill, dark, 0.55), 165), 1.0)


# ----------------------------------------------------------------------------
# The Court & Jokers: 14 Bespoke Character Illustrations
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


def _mini_card(c, cx, cy, w, h, rot_deg, face, border, mark=None, glyph=None, glyph_col=None):
    r = math.radians(rot_deg)

    def tr(px, py, s=1.0):
        return (cx + (px * s) * math.cos(r) - (py * s) * math.sin(r), cy + (px * s) * math.sin(r) + (py * s) * math.cos(r))

    corners = [(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)]
    pts = [tr(x, y) for x, y in corners]
    c.polygon(pts, fill=rgb(face, 255), outline=rgb(border, 255), width=1.7)
    inner = [tr(x, y, 0.78) for x, y in corners]
    c.polygon(inner, outline=rgb(border, 185), width=0.9)
    if glyph is not None:
        c.text((cx, cy), glyph, font("Cinzel.ttf", min(w, h) * 0.62, 800), rgb(glyph_col or border, 245), anchor="mm")
    elif mark is not None:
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
    c.polygon(pts, fill=rgb(sclera, 255), outline=rgb(lid, 255), width=1.8)
    c.circle(cx, cy, h * 0.80, fill=rgb(iris, 255), outline=rgb(mix(iris, (10, 12, 20), 0.5), 255), width=1.1)
    c.ellipse((cx - h * 0.28, cy - h * 0.72, cx + h * 0.28, cy + h * 0.72), fill=rgb((12, 12, 18), 255))
    c.circle(cx - h * 0.28, cy - h * 0.28, max(1.1, h * 0.16), fill=rgb((255, 255, 255), 225))


def _orb(c, cx, cy, r, inner, outer, glow=None, glow_r=None):
    _glow(c, 8, lambda g: g.circle(cx, cy, glow_r or r * 2.0, fill=rgb(glow or inner, 130)))
    c.circle(cx, cy, r, fill=rgb(outer, 255), outline=rgb(mix(outer, (255, 240, 200), 0.55), 240), width=1.8)
    c.circle(cx, cy, r * 0.68, fill=rgb(inner, 255))
    c.ellipse((cx - r * 0.52, cy - r * 0.58, cx - r * 0.12, cy - r * 0.18), fill=rgb((255, 255, 255), 145))


def _court_arch(c, base, glow, trim=GOLD, inner_mix=0.24, stars=14, seed=9):
    outer = _quad_pts((64, 210), (68, 118), (150, 74), 18) + _quad_pts((150, 74), (232, 118), (236, 210), 18)[1:] + [(236, 322), (64, 322)]
    inner = _quad_pts((73, 300), (77, 127), (150, 86), 18) + _quad_pts((150, 86), (223, 127), (227, 300), 18)[1:] + [(227, 318), (73, 318)]
    _glow(c, 12, lambda g: g.polygon(outer, fill=rgb(glow, 65)))
    c.polygon(outer, fill=rgb(base, 244))
    c.polygon(inner, fill=rgb(mix(base, glow, inner_mix), 255), outline=rgb(trim, 215), width=1.9)
    for i in range(9):
        ang = math.pi + math.pi * i / 8
        c.line([(150, 232), (150 + 72 * math.cos(ang), 232 + 88 * math.sin(ang))], rgb(glow, 48), 1.35)
    rng = random.Random(seed)
    for _ in range(stars):
        x, y = rng.uniform(86, 214), rng.uniform(96, 224)
        c.circle(x, y, rng.uniform(0.7, 1.5), fill=rgb(mix(trim, (255, 255, 255), 0.4), rng.randint(80, 185)))
    c.line([(72, 320), (228, 320)], rgb(trim, 195), 1.6)
    return outer, inner


def _harlequin_torso(c, base_col, d1_col, d2_col, outline_col, y_collar=242, y_bot=320):
    """Proportioned doublet shoulders & torso with cleanly clipped harlequin diamonds."""
    body = (
        [(82, y_bot)]
        + _quad_pts((82, y_bot), (88, 268), (122, y_collar + 4), 8)[1:]
        + _quad_pts((122, y_collar + 4), (150, y_collar - 2), (178, y_collar + 4), 8)[1:]
        + _quad_pts((178, y_collar + 4), (212, 268), (218, y_bot), 8)[1:]
    )
    def _paint(tc):
        tc.polygon(body, fill=rgb(base_col, 255))
        for iy, yy in enumerate(range(y_collar + 14, y_bot + 10, 17)):
            for ix, xx in enumerate(range(82, 224, 18)):
                col = d1_col if (ix + iy) % 2 == 0 else d2_col
                diamond(tc, xx, yy, 7.2, rgb(mix(col, base_col, 0.14), 225))
        # Subtle side torso shading for volume
        sh = Canvas(c.w, c.h)
        sh.rect((172, y_collar, 230, y_bot + 8), fill=rgb((8, 6, 14), 75))
        sh.rect((70, y_collar, 114, y_bot + 8), fill=rgb((255, 248, 230), 25))
        tc.paste(sh.blur(6.0))
    clip_to_poly(c, body, _paint)
    c.line(body + [body[0]], rgb(outline_col, 255), 2.1)
    return body


def _ruff_collar(c, cx, y, fill_col, outline_col, n=7, half_span=40):
    """Layered pleated Elizabethan/jester ruff hugging the base of the neck."""
    # Draw outer pleats first, working inward to center pleat so overlap looks three-dimensional
    indices = sorted(range(n), key=lambda i: -abs(i - (n - 1) / 2.0))
    for i in indices:
        u = (i / (n - 1)) * 2.0 - 1.0  # -1 .. +1
        px = cx + u * half_span
        py = y + 3.5 * (1.0 - u * u)
        rx_p = 7.4 - 0.6 * abs(u)
        ry_p = 6.2 - 0.8 * abs(u)
        col = mix(fill_col, (90, 70, 56), 0.16 * max(0.0, u))
        c.ellipse((px - rx_p, py - ry_p, px + rx_p, py + ry_p), fill=rgb(col, 255), outline=rgb(outline_col, 235), width=1.35)
        c.arc((px - rx_p * 0.6, py - ry_p * 0.5, px + rx_p * 0.6, py + ry_p * 0.7), 200, 340, rgb((255, 252, 244), 130), 1.0)


def _jester_hat(c, cx, brow_y, half_w, left_col, mid_col, right_col, band_col, outline_col, tip_kind="bell", tip_col=GOLD_LIGHT, stripe_col=None):
    """Curved 3D jester cap with three dynamic horns (no upside-down frisbee ring!)."""
    sh = Canvas(c.w, c.h)
    sh.ellipse((cx - half_w * 0.96, brow_y - 2, cx + half_w * 0.96, brow_y + 11), fill=rgb((10, 6, 14), 105))
    c.paste(sh.blur(3.2))

    # Left & right sweeping jester horns
    left_horn = (
        [(cx - half_w, brow_y + 3)]
        + _cubic_pts((cx - half_w, brow_y + 3), (cx - half_w - 14, brow_y - 28), (cx - half_w - 36, brow_y - 44), (cx - half_w - 46, brow_y - 34), 12)[1:]
        + _quad_pts((cx - half_w - 46, brow_y - 34), (cx - half_w - 28, brow_y - 26), (cx - half_w * 0.32, brow_y - 4), 10)[1:]
    )
    right_horn = (
        [(cx + half_w, brow_y + 3)]
        + _cubic_pts((cx + half_w, brow_y + 3), (cx + half_w + 14, brow_y - 28), (cx + half_w + 36, brow_y - 44), (cx + half_w + 46, brow_y - 34), 12)[1:]
        + _quad_pts((cx + half_w + 46, brow_y - 34), (cx + half_w + 28, brow_y - 26), (cx + half_w * 0.32, brow_y - 4), 10)[1:]
    )
    mid_horn = (
        [(cx - half_w * 0.48, brow_y - 2)]
        + _cubic_pts((cx - half_w * 0.48, brow_y - 2), (cx - 12, brow_y - 44), (cx - 4, brow_y - 72), (cx + 8, brow_y - 76), 12)[1:]
        + _cubic_pts((cx + 8, brow_y - 76), (cx + 16, brow_y - 54), (cx + 16, brow_y - 28), (cx + half_w * 0.48, brow_y - 2), 12)[1:]
    )
    for pts, col in ((left_horn, left_col), (right_horn, mix(right_col, (12, 10, 18), 0.14)), (mid_horn, mid_col)):
        c.polygon(pts, fill=rgb(col, 255), outline=rgb(outline_col, 255), width=2.0)

    if stripe_col is not None:
        c.line(_quad_pts((cx - half_w * 0.72, brow_y - 2), (cx - half_w - 14, brow_y - 24), (cx - half_w - 34, brow_y - 34), 8), rgb(stripe_col, 200), 1.9)
        c.line(_quad_pts((cx + half_w * 0.72, brow_y - 2), (cx + half_w + 14, brow_y - 24), (cx + half_w + 34, brow_y - 34), 8), rgb(stripe_col, 200), 1.9)

    # Curved 3D brow band wrapping across the forehead
    band_top = _quad_pts((cx - half_w * 1.04, brow_y - 2.5), (cx, brow_y - 9.5), (cx + half_w * 1.04, brow_y - 2.5), 14)
    band_bot = _quad_pts((cx + half_w * 1.01, brow_y + 6.0), (cx, brow_y + 0.5), (cx - half_w * 1.01, brow_y + 6.0), 14)
    c.polygon(band_top + band_bot, fill=rgb(band_col, 255), outline=rgb(outline_col, 250), width=1.9)
    c.line(_quad_pts((cx - half_w * 0.9, brow_y - 0.5), (cx, brow_y - 6.0), (cx + half_w * 0.9, brow_y - 0.5), 10), rgb(mix(band_col, (255, 255, 255), 0.4), 160), 1.1)

    tips = [(cx - half_w - 47, brow_y - 33), (cx + 9, brow_y - 77), (cx + half_w + 47, brow_y - 33)]
    for tx, ty in tips:
        if tip_kind == "star":
            _glow(c, 4, lambda g, tx=tx, ty=ty: g.circle(tx, ty, 8, fill=rgb(tip_col, 130)))
            _star(c, tx, ty, 6.2, rgb((236, 244, 255), 255))
            c.circle(tx, ty, 2.2, fill=rgb(tip_col, 255))
        else:
            c.circle(tx, ty + 2, 7.2, fill=rgb(tip_col, 255), outline=rgb((68, 42, 16), 250), width=1.6)
            c.line([(tx - 5, ty + 3.5), (tx + 5, ty + 3.5)], rgb((92, 56, 20), 220), 1.2)
            c.circle(tx, ty + 5.2, 1.9, fill=rgb((48, 28, 12), 255))
            c.circle(tx - 2.2, ty - 0.5, 1.6, fill=rgb((255, 252, 236), 210))


def _royal_beard(c, cx, top_y, tip_y, half_w, fill_col, shade_col, stache_col, outline_col, smile_col=None, rings=None):
    """Sculpted, shaded royal beard and curved moustache."""
    pts = (
        [(cx - half_w, top_y)]
        + _quad_pts((cx - half_w, top_y), (cx - half_w * 0.45, top_y + 7), (cx, top_y + 6), 6)[1:]
        + _quad_pts((cx, top_y + 6), (cx + half_w * 0.45, top_y + 7), (cx + half_w, top_y), 6)[1:]
        + _cubic_pts((cx + half_w, top_y), (cx + half_w * 1.15, top_y + (tip_y - top_y) * 0.36), (cx + half_w * 0.65, top_y + (tip_y - top_y) * 0.78), (cx, tip_y), 12)[1:]
        + _cubic_pts((cx, tip_y), (cx - half_w * 0.65, top_y + (tip_y - top_y) * 0.78), (cx - half_w * 1.15, top_y + (tip_y - top_y) * 0.36), (cx - half_w, top_y), 12)[1:]
    )
    def _paint(bc):
        bc.polygon(pts, fill=rgb(fill_col, 255))
        bsh = Canvas(c.w, c.h)
        bsh.ellipse((cx - 4, top_y, cx + half_w * 1.4, tip_y + 6), fill=rgb(shade_col, 130))
        bsh.ellipse((cx - half_w * 0.7, top_y + 4, cx + half_w * 0.7, top_y + 22), fill=rgb(shade_col, 95))
        bc.paste(bsh.blur(4.5))
    clip_to_poly(c, pts, _paint)
    c.line(pts + [pts[0]], rgb(outline_col, 242), 1.75)

    for i in (-3, -2, -1, 0, 1, 2, 3):
        xt = cx + i * (half_w * 0.24)
        xm = cx + i * (half_w * 0.27)
        xb = cx + i * (half_w * 0.12)
        ye = tip_y - 7 - abs(i) * 5.5
        if ye > top_y + 16:
            c.line(_quad_pts((xt, top_y + 14), (xm, (top_y + 14 + ye) * 0.52), (xb, ye), 8), rgb(shade_col, 145), 1.15)

    for sx in (-1, 1):
        st = (
            [(cx, top_y + 6.5)]
            + _quad_pts((cx, top_y + 6.5), (cx + sx * half_w * 0.48, top_y + 2.0), (cx + sx * half_w * 0.86, top_y + 10.5), 7)[1:]
            + _quad_pts((cx + sx * half_w * 0.86, top_y + 10.5), (cx + sx * half_w * 0.46, top_y + 15.0), (cx, top_y + 11.5), 7)[1:]
        )
        c.polygon(st, fill=rgb(stache_col if sx == -1 else mix(stache_col, shade_col, 0.22), 255), outline=rgb(outline_col, 220), width=1.2)

    if smile_col is not None:
        c.line(_quad_pts((cx - 9, top_y + 13.5), (cx, top_y + 17.5), (cx + 9, top_y + 13.5), 8), rgb(smile_col, 235), 1.8)
    if rings is not None:
        for rx_off, ry_off in rings:
            c.circle(cx + rx_off, top_y + ry_off, 2.8, fill=rgb((252, 214, 118), 255), outline=rgb((82, 48, 16), 240), width=0.9)


def _queen_gown(c, gown_col, panel_col, trim_col, outline_col=(20, 14, 22), y_collar=244, y_bot=320):
    """Regal sculpted bodice, shoulders, and brocade front panel."""
    body = (
        [(80, y_bot)]
        + _quad_pts((80, y_bot), (88, 270), (120, y_collar + 4), 8)[1:]
        + _quad_pts((120, y_collar + 4), (150, y_collar + 14), (180, y_collar + 4), 8)[1:]
        + _quad_pts((180, y_collar + 4), (212, 270), (220, y_bot), 8)[1:]
    )
    def _paint(gc):
        gc.polygon(body, fill=rgb(gown_col, 255))
        sh = Canvas(c.w, c.h)
        sh.rect((168, y_collar, 230, y_bot + 6), fill=rgb((8, 6, 14), 78))
        sh.rect((74, y_collar, 120, y_bot + 6), fill=rgb((255, 248, 236), 26))
        gc.paste(sh.blur(6.0))
    clip_to_poly(c, body, _paint)
    c.line(body + [body[0]], rgb(outline_col, 255), 2.1)

    panel = [(126, y_collar + 6), (150, 304), (174, y_collar + 6)]
    c.polygon(panel, fill=rgb(panel_col, 255), outline=rgb(trim_col, 235), width=1.75)
    c.line([(150, 304), (150, y_bot)], rgb(trim_col, 215), 1.8)
    for i in range(4):
        c.line([(92 + i * 2, 286 + i * 8), (126 + i * 2, 278 + i * 8)], rgb(trim_col, 135), 1.3)
        c.line([(208 - i * 2, 286 + i * 8), (174 - i * 2, 278 + i * 8)], rgb(trim_col, 135), 1.3)
    return body


def _flowing_hair_back(c, cx, top_y, bot_y, half_w, hair_col, outline_col, hi_col=None):
    """Flowing S-curved hair waves behind shoulders."""
    for sx in (-1, 1):
        pts = (
            [(cx + sx * 22, top_y)]
            + _cubic_pts((cx + sx * 22, top_y), (cx + sx * (half_w + 4), top_y + 14), (cx + sx * (half_w + 10), (top_y + bot_y) * 0.54), (cx + sx * (half_w - 2), bot_y), 14)[1:]
            + [(cx + sx * 22, bot_y - 12), (cx + sx * 20, top_y + 28)]
        )
        col = hair_col if sx == -1 else mix(hair_col, (10, 8, 14), 0.18)
        c.polygon(pts, fill=rgb(col, 255), outline=rgb(outline_col, 230), width=1.7)
        if hi_col is not None:
            w_pts = _cubic_pts((cx + sx * 31, top_y + 20), (cx + sx * (half_w + 1), top_y + 48), (cx + sx * (half_w + 2), bot_y - 34), (cx + sx * (half_w - 6), bot_y - 12), 10)
            c.line(w_pts, rgb(hi_col, 140), 1.4)


def _flowing_hair_front(c, cx, part_y, temple_w, hair_col, outline_col, long_locks=True):
    """Soft parted front hair waves framing the forehead and temples under a crown."""
    end_y = 242 if long_locks else 204
    pts = (
        _quad_pts((cx - temple_w, part_y + 12), (cx, part_y - 6), (cx + temple_w, part_y + 12), 10)
        + _cubic_pts((cx + temple_w, part_y + 12), (cx + temple_w + 8, part_y + 28), (cx + temple_w + 7, end_y - 18), (cx + temple_w + 1, end_y), 10)[1:]
        + _cubic_pts((cx + temple_w + 1, end_y), (cx + temple_w - 3, end_y - 22), (cx + temple_w - 2, part_y + 22), (cx, part_y + 7), 10)[1:]
        + _cubic_pts((cx, part_y + 7), (cx - temple_w + 2, part_y + 22), (cx - temple_w + 3, end_y - 22), (cx - temple_w - 1, end_y), 10)[1:]
        + _cubic_pts((cx - temple_w - 1, end_y), (cx - temple_w - 7, end_y - 18), (cx - temple_w - 8, part_y + 28), (cx - temple_w, part_y + 12), 10)[1:]
    )
    c.polygon(pts, fill=rgb(hair_col, 255), outline=rgb(outline_col, 220), width=1.4)


# ---- J♠ · Jack's Guess : the whispering masked spy -------------------------

def draw_jack_guess(c):
    blue, glow, trim = (18, 24, 56), (116, 170, 255), (204, 222, 252)
    _, arch_in = _court_arch(c, blue, glow, trim=trim, inner_mix=0.22, seed=21)
    _glow(c, 12, lambda g: g.circle(150, 194, 58, fill=rgb((110, 160, 250), 95)))
    c.circle(150, 194, 52, outline=rgb((170, 206, 255), 115), width=1.4)
    c.circle(150, 194, 59, outline=rgb((96, 144, 224), 68), width=1.0)
    for (qx, qy, qs, qa) in [(94, 126, 23, 190), (206, 140, 19, 175), (192, 102, 14, 150)]:
        c.text((qx, qy), "?", font("Cinzel.ttf", qs, 800), rgb((188, 218, 255), qa), anchor="mm", stroke=0.6, stroke_fill=rgb((20, 28, 64), 220))
    _mini_card(c, 88, 170, 19, 27, -20, (32, 44, 86), (150, 186, 246), mark=glow)
    _mini_card(c, 212, 172, 19, 27, 18, (238, 228, 204), (150, 186, 246), mark=glow)
    _star(c, 110, 98, 4.2, rgb((222, 234, 255), 220))

    skin, side, dark = (232, 202, 170), (176, 134, 104), (64, 42, 34)
    # 1. Neck & ears FIRST, then harlequin doublet & ruff collar
    draw_neck_and_ears(c, 150, 198, 25.5, 31.5, skin, dark=dark, neck_bot=254, ears=True)
    _harlequin_torso(c, (26, 38, 78), (158, 184, 228), (222, 214, 190), (10, 14, 30), y_collar=242, y_bot=320)
    _ruff_collar(c, 150, 243, (230, 224, 210), (44, 52, 86))

    # Dark hair locks framing temples
    for sx in (-1, 1):
        c.polygon(
            [(150 + sx * 22, 174), (150 + sx * 31, 186), (150 + sx * 30, 214), (150 + sx * 23, 204)],
            fill=rgb((58, 40, 30), 255), outline=rgb((24, 16, 14), 220), width=1.2,
        )

    # 2. Sculpted face
    shade_face(c, 150, 198, 25.5, 31.5, base=skin, side=side, dark=dark, jaw=0.78, blush=0.08)

    # 3. Contoured indigo domino mask across brow & cheekbones + aligned ice-blue eyes!
    domino = (
        _quad_pts((120, 190), (150, 183), (180, 190), 10)
        + _quad_pts((180, 190), (184, 201), (174, 206), 6)[1:]
        + _quad_pts((174, 206), (160, 208), (150, 200), 6)[1:]
        + _quad_pts((150, 200), (140, 208), (126, 206), 6)[1:]
        + _quad_pts((126, 206), (116, 201), (120, 190), 6)[1:]
    )
    c.polygon(domino, fill=rgb((16, 22, 50), 248), outline=rgb((164, 198, 248), 235), width=1.6)
    draw_aligned_eyes(
        c, 150, 195.5, 11.2, 6.2, 3.4,
        iris=(76, 144, 236), sclera=(244, 246, 252), lid=(10, 14, 34),
        brow_col=(154, 188, 242), brow_style="arched", brow_w=1.4,
        gaze=(0.25, 0.0),
    )
    draw_sculpted_nose_and_mouth(c, 150, 195.5, 208.0, 217.0, skin, dark=dark, expr="smirk", scale=0.96)

    # 4. Curved 3-pointed night-jester hood with glowing star finials
    _jester_hat(
        c, 150, 175, 28,
        left_col=(24, 34, 72), mid_col=(34, 48, 96), right_col=(24, 34, 72),
        band_col=(46, 64, 116), outline_col=(14, 18, 40),
        tip_kind="star", tip_col=glow, stripe_col=(154, 186, 240),
    )
    c.line(_quad_pts((123, 173), (150, 166.5), (177, 173), 12), rgb(trim, 215), 1.4)

    # 5. Glowing eye brooch on chest + spy props (held '?' mystery card on left, subtle gloved 'hush' hand below chin!)
    diamond(c, 150, 278, 13.5, rgb((20, 30, 66), 255), rgb((164, 198, 248), 235))
    _eye(c, 150, 278, 8.2, 4.6, glow, lid=(220, 234, 255), sclera=(238, 244, 255), glow=glow, glow_blur=5)

    # Left sleeved hand holding up a tilted '?' wager card
    _glow(c, 6, lambda g: g.circle(112, 292, 18, fill=rgb(glow, 110)))
    _mini_card(c, 112, 290, 23, 32, -14, (24, 36, 76), (186, 214, 255), glyph="?", glyph_col=(214, 234, 255))
    c.polygon([(84, 320), (104, 320), (112, 306), (96, 298)], fill=rgb((22, 32, 68), 255), outline=rgb((10, 14, 30), 245), width=1.8)
    c.ellipse((100, 298, 116, 310), fill=rgb(skin, 255), outline=rgb(dark, 235), width=1.4)

    # Right sleeved arm & gloved hand poised at chin level with hush index finger just touching lower lip!
    c.polygon([(196, 320), (216, 320), (184, 258), (168, 264)], fill=rgb((20, 30, 64), 255), outline=rgb((10, 14, 30), 245), width=1.8)
    c.polygon([(166, 263), (184, 256), (186, 262), (168, 269)], fill=rgb(trim, 240), outline=rgb((24, 34, 70), 230), width=1.1)
    # Upright hush finger from chin (244) stopping cleanly at lower lip (220) — well below nose!
    c.line([(154, 243), (151.5, 220.5)], rgb(dark, 235), 5.2)
    c.line([(154, 243), (151.5, 220.5)], rgb(skin, 255), 3.4)
    # Curled hand palm at chin/collar level
    c.ellipse((150, 238, 169, 253), fill=rgb(mix(skin, side, 0.25), 255), outline=rgb(dark, 235), width=1.4)
    c.line([(153, 244), (164, 243)], rgb(mix(side, dark, 0.4), 175), 1.0)
    c.line([(154, 248), (165, 247)], rgb(mix(side, dark, 0.4), 175), 1.0)


# ---- Q♠ · Cursed Queen : the dark iron sovereign ---------------------------

def draw_cursed_queen(c):
    base, glow, trim = (24, 14, 28), (196, 56, 84), (218, 180, 96)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.20, seed=19)
    _glow(c, 14, lambda g: g.circle(150, 192, 62, fill=rgb((168, 38, 68), 110)))
    c.circle(150, 192, 58, outline=rgb((224, 182, 108), 110), width=1.4)
    for i in range(16):
        a = 2 * math.pi * i / 16
        r0, r1 = 60, 74 if i % 2 == 0 else 67
        c.line([(150 + r0 * math.cos(a), 192 + r0 * math.sin(a)), (150 + r1 * math.cos(a), 192 + r1 * math.sin(a))], rgb((216, 164, 98), 115), 1.2)

    skin, side, dark = (228, 214, 210), (156, 128, 142), (46, 28, 44)
    hair = (22, 16, 26)
    # 1. Flowing raven hair behind shoulders
    _flowing_hair_back(c, 150, 168, 278, 44, hair, (8, 6, 12), hi_col=(82, 68, 98))

    # 2. Properly connected porcelain neck & ears + dark wine-velvet gothic gown!
    draw_neck_and_ears(c, 150, 196, 24.5, 31.5, skin, dark=dark, neck_w=0.39, neck_bot=256, ears=True)
    # Velvet ribbon choker with crimson ruby drop
    c.line(_quad_pts((139, 236), (150, 240), (161, 236), 8), rgb((28, 16, 28), 245), 2.4)
    diamond(c, 150, 241, 3.6, rgb((204, 36, 54), 255), rgb(trim, 240))
    _queen_gown(c, (68, 20, 40), (118, 30, 50), trim, outline_col=(18, 10, 18), y_collar=244, y_bot=320)
    # High gothic lace collar wings behind neck
    for sx in (-1, 1):
        c.polygon([(150 + sx * 20, 246), (150 + sx * 38, 224), (150 + sx * 14, 236)], fill=rgb((44, 16, 30), 245), outline=rgb(trim, 215), width=1.4)

    # 3. Smoothly shaded porcelain face
    shade_face(c, 150, 196, 24.5, 31.5, base=skin, side=side, dark=dark, jaw=0.73, blush=0.10)

    # 4. Aligned piercing slate-teal eyes with kohl wings, sculpted nose, blood-crimson lips
    draw_aligned_eyes(
        c, 150, 193.5, 10.6, 6.2, 3.4,
        iris=(72, 136, 156), sclera=(244, 242, 246), lid=(24, 14, 26),
        brow_col=(32, 20, 32), brow_style="arched", brow_w=1.9,
        gaze=(0.0, 0.0), kohl=True,
    )
    draw_sculpted_nose_and_mouth(c, 150, 193.5, 206.0, 215.5, skin, dark=dark, lip_col=(154, 24, 44), scale=0.95)

    for sx in (-1, 1):
        c.circle(150 + sx * 25, 208, 2.8, fill=rgb(GOLD_LIGHT, 250), outline=rgb((70, 44, 18), 230), width=1.0)
        diamond(c, 150 + sx * 25, 216.5, 3.8, rgb((196, 36, 54), 250), rgb(trim, 235))

    # 5. Parted raven hair framing temples + curved dark-iron spiked crown
    _flowing_hair_front(c, 150, 168, 25.5, hair, (10, 8, 14), long_locks=True)
    draw_curved_crown(
        c, 150, 169, 28.5,
        peaks=[(116, 134), (132, 150), (150, 116), (168, 150), (184, 134)],
        fill_col=(36, 28, 44),
        band_col=(52, 38, 56),
        outline_col=trim,
        gems=[(-16, (186, 32, 48), "circle", 3.2), (0, (220, 42, 58), "diamond", 5.0), (16, (186, 32, 48), "circle", 3.2)],
    )

    # 6. Cursed Spade orb cradled by dark-velvet sleeved hands
    ocx, ocy = 150, 296
    _orb(c, ocx, ocy, 15.5, (28, 22, 54), (16, 12, 30), glow=(196, 44, 74), glow_r=30)
    c.circle(ocx, ocy, 15.5, outline=rgb(trim, 240), width=1.8)
    draw_suit(c, "spades", ocx, ocy, 18.5, rgb((248, 224, 162), 255))
    draw_sleeved_hands(c, 130, 304, 170, 304, skin, (56, 18, 34), trim, dark=dark, scale=0.95)


# ---- K♠ · King's Hex : the hexer -------------------------------------------

def draw_kings_hex(c):
    base, glow, trim = (14, 14, 32), (96, 224, 172), (156, 230, 198)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.18, seed=31)
    cx, cy, rad = 150, 194, 78
    _glow(c, 8, lambda g: g.circle(cx, cy, rad, outline=rgb(glow, 115), width=3.8))
    for off in (0, 60):
        tri = [(cx + rad * math.cos(math.radians(off + 90 + k * 120)), cy + rad * math.sin(math.radians(off + 90 + k * 120))) for k in range(3)]
        c.polygon(tri, outline=rgb(glow, 145), width=1.9)
    c.circle(cx, cy, rad + 7, outline=rgb(mix(glow, GOLD, 0.4), 100), width=1.2)
    for (wx, wy, wr) in [(86, 148, 18), (214, 160, 15), (88, 236, 14), (214, 122, 11)]:
        _glow(c, 5, lambda g, wx=wx, wy=wy, wr=wr: g.circle(wx, wy, wr * 0.6, fill=rgb(glow, 90)))
        wisp = _cubic_pts((wx, wy + wr), (wx - wr * 0.55, wy + wr * 0.3), (wx - wr * 0.35, wy - wr * 0.4), (wx, wy - wr), 10) + _cubic_pts((wx, wy - wr), (wx + wr * 0.45, wy - wr * 0.3), (wx + wr * 0.55, wy + wr * 0.35), (wx, wy + wr), 10)[1:]
        c.polygon(wisp, fill=rgb(mix(glow, (16, 30, 34), 0.35), 180), outline=rgb(glow, 190), width=1.0)

    skin, side, dark = (206, 198, 208), (132, 124, 152), (34, 26, 48)
    # 1. Dark hair behind ears + neck + high-collared hexer robe
    for sx in (-1, 1):
        c.polygon([(150 + sx * 23, 172), (150 + sx * 36, 188), (150 + sx * 35, 226), (150 + sx * 24, 218)], fill=rgb((44, 42, 62), 255), outline=rgb((16, 14, 26), 230), width=1.4)
    draw_neck_and_ears(c, 150, 196, 26.5, 32.5, skin, dark=dark, neck_bot=254, ears=True)

    # Flared arcane wing-collar & robe
    for sx in (-1, 1):
        c.polygon([(150 + sx * 36, 256), (150 + sx * 62, 220), (150 + sx * 20, 240)], fill=rgb((48, 36, 72), 255), outline=rgb(trim, 230), width=1.8)
    robe_pts = [(80, 320), (88, 272), (118, 246), (150, 242), (182, 246), (212, 272), (220, 320)]
    c.polygon(robe_pts, fill=rgb((34, 26, 52), 255), outline=rgb((10, 8, 20), 255), width=2.2)
    c.polygon([(126, 250), (150, 298), (174, 250)], fill=rgb((18, 46, 42), 255), outline=rgb(glow, 195), width=1.6)
    for i in range(4):
        c.line([(94 + i * 2, 286 + i * 8), (126 + i * 2, 278 + i * 8)], rgb(glow, 105), 1.3)
        c.line([(206 - i * 2, 286 + i * 8), (174 - i * 2, 278 + i * 8)], rgb(glow, 105), 1.3)

    # 2. Gaunt pale face + aligned emerald-glowing eyes (zero black box artifacts!)
    shade_face(c, 150, 196, 26.5, 32.5, base=skin, side=side, dark=dark, jaw=0.70, blush=0.0)
    for sx in (-1, 1):
        c.line(_quad_pts((150 + sx * 19, 202), (150 + sx * 15, 212), (150 + sx * 12, 218), 6), rgb((104, 96, 126), 140), 1.2)
    draw_aligned_eyes(
        c, 150, 194.0, 11.4, 6.4, 3.3,
        iris=glow, sclera=(26, 42, 38), lid=(18, 16, 28),
        brow_col=(28, 26, 42), brow_style="stern", brow_w=2.4,
        gaze=(0.0, 0.0), glow=glow,
    )
    draw_sculpted_nose_and_mouth(c, 150, 194.0, 206.5, 215.0, skin, dark=dark, expr="none", scale=0.98)

    # Third-eye diamond sigil on brow
    _glow(c, 4, lambda g: g.circle(150, 181, 7.5, fill=rgb(glow, 160)))
    diamond(c, 150, 181, 3.8, rgb((220, 255, 238), 255), rgb(glow, 255))

    # Sculpted dark hexer beard with subtle mint-silver highlights
    _royal_beard(
        c, 150, 205, 272, 24.5,
        fill_col=(34, 34, 52), shade_col=(18, 22, 34),
        stache_col=(44, 44, 66), outline_col=(110, 182, 162),
        smile_col=(18, 16, 28),
    )

    # 3. Curved black-iron spiked crown
    draw_curved_crown(
        c, 150, 170, 29.5,
        peaks=[(110, 120), (130, 142), (140, 102), (150, 128), (160, 102), (170, 142), (190, 120)],
        fill_col=(24, 22, 38),
        band_col=(38, 34, 58),
        outline_col=trim,
        gems=[(-17, (58, 154, 130), "diamond", 3.8), (0, glow, "diamond", 5.2), (17, (58, 154, 130), "diamond", 3.8)],
    )

    # 4. Glowing hexagram orb cupped by sleeved hands
    _orb(c, 150, 296, 15.5, (22, 62, 54), (18, 28, 36), glow=glow, glow_r=30)
    c.circle(150, 296, 11.5, outline=rgb(glow, 230), width=1.4)
    for off in (0, 60):
        tri = [(150 + 8.5 * math.cos(math.radians(off + 90 + k * 120)), 296 + 8.5 * math.sin(math.radians(off + 90 + k * 120))) for k in range(3)]
        c.polygon(tri, outline=rgb((196, 255, 230), 240), width=1.1)
    draw_sleeved_hands(c, 130, 304, 170, 304, skin, (36, 28, 56), trim, dark=dark, scale=0.96)


# ---- J♥ · Jack's Vow : the oathbound troubadour ----------------------------

def draw_jacks_vow(c):
    base, glow, trim = (44, 14, 28), (255, 150, 146), (255, 216, 166)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.24, seed=41)
    _glow(c, 12, lambda g: g.circle(150, 192, 56, fill=rgb((255, 142, 130), 110)))
    c.circle(150, 192, 54, outline=rgb((255, 206, 174), 128), width=1.5)
    for (hx, hy, hs, rot, a) in [(84, 130, 17, -18, 200), (216, 126, 16, 16, 190), (78, 200, 12, -8, 150), (222, 198, 12, 10, 150), (96, 240, 9.5, -12, 130), (204, 242, 9.5, 12, 130)]:
        _heart(c, hx, hy, hs, fill=rgb((255, 148, 150), a), outline=rgb((255, 224, 188), min(230, a + 20)), width=1.1, rot=math.radians(rot))
    _star(c, 112, 104, 4.0, rgb((255, 234, 204), 215))
    _star(c, 194, 106, 3.4, rgb((255, 234, 204), 200))

    skin, side, dark = (238, 208, 178), (186, 140, 108), (78, 46, 32)
    hair_col = (118, 58, 32)
    # 1. Warm auburn curls behind ears + neck + crimson harlequin doublet
    for sx in (-1, 1):
        for k, (ox, oy, rr) in enumerate([(26, 182, 10.5), (30, 197, 9.8), (28, 212, 8.6)]):
            c.circle(150 + sx * ox, oy, rr, fill=rgb(mix(hair_col, (40, 18, 10), 0.16 if sx == 1 else 0.0), 255), outline=rgb((52, 24, 14), 230), width=1.3)

    draw_neck_and_ears(c, 150, 198, 25.5, 31.5, skin, dark=dark, neck_bot=254, ears=False)
    _harlequin_torso(c, (116, 26, 44), (242, 204, 158), (250, 228, 190), (34, 12, 20), y_collar=242, y_bot=320)
    c.line([(92, 280), (150, 310), (208, 280)], rgb((250, 212, 152), 215), 2.8)
    _ruff_collar(c, 150, 243, (250, 232, 202), (96, 42, 28))

    # 2. Youthful face + aligned warm hazel eyes + gentle smile
    shade_face(c, 150, 198, 25.5, 31.5, base=skin, side=side, dark=dark, jaw=0.78, blush=0.18)
    draw_aligned_eyes(
        c, 150, 195.0, 10.8, 6.0, 3.4,
        iris=(108, 68, 38), lid=(52, 28, 22),
        brow_col=(92, 46, 26), brow_style="kind", brow_w=2.0,
        gaze=(0.0, 0.0),
    )
    draw_sculpted_nose_and_mouth(c, 150, 195.0, 207.5, 216.5, skin, dark=dark, expr="smile", scale=0.95)

    # Soft auburn temple curls overlapping upper hairline
    for sx in (-1, 1):
        c.circle(150 + sx * 24, 178, 7.5, fill=rgb(hair_col, 255), outline=rgb((52, 24, 14), 220), width=1.2)

    # 3. Draped crimson velvet troubadour beret with curved gold brow-band & sweeping plume (no floating frisbee!)
    sh = Canvas(c.w, c.h)
    sh.ellipse((122, 172, 178, 184), fill=rgb((28, 8, 14), 105))
    c.paste(sh.blur(3.0))
    beret = (
        [(120, 176)]
        + _cubic_pts((120, 176), (110, 144), (132, 118), (156, 120), 12)[1:]
        + _cubic_pts((156, 120), (184, 122), (196, 146), (180, 176), 12)[1:]
        + _quad_pts((180, 176), (150, 168), (120, 176), 10)[1:]
    )
    c.polygon(beret, fill=rgb((136, 28, 48), 255), outline=rgb((42, 12, 20), 255), width=2.1)
    c.line(_quad_pts((130, 148), (154, 138), (178, 150), 8), rgb((86, 16, 30), 160), 1.7)
    band_top = _quad_pts((119, 173), (150, 166.5), (181, 173), 12)
    band_bot = _quad_pts((180, 179.5), (150, 173), (120, 179.5), 12)
    c.polygon(band_top + band_bot, fill=rgb((244, 206, 146), 255), outline=rgb((84, 46, 20), 245), width=1.6)

    # Sweeping ivory plume tucked cleanly behind heart pin
    plume = (
        [(172, 170)]
        + _cubic_pts((172, 170), (182, 134), (204, 102), (228, 92), 12)[1:]
        + _cubic_pts((228, 92), (222, 118), (202, 148), (178, 172), 12)[1:]
    )
    c.polygon(plume, fill=rgb((248, 236, 210), 255), outline=rgb((108, 68, 38), 235), width=1.6)
    c.line(_quad_pts((175, 170), (198, 130), (224, 96), 10), rgb((192, 144, 90), 220), 1.6)
    _heart(c, 174, 172, 11.5, fill=rgb((238, 64, 78), 255), outline=rgb(trim, 250), width=1.2)

    # 4. Radiant heart pledge cradled by crimson-sleeved hands
    _glow(c, 9, lambda g: g.circle(150, 294, 25, fill=rgb((255, 156, 138), 140)))
    _heart(c, 150, 293, 27, fill=rgb((236, 62, 76), 255), outline=rgb((255, 226, 172), 250), width=1.9)
    _heart(c, 145, 289, 9.5, fill=rgb((255, 194, 180), 160))
    draw_sleeved_hands(c, 129, 303, 171, 303, skin, (116, 26, 44), trim, dark=dark, scale=0.95)


# ---- Q♥ · Queen's Mercy : the dawn mother ----------------------------------

def _draw_dove(c, cx, cy, flip=1):
    """Graceful curved white dove with arched wing and olive sprig."""
    _glow(c, 5, lambda g: g.circle(cx, cy, 13, fill=rgb((255, 246, 220), 105)))
    # Raised back wing
    wing_b = (
        [(cx - flip * 2, cy - 1)]
        + _quad_pts((cx - flip * 2, cy - 1), (cx - flip * 1, cy - 16), (cx + flip * 9, cy - 17), 8)[1:]
        + _quad_pts((cx + flip * 9, cy - 17), (cx + flip * 8, cy - 7), (cx + flip * 3, cy - 1), 8)[1:]
    )
    c.polygon(wing_b, fill=rgb((238, 228, 210), 255), outline=rgb((132, 102, 78), 210), width=1.0)
    # Smooth bird body + breast + fan tail
    body = (
        [(cx + flip * 12, cy - 4)]
        + _quad_pts((cx + flip * 12, cy - 4), (cx + flip * 13, cy + 5), (cx + flip * 1, cy + 6), 8)[1:]
        + _quad_pts((cx + flip * 1, cy + 6), (cx - flip * 10, cy + 6), (cx - flip * 16, cy + 2), 8)[1:]
        + [(cx - flip * 13, cy - 3)]
        + _quad_pts((cx - flip * 13, cy - 3), (cx - flip * 3, cy - 3), (cx + flip * 6, cy - 7), 8)[1:]
        + _quad_pts((cx + flip * 6, cy - 7), (cx + flip * 10, cy - 9), (cx + flip * 12, cy - 4), 6)[1:]
    )
    c.polygon(body, fill=rgb((252, 246, 234), 255), outline=rgb((132, 102, 78), 225), width=1.15)
    # Foreground swept wing
    wing_f = (
        [(cx + flip * 2, cy)]
        + _quad_pts((cx + flip * 2, cy), (cx - flip * 8, cy - 14), (cx - flip * 14, cy - 13), 8)[1:]
        + _quad_pts((cx - flip * 14, cy - 13), (cx - flip * 10, cy - 2), (cx - flip * 2, cy + 3), 8)[1:]
    )
    c.polygon(wing_f, fill=rgb((248, 240, 224), 255), outline=rgb((132, 102, 78), 215), width=1.05)
    # Beak, eye & olive twig
    c.polygon([(cx + flip * 12, cy - 5), (cx + flip * 17, cy - 3.5), (cx + flip * 12, cy - 2.2)], fill=rgb((236, 172, 78), 255))
    c.circle(cx + flip * 9.5, cy - 4.8, 1.0, fill=rgb((48, 34, 28), 255))
    c.line([(cx + flip * 14, cy - 2.5), (cx + flip * 21, cy + 2)], rgb((104, 146, 82), 235), 1.4)
    c.ellipse((cx + flip * 18 - 2, cy - 1, cx + flip * 18 + 2, cy + 2), fill=rgb((124, 168, 96), 240))


def draw_queens_mercy(c):
    base, glow, trim = (54, 24, 34), (255, 216, 152), (255, 228, 172)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.26, seed=51)
    _glow(c, 14, lambda g: g.circle(150, 188, 66, fill=rgb((255, 212, 146), 145)))
    c.circle(150, 188, 62, outline=rgb((255, 236, 190), 132), width=1.5)
    c.circle(150, 188, 71, outline=rgb((255, 206, 136), 72), width=1.1)
    for k in range(20):
        a = 2 * math.pi * k / 20
        r0, r1 = 64, 80 if k % 2 == 0 else 72
        c.line([(150 + r0 * math.cos(a), 188 + r0 * math.sin(a)), (150 + r1 * math.cos(a), 188 + r1 * math.sin(a))], rgb((255, 232, 178), 135), 1.3)

    _draw_dove(c, 92, 126, flip=1)
    _draw_dove(c, 208, 126, flip=-1)
    for (hx, hy, hs, rot, a) in [(82, 190, 11, -14, 160), (218, 192, 11, 12, 160), (92, 244, 8.5, -12, 140), (208, 246, 8.5, 10, 140)]:
        _heart(c, hx, hy, hs, fill=rgb((255, 174, 152), a), outline=rgb((255, 236, 194), min(230, a + 20)), width=1.0, rot=math.radians(rot))

    skin, side, dark = (248, 224, 200), (202, 154, 126), (82, 48, 34)
    hair = (146, 82, 44)
    # 1. Flowing wavy auburn hair behind shoulders
    _flowing_hair_back(c, 150, 168, 278, 45, hair, (58, 28, 14), hi_col=(198, 128, 78))

    # 2. Tapered neck & ears + ivory-and-rose brocade gown
    draw_neck_and_ears(c, 150, 196, 24.5, 31.5, skin, dark=dark, neck_w=0.38, neck_bot=256, ears=True)
    c.line(_quad_pts((138, 238), (150, 244), (162, 238), 10), rgb(trim, 235), 1.6)
    c.circle(150, 243.5, 3.0, fill=rgb((255, 246, 224), 255), outline=rgb((124, 84, 42), 230), width=0.9)
    _queen_gown(c, (244, 226, 204), (204, 98, 104), (218, 170, 96), outline_col=(66, 34, 38), y_collar=244, y_bot=320)

    # 3. Warm serene face + aligned emerald eyes + rose lips
    shade_face(c, 150, 196, 24.5, 31.5, base=skin, side=side, dark=dark, jaw=0.74, blush=0.20)
    draw_aligned_eyes(
        c, 150, 193.5, 10.5, 6.0, 3.4,
        iris=(76, 134, 82), lid=(48, 28, 24),
        brow_col=(112, 62, 34), brow_style="arched", brow_w=1.8,
        gaze=(0.0, 0.0), kohl=True,
    )
    draw_sculpted_nose_and_mouth(c, 150, 193.5, 206.0, 215.5, skin, dark=dark, lip_col=(188, 56, 66), scale=0.94)

    for sx in (-1, 1):
        c.circle(150 + sx * 24.5, 208, 2.8, fill=rgb((255, 242, 214), 255), outline=rgb((124, 82, 42), 230), width=0.9)
        c.circle(150 + sx * 24.5, 215, 2.3, fill=rgb((255, 218, 170), 245), outline=rgb((124, 82, 42), 210), width=0.8)

    # 4. Soft parted auburn waves + curved golden crown of mercy
    _flowing_hair_front(c, 150, 168, 25.5, hair, (58, 28, 14), long_locks=True)
    draw_curved_crown(
        c, 150, 169, 28.0,
        peaks=[(116, 134), (133, 149), (150, 116), (167, 149), (184, 134)],
        fill_col=(238, 194, 94),
        band_col=(252, 222, 146),
        outline_col=(94, 58, 22),
        gems=[(-16, (255, 244, 214), "circle", 2.8), (0, (206, 52, 64), "heart", 4.4), (16, (255, 244, 214), "circle", 2.8)],
    )

    # 5. Golden chalice of mercy cradled by ivory-sleeved hands
    _glow(c, 9, lambda g: g.circle(150, 294, 26, fill=rgb((255, 212, 146), 140)))
    c.polygon([(134, 282), (166, 282), (160, 302), (150, 309), (140, 302)], fill=rgb((248, 208, 112), 255), outline=rgb((108, 68, 22), 245), width=1.8)
    c.rect((146.5, 306, 153.5, 316), fill=rgb((244, 202, 104), 255), outline=rgb((108, 68, 22), 240), width=1.2)
    c.ellipse((137, 314, 163, 320), fill=rgb((248, 208, 112), 255), outline=rgb((108, 68, 22), 240), width=1.4)
    _heart(c, 150, 273, 19, fill=rgb((254, 238, 196), 255), outline=rgb((255, 248, 222), 255), width=1.1)
    _heart(c, 150, 274, 13, fill=rgb((226, 82, 88), 255), outline=rgb((112, 30, 36), 220), width=1.0)
    draw_sleeved_hands(c, 128, 303, 172, 303, skin, (238, 218, 196), (218, 172, 98), dark=dark, scale=0.95)


# ---- K♥ · King's Gift : the gift-giver -------------------------------------

def draw_kings_gift(c):
    base, glow, trim = (42, 14, 22), (255, 190, 102), (252, 224, 172)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.25, seed=61)
    _glow(c, 12, lambda g: g.circle(150, 190, 60, fill=rgb((255, 178, 96), 125)))
    c.circle(150, 190, 56, outline=rgb((255, 224, 164), 118), width=1.5)
    # Smooth flowing ribbon streamers + floating hearts
    for sgn in (-1, 1):
        rib = _cubic_pts((150 + sgn * 56, 106), (150 + sgn * 84, 112), (150 + sgn * 64, 134), (150 + sgn * 86, 148), 16)
        c.line(rib, rgb((255, 208, 130), 195), 3.4)
        c.line(rib, rgb((152, 30, 44), 225), 1.6)
    for (hx, hy, hs, rot, a) in [(82, 162, 12, -15, 180), (218, 164, 12, 15, 180), (80, 218, 9, -10, 140), (220, 216, 9, 10, 140)]:
        _heart(c, hx, hy, hs, fill=rgb((244, 122, 112), a), outline=rgb((255, 228, 176), min(230, a + 25)), width=1.0, rot=math.radians(rot))

    skin, side, dark = (234, 200, 164), (184, 138, 102), (78, 46, 30)
    # 1. Silver hair + neck + crimson robe with plush ermine fur mantle (no bullseye circles!)
    for sx in (-1, 1):
        c.polygon([(150 + sx * 23, 172), (150 + sx * 36, 188), (150 + sx * 35, 224), (150 + sx * 24, 216)], fill=rgb((214, 206, 192), 255), outline=rgb((104, 88, 72), 225), width=1.4)
    draw_neck_and_ears(c, 150, 195, 27.0, 32.5, skin, dark=dark, neck_bot=254, ears=True)

    robe_pts = [(78, 320), (88, 270), (116, 246), (150, 242), (184, 246), (212, 270), (222, 320)]
    c.polygon(robe_pts, fill=rgb((102, 26, 40), 255), outline=rgb((32, 10, 16), 255), width=2.2)
    # Sculpted ermine fur shoulder capelet with classic black ermine tail flecks
    ermine = (
        _quad_pts((92, 268), (116, 243), (150, 244), 10)
        + _quad_pts((150, 244), (184, 243), (208, 268), 10)[1:]
        + _quad_pts((208, 268), (184, 282), (150, 278), 10)[1:]
        + _quad_pts((150, 278), (116, 282), (92, 268), 10)[1:]
    )
    c.polygon(ermine, fill=rgb((248, 236, 210), 255), outline=rgb((102, 68, 38), 235), width=1.6)
    for fx, fy in [(108, 264), (124, 258), (176, 258), (192, 264)]:
        c.polygon([(fx, fy - 3), (fx + 1.8, fy + 2.5), (fx, fy + 4), (fx - 1.8, fy + 2.5)], fill=rgb((38, 26, 22), 215))
        c.circle(fx, fy - 4.2, 0.9, fill=rgb((38, 26, 22), 200))

    # 2. Kind monarch face + aligned warm brown eyes + flowing silver beard
    shade_face(c, 150, 195, 27.0, 32.5, base=skin, side=side, dark=dark, jaw=0.82, blush=0.14)
    draw_aligned_eyes(
        c, 150, 193.0, 11.4, 6.2, 3.4,
        iris=(116, 74, 38), lid=(48, 28, 20),
        brow_col=(232, 224, 208), brow_style="kind", brow_w=2.6,
        gaze=(0.0, 0.0),
    )
    draw_sculpted_nose_and_mouth(c, 150, 193.0, 205.5, 214.0, skin, dark=dark, expr="none", scale=0.98)
    _royal_beard(
        c, 150, 204, 270, 26.5,
        fill_col=(244, 236, 222), shade_col=(182, 162, 138),
        stache_col=(250, 244, 230), outline_col=(106, 84, 62),
        smile_col=(128, 52, 44),
    )

    # 3. Curved gold crown with ruby heart
    draw_curved_crown(
        c, 150, 169, 29.5,
        peaks=[(110, 122), (130, 141), (140, 106), (150, 127), (160, 106), (170, 141), (190, 122)],
        fill_col=(242, 198, 98),
        band_col=(252, 220, 140),
        outline_col=(82, 48, 18),
        gems=[(-17, (252, 236, 184), "circle", 3.0), (0, (208, 42, 56), "heart", 4.8), (17, (252, 236, 184), "circle", 3.0)],
    )

    # 4. Ribboned royal gift box presented by crimson-sleeved hands
    _glow(c, 10, lambda g: g.rect((116, 274, 184, 318), fill=rgb((255, 176, 96), 125), radius=8))
    c.rect((122, 284, 178, 319), fill=rgb((154, 32, 46), 255), outline=rgb((54, 14, 20), 255), width=1.9, radius=3)
    c.rect((118, 274, 182, 286), fill=rgb((178, 40, 54), 255), outline=rgb((54, 14, 20), 255), width=1.9, radius=3)
    c.rect((146, 274, 154, 319), fill=rgb((250, 224, 166), 255), outline=rgb((108, 68, 28), 235), width=1.0)
    for sgn in (-1, 1):
        bow = _quad_pts((150, 274), (150 + sgn * 18, 258), (150 + sgn * 22, 269), 6) + _quad_pts((150 + sgn * 22, 269), (150 + sgn * 14, 276), (150, 274), 6)[1:]
        c.polygon(bow, fill=rgb((252, 228, 174), 255), outline=rgb((104, 64, 24), 240), width=1.4)
    c.circle(150, 274, 4.6, fill=rgb((254, 234, 184), 255), outline=rgb((104, 64, 24), 245), width=1.3)
    draw_sleeved_hands(c, 114, 302, 186, 302, skin, (102, 26, 40), (248, 224, 172), dark=dark, scale=0.95)


# ---- J♦ · Jack's Windfall : the lucky cavalier -----------------------------

def draw_jacks_windfall(c):
    base, glow, trim = (12, 46, 48), (255, 208, 86), (255, 234, 166)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.24, seed=71)
    _glow(c, 12, lambda g: g.circle(150, 192, 60, fill=rgb((255, 198, 80), 125)))
    c.circle(150, 192, 55, outline=rgb((255, 236, 180), 125), width=1.4)
    for k in range(16):
        a = 2 * math.pi * k / 16
        c.line([(150 + 58 * math.cos(a), 192 + 58 * math.sin(a)), (150 + (71 if k % 2 == 0 else 65) * math.cos(a), 192 + (71 if k % 2 == 0 else 65) * math.sin(a))], rgb((255, 226, 146), 150), 1.3)
    for (cx_, cy_, cr) in [(84, 124, 7.5), (104, 102, 5.8), (198, 108, 8.0), (218, 138, 6.2), (80, 188, 6.5), (220, 194, 7.2), (92, 232, 5.8), (208, 236, 6.2)]:
        _coin(c, cx_, cy_, cr)

    skin, side, dark = (232, 198, 160), (178, 132, 94), (74, 46, 28)
    # 1. Back brim of wide teal cavalier hat (behind head & hair!)
    back_brim = (
        _quad_pts((80, 176), (112, 190), (150, 190), 10)
        + _quad_pts((150, 190), (188, 190), (220, 176), 10)[1:]
        + _quad_pts((220, 176), (188, 164), (150, 164), 10)[1:]
        + _quad_pts((150, 164), (112, 164), (80, 176), 10)[1:]
    )
    c.polygon(back_brim, fill=rgb((12, 46, 50), 255), outline=rgb((6, 20, 22), 255), width=2.0)

    # Chestnut hair locks
    for sx in (-1, 1):
        c.polygon([(150 + sx * 22, 174), (150 + sx * 33, 188), (150 + sx * 32, 218), (150 + sx * 23, 208)], fill=rgb((88, 52, 30), 255), outline=rgb((36, 20, 12), 225), width=1.3)

    # 2. Neck & ears + teal-and-gold harlequin doublet & ruff
    draw_neck_and_ears(c, 150, 198, 25.5, 31.5, skin, dark=dark, neck_bot=254, ears=True)
    _harlequin_torso(c, (20, 72, 76), (246, 204, 92), (248, 232, 190), (6, 22, 24), y_collar=242, y_bot=320)
    _ruff_collar(c, 150, 243, (252, 238, 204), (92, 62, 22))

    # 3. Charming winking face
    shade_face(c, 150, 198, 25.5, 31.5, base=skin, side=side, dark=dark, jaw=0.78, blush=0.12)
    draw_aligned_eyes(
        c, 150, 195.0, 10.8, 6.0, 3.4,
        iris=(48, 122, 108), lid=(44, 26, 18),
        brow_col=(68, 40, 24), brow_style="cocked", brow_w=2.1,
        gaze=(0.15, 0.0), wink_right=True,
    )
    draw_sculpted_nose_and_mouth(c, 150, 195.0, 207.5, 216.5, skin, dark=dark, expr="smirk", scale=0.96)

    # 4. Cavalier hat crown + three lucky cards TUCKED INTO the gold hatband + swept front brim!
    hat_sh = Canvas(c.w, c.h)
    hat_sh.ellipse((116, 170, 184, 184), fill=rgb((8, 18, 20), 115))
    c.paste(hat_sh.blur(3.0))

    crown_pts = (
        [(114, 168)]
        + _quad_pts((114, 168), (120, 126), (150, 122), 10)[1:]
        + _quad_pts((150, 122), (180, 126), (186, 168), 10)[1:]
    )
    c.polygon(crown_pts, fill=rgb((26, 92, 96), 255), outline=rgb((6, 22, 24), 255), width=2.1)
    # Three lucky mini-cards tucked neatly behind the gold hatband (at right side of crown!)
    for (cx_, cy_, rot, mark_c) in [(160, 146, -12, (28, 104, 104)), (170, 144, 8, (214, 68, 54)), (179, 148, 26, (28, 104, 104))]:
        _mini_card(c, cx_, cy_, 16, 23, rot, (250, 238, 208), (118, 82, 24), mark=mark_c)

    # Gold hatband overlapping the bottom of the tucked cards!
    band_pts = _quad_pts((113, 164), (150, 158), (187, 164), 12) + _quad_pts((186, 170), (150, 164), (114, 170), 12)
    c.polygon(band_pts, fill=rgb((250, 212, 104), 255), outline=rgb((84, 52, 16), 245), width=1.5)

    # Swept cavalier front brim arching stylishly across forehead
    front_brim = (
        _cubic_pts((80, 176), (108, 156), (192, 158), (220, 176), 16)
        + _cubic_pts((220, 176), (188, 167), (112, 166), (80, 176), 16)[1:]
    )
    c.polygon(front_brim, fill=rgb((22, 82, 86), 255), outline=rgb((6, 22, 24), 255), width=2.0)
    c.line(_cubic_pts((86, 174.5), (114, 159.5), (186, 160.5), (214, 174.5), 14), rgb((250, 212, 104), 195), 1.3)
    diamond(c, 150, 162, 4.6, rgb((212, 52, 48), 255), rgb(trim, 245))

    # 5. Fanned winning cards + coins held by teal-sleeved hands
    _glow(c, 9, lambda g: g.circle(150, 296, 26, fill=rgb((255, 200, 86), 125)))
    for (cx_, rot, mc) in [(131, -24, (28, 100, 100)), (150, 0, (214, 66, 54)), (169, 24, (28, 100, 100))]:
        _mini_card(c, cx_, 296, 20, 28, rot, (250, 238, 208), (124, 84, 24), mark=mc)
    for (cx_, cy_, cr) in [(106, 294, 7.5), (194, 292, 8.0), (150, 314, 6.2)]:
        _coin(c, cx_, cy_, cr)
    draw_sleeved_hands(c, 122, 305, 178, 305, skin, (20, 72, 76), (250, 214, 114), dark=dark, scale=0.94)


# ---- Q♦ · Queen's Gaze : the sapphire seer ---------------------------------

def draw_queens_gaze(c):
    base, glow, trim = (8, 26, 58), (92, 214, 240), (204, 232, 252)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.22, seed=81)
    rng = random.Random(81)
    for _ in range(20):
        x, y = rng.uniform(86, 214), rng.uniform(98, 236)
        if ((x - 150) ** 2 + (y - 186) ** 2) > 48 ** 2:
            _star(c, x, y, rng.uniform(1.8, 3.8), rgb((206, 238, 255), rng.randint(150, 235)))
    const = [(92, 138), (108, 120), (130, 126), (120, 148), (98, 154)]
    for a, b in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0)]:
        c.line([const[a], const[b]], rgb((150, 226, 248), 115), 1.1)

    # True cutout crescent moon inside upper-right arch (never punches an opaque circle over the arch!)
    cres_bg = crescent_points(198, 126, 12.5, 10.2, 5.2, -3.0)
    _glow(c, 5, lambda g: g.polygon(cres_bg, fill=rgb(glow, 130)))
    c.polygon(cres_bg, fill=rgb((232, 246, 255), 240), outline=rgb((140, 206, 238), 210), width=1.1)

    # Subtle celestial scrying ring centered neatly behind her crown (no bat-ear wings!)
    _glow(c, 12, lambda g: g.circle(150, 178, 56, fill=rgb((74, 186, 226), 95)))
    c.circle(150, 178, 54, outline=rgb((156, 232, 252), 125), width=1.5)
    c.circle(150, 178, 46, outline=rgb((156, 232, 252), 78), width=1.0)

    skin, side, dark = (240, 224, 212), (176, 148, 156), (38, 30, 54)
    hair = (18, 32, 62)
    # 1. Flowing midnight-blue hair with starlight glints
    _flowing_hair_back(c, 150, 168, 278, 45, hair, (6, 12, 26), hi_col=(68, 114, 168))
    for sx in (-1, 1):
        for k in range(3):
            _star(c, 150 + sx * (33 + k * 4), 214 + k * 17, 2.2, rgb((136, 228, 252), 215))

    # 2. Tapered neck & ears + sapphire choker + deep sapphire seer gown
    draw_neck_and_ears(c, 150, 196, 24.5, 31.5, skin, dark=dark, neck_w=0.38, neck_bot=256, ears=True)
    c.line(_quad_pts((139, 237), (150, 242), (161, 237), 8), rgb(trim, 235), 1.6)
    diamond(c, 150, 242.5, 3.6, rgb(glow, 255), rgb((14, 52, 78), 240))
    _queen_gown(c, (18, 58, 102), (76, 174, 204), trim, outline_col=(6, 18, 36), y_collar=244, y_bot=320)

    # 3. Moonlit face + luminous aligned cyan eyes (zero black eye-boxes!) + plum-rose lips
    shade_face(c, 150, 196, 24.5, 31.5, base=skin, side=side, dark=dark, jaw=0.73, blush=0.12)
    draw_aligned_eyes(
        c, 150, 193.5, 10.6, 6.2, 3.4,
        iris=(64, 212, 242), sclera=(238, 248, 254), lid=(16, 24, 44),
        brow_col=(20, 30, 56), brow_style="arched", brow_w=1.8,
        gaze=(0.0, 0.0), kohl=True, glow=(72, 196, 236),
    )
    draw_sculpted_nose_and_mouth(c, 150, 193.5, 206.0, 215.5, skin, dark=dark, lip_col=(148, 56, 92), scale=0.94)

    for sx in (-1, 1):
        c.circle(150 + sx * 24.5, 208, 2.6, fill=rgb((220, 244, 255), 255), outline=rgb((44, 84, 116), 235), width=0.9)
        diamond(c, 150 + sx * 24.5, 216, 3.8, rgb((84, 208, 240), 250), rgb((14, 50, 72), 240))

    # 4. Parted midnight hair + curved silver crown with watching-eye gem & true crescent finial
    _flowing_hair_front(c, 150, 168, 25.5, hair, (8, 14, 28), long_locks=True)
    draw_curved_crown(
        c, 150, 169, 28.0,
        peaks=[(116, 132), (132, 148), (141, 118), (150, 134), (159, 118), (168, 148), (184, 132)],
        fill_col=(202, 224, 240),
        band_col=(226, 240, 250),
        outline_col=(68, 96, 122),
        gems=[(-16, (86, 206, 240), "diamond", 3.6), (16, (86, 206, 240), "diamond", 3.6)],
        finials=False,
    )
    for px, py in ((116, 132), (141, 118), (159, 118), (184, 132)):
        c.circle(px, py, 2.6, fill=rgb((242, 250, 255), 255), outline=rgb((68, 96, 122), 235), width=0.9)
    # Central eye jewel on crown brow-band + true crescent finial above center valley
    _eye(c, 150, 164.5, 7.5, 3.8, (64, 206, 240), lid=(20, 56, 82), sclera=(240, 252, 255))
    cres_top = crescent_points(150, 108, 8.2, 6.6, 3.4, -2.0)
    c.polygon(cres_top, fill=rgb((242, 250, 255), 255), outline=rgb((68, 96, 122), 240), width=1.2)

    # 5. Crystal scrying orb with watching eye held by sapphire-sleeved hands
    _orb(c, 150, 296, 16.5, (48, 174, 214), (14, 44, 80), glow=(80, 212, 244), glow_r=32)
    _eye(c, 150, 296, 11.5, 5.8, (36, 168, 214), lid=(14, 56, 84), sclera=(234, 250, 255))
    draw_sleeved_hands(c, 129, 304, 171, 304, skin, (18, 58, 102), trim, dark=dark, scale=0.95)


# ---- K♦ · King's Ransom : the opulent plum king ----------------------------

def draw_kings_ransom(c):
    base, glow, trim = (34, 14, 46), (255, 186, 82), (255, 222, 154)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.24, seed=91)
    _glow(c, 12, lambda g: g.circle(150, 190, 60, fill=rgb((255, 178, 78), 115)))

    # Properly interlocked hanging golden chains on left and right!
    for sgn in (-1, 1):
        cx_ch = 150 + sgn * 56
        for k in range(5):
            ly = 104 + k * 11
            if k % 2 == 0:
                c.ellipse((cx_ch - 4.2, ly - 6.5, cx_ch + 4.2, ly + 6.5), outline=rgb((248, 208, 118), 215), width=1.8)
            else:
                c.line([(cx_ch, ly - 6.5), (cx_ch, ly + 6.5)], rgb((255, 226, 152), 235), 2.4)
    for (cx_, cy_, cr) in [(86, 176, 7.0), (214, 182, 7.5), (82, 218, 6.0), (218, 224, 6.2), (108, 102, 5.5), (192, 104, 6.0)]:
        _coin(c, cx_, cy_, cr)
    # Crossed golden keys behind shoulders
    for sgn in (-1, 1):
        c.line([(150, 272), (150 + sgn * 42, 226)], rgb((88, 56, 22), 255), 4.0)
        c.line([(150, 272), (150 + sgn * 42, 226)], rgb((246, 206, 108), 245), 2.2)
        c.circle(150 + sgn * 45, 222, 6.8, outline=rgb((250, 216, 122), 245), width=2.1)

    skin, side, dark = (224, 188, 150), (170, 126, 90), (72, 42, 28)
    # 1. Dark hair + neck + royal plum robe with heavy gold chain-of-office collar
    for sx in (-1, 1):
        c.polygon([(150 + sx * 23, 172), (150 + sx * 36, 188), (150 + sx * 35, 224), (150 + sx * 24, 216)], fill=rgb((58, 38, 28), 255), outline=rgb((22, 12, 10), 230), width=1.4)
    draw_neck_and_ears(c, 150, 195, 27.0, 32.5, skin, dark=dark, neck_bot=254, ears=True)

    robe_pts = [(78, 320), (88, 270), (116, 246), (150, 242), (184, 246), (212, 270), (222, 320)]
    c.polygon(robe_pts, fill=rgb((66, 28, 78), 255), outline=rgb((22, 8, 28), 255), width=2.2)
    c.polygon([(126, 248), (150, 294), (174, 248)], fill=rgb((22, 78, 78), 255), outline=rgb(trim, 230), width=1.7)
    for i in range(8):
        ang = math.pi * (0.12 + 0.76 * i / 7)
        c.circle(150 - 52 * math.cos(ang), 246 + 18 * math.sin(ang), 5.6, fill=rgb((244, 200, 102), 255), outline=rgb((84, 50, 16), 240), width=1.3)

    # 2. Sly aristocratic face + aligned amber eyes with one cocked brow + trimmed dark beard
    shade_face(c, 150, 195, 27.0, 32.5, base=skin, side=side, dark=dark, jaw=0.80, blush=0.08)
    draw_aligned_eyes(
        c, 150, 193.0, 11.4, 6.2, 3.3,
        iris=(112, 72, 32), lid=(42, 26, 20),
        brow_col=(48, 30, 22), brow_style="cocked", brow_w=2.3,
        gaze=(0.2, 0.0),
    )
    draw_sculpted_nose_and_mouth(c, 150, 193.0, 205.5, 214.0, skin, dark=dark, expr="none", scale=0.98)
    _royal_beard(
        c, 150, 204, 264, 25.5,
        fill_col=(62, 40, 32), shade_col=(30, 18, 14),
        stache_col=(74, 48, 38), outline_col=(22, 12, 10),
        smile_col=(24, 14, 12), rings=[(-11, 32), (11, 32)],
    )

    # 3. Curved gem-loaded golden crown
    draw_curved_crown(
        c, 150, 169, 29.5,
        peaks=[(109, 120), (129, 140), (139, 104), (150, 126), (161, 102), (171, 140), (191, 121)],
        fill_col=(244, 196, 94),
        band_col=(252, 218, 132),
        outline_col=(82, 48, 16),
        gems=[(-17, (198, 44, 60), "circle", 3.2), (0, (68, 202, 154), "diamond", 5.2), (17, (198, 44, 60), "circle", 3.2)],
    )

    # 4. Overflowing gold-bound treasure chest held by plum-sleeved hands
    _glow(c, 10, lambda g: g.rect((112, 270, 188, 318), fill=rgb((255, 178, 72), 120), radius=10))
    c.ellipse((118, 264, 182, 292), fill=rgb((88, 48, 28), 255), outline=rgb((28, 14, 10), 255), width=2.0)
    c.ellipse((123, 268, 177, 288), fill=rgb((42, 20, 14), 255))
    for (cx_, cy_, cr) in [(133, 278, 6.8), (146, 271, 7.6), (159, 272, 6.8), (170, 279, 6.0), (141, 284, 5.8), (157, 284, 6.5)]:
        _coin(c, cx_, cy_, cr)
    c.rect((118, 286, 182, 319), fill=rgb((112, 62, 34), 255), outline=rgb((28, 14, 10), 255), width=2.0, radius=3)
    for bx in (125, 175):
        c.rect((bx - 3.5, 286, bx + 3.5, 319), fill=rgb((244, 198, 98), 255), outline=rgb((82, 48, 16), 245), width=1.3)
    c.rect((118, 297, 182, 303), fill=rgb((244, 198, 98), 255), outline=rgb((82, 48, 16), 245), width=1.3)
    diamond(c, 150, 300, 5.8, rgb((76, 206, 158), 255), rgb((14, 48, 36), 250))
    draw_sleeved_hands(c, 112, 304, 188, 304, skin, (66, 28, 78), trim, dark=dark, scale=0.94)


# ---- J♣ · Jack's Shakedown : the alley bruiser -----------------------------

def draw_jacks_shakedown(c):
    base, glow, trim = (14, 34, 22), (238, 168, 84), (226, 200, 152)
    _, arch_in = _court_arch(c, base, glow, trim=trim, inner_mix=0.22, seed=101)
    _glow(c, 12, lambda g: g.circle(150, 192, 58, fill=rgb((224, 152, 70), 100)))

    # Strictly clip the diamond lattice & ghost club INSIDE the gothic arch so nothing spills out!
    def _arch_lattice(ac):
        for k in range(-5, 6):
            ac.line([(150 + k * 28, 86), (150 + k * 28 + 90, 260)], rgb((220, 174, 102), 34), 1.8)
            ac.line([(150 + k * 28, 86), (150 + k * 28 - 90, 260)], rgb((220, 174, 102), 34), 1.8)
        _club(ac, 150, 182, 104, rgb((136, 188, 128), 36))
    clip_to_poly(c, arch_in, _arch_lattice)

    for (cx_, cy_, cr) in [(88, 158, 6.5), (212, 154, 7.0), (98, 116, 5.0), (200, 112, 5.2)]:
        _coin(c, cx_, cy_, cr, alpha=195)
    _mini_card(c, 88, 222, 17, 24, -28, (226, 218, 194), (78, 64, 40), mark=(48, 96, 62))

    skin, side, dark = (214, 178, 140), (160, 118, 84), (60, 36, 24)
    # 1. Scruffy brown hair + stout neck + patched green leather doublet & rugged fur collar
    for sx in (-1, 1):
        c.polygon([(150 + sx * 22, 174), (150 + sx * 33, 190), (150 + sx * 32, 218), (150 + sx * 23, 206)], fill=rgb((64, 42, 26), 255), outline=rgb((24, 14, 8), 225), width=1.3)
    draw_neck_and_ears(c, 150, 198, 26.5, 31.5, skin, dark=dark, neck_w=0.48, neck_bot=254, ears=True)

    _harlequin_torso(c, (34, 64, 42), (194, 148, 82), (68, 102, 68), (8, 18, 12), y_collar=242, y_bot=320)
    # Stitched leather patch on chest
    c.rect((162, 276, 182, 294), fill=rgb((124, 88, 52), 250), outline=rgb((48, 30, 18), 245), width=1.3, radius=2)
    for k in range(3):
        c.line([(166 + k * 5, 278), (166 + k * 5, 292)], rgb((224, 200, 152), 185), 1.0)
    _ruff_collar(c, 150, 243, (132, 96, 60), (38, 24, 14), n=7, half_span=42)

    # 2. Rugged bruised/scarred face + aligned left eye + fitted leather eyepatch + crooked smirk!
    shade_face(c, 150, 198, 26.5, 31.5, base=skin, side=side, dark=dark, jaw=0.83, blush=0.05)
    # Subtle jaw stubble
    rng_st = random.Random(107)
    for _ in range(28):
        sx_, sy_ = rng_st.uniform(-17, 17), rng_st.uniform(209, 224)
        if sx_ * sx_ / (18 ** 2) + (sy_ - 210) ** 2 / (16 ** 2) < 1.0:
            c.circle(150 + sx_, sy_, 0.65, fill=rgb((70, 48, 34), 105))

    draw_aligned_eyes(
        c, 150, 195.0, 11.0, 6.0, 3.3,
        iris=(82, 56, 32), lid=(38, 24, 16),
        brow_col=(46, 28, 18), brow_style="stern", brow_w=2.4,
        gaze=(0.15, 0.0), skip_right=True,
    )
    # Diagonal eyepatch strap wrapping across forehead & temple + contoured leather patch over right eye
    c.line(_quad_pts((126, 181), (154, 189), (176, 186), 8), rgb((20, 18, 18), 245), 2.3)
    patch = _quad_pts((154, 188), (163, 186), (171, 189), 6) + _quad_pts((171, 189), (171, 202), (161, 203), 6)[1:] + _quad_pts((161, 203), (153, 201), (154, 188), 6)[1:]
    c.polygon(patch, fill=rgb((26, 24, 24), 255), outline=rgb((8, 8, 8), 255), width=1.6)

    draw_sculpted_nose_and_mouth(c, 150, 195.0, 207.5, 217.0, skin, dark=dark, expr="smirk", scale=0.98)
    # Cheek scar
    c.line([(131, 203), (138, 213)], rgb((176, 106, 92), 205), 1.4)
    c.line([(132, 207), (138, 205)], rgb((176, 106, 92), 165), 1.0)

    # 3. Slouching green rogue's cap with curved visor, gold cord & side bell (no floating frisbee!)
    hat_sh = Canvas(c.w, c.h)
    hat_sh.ellipse((120, 171, 180, 184), fill=rgb((8, 16, 10), 115))
    c.paste(hat_sh.blur(3.0))
    # Flopped side tail + bell
    c.polygon([(172, 156), (198, 140), (210, 152), (192, 162), (178, 172)], fill=rgb((30, 66, 42), 255), outline=rgb((8, 18, 12), 255), width=1.8)
    c.circle(211, 155, 6.2, fill=rgb((222, 174, 90), 255), outline=rgb((68, 44, 18), 245), width=1.5)
    c.circle(211, 157, 1.6, fill=rgb((48, 28, 12), 255))
    # Cap crown & curved visor
    cap = (
        [(118, 174)]
        + _cubic_pts((118, 174), (114, 144), (138, 134), (160, 136), 10)[1:]
        + _cubic_pts((160, 136), (184, 138), (190, 156), (182, 174), 10)[1:]
        + _quad_pts((182, 174), (150, 166), (118, 174), 10)[1:]
    )
    c.polygon(cap, fill=rgb((40, 82, 52), 255), outline=rgb((8, 18, 12), 255), width=2.0)
    visor = _quad_pts((116, 174), (150, 165), (184, 174), 12) + _quad_pts((182, 180), (150, 172), (118, 180), 12)
    c.polygon(visor, fill=rgb((26, 58, 36), 255), outline=rgb((8, 18, 12), 255), width=1.8)
    c.line(_quad_pts((119, 172), (150, 164), (181, 172), 10), rgb((202, 162, 92), 235), 2.4)

    # 4. Iron-studded oak cudgel over right shoulder + gripped by sleeved hand; spilling coin pouch on left
    handle = [(186, 318), (206, 198), (215, 201), (196, 318)]
    c.polygon(handle, fill=rgb((108, 68, 38), 255), outline=rgb((30, 16, 10), 255), width=2.0)
    head = (
        _quad_pts((201, 202), (196, 170), (210, 154), 8)
        + _quad_pts((210, 154), (228, 154), (233, 176), 8)[1:]
        + _quad_pts((233, 176), (228, 202), (201, 202), 8)[1:]
    )
    c.polygon(head, fill=rgb((126, 82, 46), 255), outline=rgb((30, 16, 10), 255), width=2.1)
    for (sx_, sy_) in [(208, 168), (222, 165), (226, 180), (214, 190), (204, 184)]:
        c.circle(sx_, sy_, 2.5, fill=rgb((192, 198, 204), 255), outline=rgb((38, 38, 44), 240), width=0.9)

    # Right sleeve + sculpted fist gripping cudgel
    c.polygon([(196, 320), (220, 320), (208, 276), (190, 282)], fill=rgb((28, 56, 36), 255), outline=rgb((8, 18, 12), 245), width=1.8)
    c.ellipse((186, 268, 206, 284), fill=rgb(mix(skin, side, 0.2), 255), outline=rgb(dark, 235), width=1.5)
    for fk in (0, 1, 2):
        c.line([(189, 272 + fk * 3.5), (201, 273 + fk * 3.5)], rgb(dark, 170), 1.0)

    # Left sleeved hand tipping upside-down leather coin pouch spilling coins inside arch shelf!
    pouch = _quad_pts((98, 284), (120, 282), (124, 304), 6) + _quad_pts((124, 304), (108, 314), (92, 304), 6)[1:] + [(98, 284)]
    c.polygon(pouch, fill=rgb((146, 104, 62), 255), outline=rgb((46, 26, 14), 250), width=1.8)
    c.line([(98, 286), (118, 284)], rgb(trim, 235), 2.0)
    for (cx_, cy_, cr) in [(100, 315, 4.8), (113, 316, 5.2), (125, 312, 4.5)]:
        _coin(c, cx_, cy_, cr)
    c.polygon([(80, 320), (98, 320), (102, 296), (86, 292)], fill=rgb((34, 64, 42), 255), outline=rgb((8, 18, 12), 245), width=1.8)
    c.ellipse((90, 284, 106, 298), fill=rgb(skin, 255), outline=rgb(dark, 235), width=1.4)


# ---- Q♣ · Queen's Command : the emerald sovereign --------------------------

def draw_queens_command(c):
    base, glow, trim = (6, 34, 26), (255, 196, 86), (255, 224, 146)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.24, seed=111)
    _glow(c, 14, lambda g: g.circle(150, 190, 64, fill=rgb((255, 188, 78), 135)))
    c.circle(150, 190, 58, outline=rgb((255, 228, 158), 125), width=1.5)
    for k in range(24):
        a = 2 * math.pi * k / 24
        r0, r1 = 61, 88 if k % 2 == 0 else 74
        c.line([(150 + r0 * math.cos(a), 190 + r0 * math.sin(a)), (150 + r1 * math.cos(a), 190 + r1 * math.sin(a))], rgb((255, 224, 142), 130 if k % 3 else 185), 1.4 if k % 3 else 2.0)

    # Hanging crimson royal banners inside the upper arch shoulders
    for sgn in (-1, 1):
        x0 = 150 + sgn * 56
        c.polygon([(x0, 114), (x0 + sgn * 16, 118), (x0 + sgn * 16, 160), (x0 + sgn * 8, 151), (x0, 160)], fill=rgb((148, 28, 38), 232), outline=rgb((255, 212, 128), 205), width=1.3)
        _star(c, x0 + sgn * 8, 136, 4.0, rgb((255, 228, 160), 240))

    skin, side, dark = (238, 206, 170), (188, 140, 104), (68, 40, 28)
    hair = (38, 24, 24)
    # 1. Sleek dark royal chignon updo + gold hairpins (behind crown)
    c.circle(150, 144, 18, fill=rgb(hair, 255), outline=rgb((12, 8, 8), 240), width=1.6)
    c.ellipse((121, 152, 179, 190), fill=rgb(hair, 255), outline=rgb((12, 8, 8), 245), width=1.7)
    for sx in (-1, 1):
        c.line([(150 + sx * 28, 154), (150 + sx * 18, 170)], rgb((250, 212, 122), 240), 2.1)
        c.circle(150 + sx * 29, 153, 3.0, fill=rgb((255, 238, 192), 255), outline=rgb((92, 58, 22), 235), width=0.9)

    # 2. Flared Medici collar + properly proportioned neck with golden torc + emerald gown
    for sx in (-1, 1):
        c.polygon([(150 + sx * 26, 248), (150 + sx * 50, 216), (150 + sx * 16, 234)], fill=rgb((20, 86, 60), 255), outline=rgb(trim, 235), width=1.7)
    draw_neck_and_ears(c, 150, 196, 24.5, 31.5, skin, dark=dark, neck_w=0.39, neck_bot=256, ears=True)
    # Golden torc resting naturally at collarbone
    c.line(_quad_pts((138, 236), (150, 243), (162, 236), 10), rgb((248, 206, 108), 250), 2.2)
    c.circle(150, 242.5, 3.0, fill=rgb((198, 40, 54), 255), outline=rgb((74, 16, 22), 240), width=0.9)

    gown_body = _queen_gown(c, (10, 66, 48), (24, 104, 72), trim, outline_col=(4, 18, 14), y_collar=244, y_bot=320)
    # Royal crimson diagonal sash clipped cleanly to gown
    clip_to_poly(
        c, gown_body,
        lambda sc: sc.polygon([(98, 282), (186, 256), (190, 270), (102, 296)], fill=rgb((154, 28, 38), 240), outline=rgb(trim, 205), width=1.3),
    )

    # 3. Commanding face + aligned piercing amber eyes + crimson sculpted lips
    shade_face(c, 150, 196, 24.5, 31.5, base=skin, side=side, dark=dark, jaw=0.74, blush=0.14)
    draw_aligned_eyes(
        c, 150, 193.5, 10.6, 6.2, 3.4,
        iris=(118, 72, 28), lid=(32, 18, 16),
        brow_col=(32, 18, 16), brow_style="stern", brow_w=2.2,
        gaze=(0.0, 0.0), kohl=True,
    )
    draw_sculpted_nose_and_mouth(c, 150, 193.5, 206.0, 215.5, skin, dark=dark, lip_col=(158, 26, 40), scale=0.94)

    for sx in (-1, 1):
        c.circle(150 + sx * 24.5, 208, 2.7, fill=rgb((255, 232, 168), 255), outline=rgb((96, 62, 22), 230), width=0.9)
        diamond(c, 150 + sx * 24.5, 216.5, 4.2, rgb((40, 178, 120), 255), rgb((8, 44, 30), 245))

    # 4. Sleek parted updo bangs + curved tall golden crown
    _flowing_hair_front(c, 150, 168, 25.0, hair, (12, 8, 8), long_locks=False)
    draw_curved_crown(
        c, 150, 169, 28.5,
        peaks=[(112, 120), (130, 141), (140, 104), (150, 127), (160, 104), (170, 141), (188, 120)],
        fill_col=(244, 198, 94),
        band_col=(252, 220, 136),
        outline_col=(82, 50, 16),
        gems=[(-16, (196, 42, 56), "circle", 3.2), (0, (44, 196, 132), "diamond", 5.4), (16, (196, 42, 56), "circle", 3.2)],
    )

    # 5. Sealed royal edict scroll in left hand + ruby-flame scepter in right hand
    # Edict scroll (clean parchment cylinder with wax seal, inside arch baseline!)
    c.polygon([(94, 280), (114, 273), (125, 312), (105, 318)], fill=rgb((244, 228, 196), 255), outline=rgb((92, 66, 36), 250), width=1.6)
    c.ellipse((93, 272, 114, 282), fill=rgb((224, 202, 162), 255), outline=rgb((92, 66, 36), 245), width=1.3)
    for k in range(3):
        c.line([(101 + k * 2, 288 + k * 6), (115 + k * 2, 284 + k * 6)], rgb((114, 82, 48), 165), 1.1)
    c.circle(111, 300, 5.2, fill=rgb((188, 32, 44), 255), outline=rgb((74, 12, 20), 250), width=1.1)
    _star(c, 111, 300, 3.6, rgb((255, 224, 144), 255))

    # Ruby-flame scepter on right
    c.line([(192, 319), (204, 232)], rgb((84, 52, 22), 255), 4.0)
    c.line([(192, 319), (204, 232)], rgb((250, 210, 114), 255), 2.2)
    c.circle(205, 226, 6.5, fill=rgb((250, 210, 114), 255), outline=rgb((82, 50, 16), 245), width=1.5)
    _glow(c, 7, lambda g: g.circle(207, 206, 15, fill=rgb((255, 124, 48), 155)))
    c.polygon([(207, 191), (216, 207), (211, 219), (202, 219), (198, 207)], fill=rgb((218, 46, 42), 255), outline=rgb((255, 210, 108), 245), width=1.5)
    c.polygon([(207, 200), (212, 210), (207, 218), (203, 210)], fill=rgb((255, 186, 74), 255))

    draw_sleeved_hands(c, 100, 304, 194, 298, skin, (10, 66, 48), trim, dark=dark, scale=0.92)


# ---- K♣ · King's Standard : the iron standard-bearer ------------------------

def draw_kings_standard(c):
    base, glow, trim = (18, 26, 32), (255, 172, 74), (232, 212, 174)
    _court_arch(c, base, glow, trim=trim, inner_mix=0.20, seed=121)
    _glow(c, 12, lambda g: g.circle(150, 190, 62, fill=rgb((255, 166, 68), 120)))
    for k in range(16):
        a = math.pi + math.pi * k / 15
        c.line([(150, 232), (150 + 84 * math.cos(a), 232 + 96 * math.sin(a))], rgb((255, 182, 86), 95), 1.6)
    c.circle(150, 192, 56, outline=rgb((255, 208, 132), 88), width=1.2)

    # Crossed steel-tipped spears behind shoulders
    for sgn in (-1, 1):
        c.line([(150 - sgn * 54, 116), (150 + sgn * 44, 250)], rgb((86, 66, 42), 235), 3.8)
        c.polygon([(150 - sgn * 54, 116), (150 - sgn * 63, 108), (150 - sgn * 49, 96), (150 - sgn * 43, 113)], fill=rgb((198, 210, 220), 250), outline=rgb((34, 44, 54), 250), width=1.3)
        c.polygon([(150 - sgn * 54, 120), (150 - sgn * 43, 114), (150 - sgn * 45, 130)], fill=rgb((154, 30, 40), 240))

    skin, side, dark = (216, 182, 146), (162, 122, 88), (62, 38, 26)
    # 1. Iron-grey hair + neck + crimson war-cloak + steel breastplate, tabard & pauldrons
    for sx in (-1, 1):
        c.polygon([(150 + sx * 23, 172), (150 + sx * 36, 188), (150 + sx * 35, 224), (150 + sx * 24, 216)], fill=rgb((132, 128, 122), 255), outline=rgb((54, 50, 46), 230), width=1.4)
    draw_neck_and_ears(c, 150, 195, 27.0, 32.5, skin, dark=dark, neck_bot=254, ears=True)

    # Flowing crimson cape behind steel pauldrons
    c.polygon([(104, 256), (78, 276), (72, 320), (228, 320), (222, 276), (196, 256)], fill=rgb((136, 26, 36), 255), outline=rgb((42, 10, 14), 250), width=1.9)
    # Steel breastplate & riveted gorget
    plate = [(84, 320), (92, 272), (118, 248), (150, 244), (182, 248), (208, 272), (216, 320)]
    c.polygon(plate, fill=rgb((76, 90, 104), 255), outline=rgb((18, 24, 30), 255), width=2.2)
    for (x0, y0, x1, y1) in [(104, 286, 120, 268), (196, 286, 180, 268)]:
        c.line([(x0, y0), (x1, y1)], rgb((160, 176, 190), 175), 1.9)
    # Emerald heraldic tabard + gold Club crest
    c.polygon([(126, 252), (150, 308), (174, 252)], fill=rgb((22, 74, 48), 255), outline=rgb(trim, 235), width=1.8)
    _club(c, 150, 284, 23, rgb((246, 206, 108), 255), rgb((88, 54, 18), 245), width=1.0)
    # Layered steel pauldrons
    for sx in (-1, 1):
        px = 150 + sx * 52
        c.ellipse((px - 20, 252, px + 20, 288), fill=rgb((92, 108, 122), 255), outline=rgb((18, 24, 30), 255), width=2.1)
        c.ellipse((px - 14, 257, px + 14, 281), fill=rgb((122, 138, 154), 255), outline=rgb((246, 208, 118), 225), width=1.5)
        for k in (-1, 0, 1):
            c.circle(px + k * 7, 269, 1.9, fill=rgb((244, 208, 124), 255))

    # 2. Weathered warrior-king face + aligned steely eyes + braided iron-grey beard
    shade_face(c, 150, 195, 27.0, 32.5, base=skin, side=side, dark=dark, jaw=0.84, blush=0.06)
    draw_aligned_eyes(
        c, 150, 193.0, 11.4, 6.2, 3.3,
        iris=(76, 108, 128), lid=(36, 24, 20),
        brow_col=(204, 198, 186), brow_style="stern", brow_w=2.7,
        gaze=(0.0, 0.0),
    )
    draw_sculpted_nose_and_mouth(c, 150, 193.0, 205.5, 214.0, skin, dark=dark, expr="none", scale=0.98)
    _royal_beard(
        c, 150, 204, 272, 26.5,
        fill_col=(198, 196, 188), shade_col=(136, 132, 124),
        stache_col=(216, 214, 204), outline_col=(78, 74, 68),
        smile_col=(92, 48, 38), rings=[(-9, 44), (9, 44)],
    )

    # 3. Curved steel-and-gold war crown with golden club crest (clean & regal, no nose-icicle!)
    draw_curved_crown(
        c, 150, 169, 29.5,
        peaks=[(109, 122), (129, 141), (140, 106), (150, 127), (160, 106), (171, 141), (191, 122)],
        fill_col=(118, 134, 148),
        band_col=(156, 172, 186),
        outline_col=(38, 48, 60),
        gems=[(-17, (58, 172, 114), "diamond", 3.8), (0, (248, 208, 108), "club", 5.8), (17, (58, 172, 114), "diamond", 3.8)],
    )
    c.line(_quad_pts((120, 165.5), (150, 159.5), (180, 165.5), 12), rgb((248, 210, 118), 235), 1.6)

    # 4. Round iron-and-emerald buckler shield at lower-left
    c.circle(100, 298, 21, fill=rgb((58, 74, 86), 255), outline=rgb((18, 24, 30), 255), width=2.2)
    c.circle(100, 298, 17.5, fill=rgb((22, 74, 48), 255), outline=rgb((246, 206, 110), 250), width=2.0)
    _club(c, 100, 298, 22, rgb((246, 206, 110), 255), rgb((84, 52, 18), 240), width=1.0)
    for k in range(8):
        a = 2 * math.pi * k / 8
        c.circle(100 + 19.2 * math.cos(a), 298 + 19.2 * math.sin(a), 1.4, fill=rgb((236, 222, 188), 255))

    # 5. Great war standard pole + crimson-and-gold banner on right (NO stray floating yellow ball!)
    flag = [(222, 116), (236, 130), (234, 166), (226, 158), (218, 168), (186, 158), (178, 140), (194, 124)]
    c.polygon(flag, fill=rgb((154, 28, 38), 255), outline=rgb((44, 10, 14), 255), width=2.0)
    c.line([(221, 118), (190, 141), (218, 164)], rgb((246, 206, 108), 235), 2.6)
    _club(c, 207, 142, 24, rgb((248, 212, 120), 255), rgb((86, 54, 18), 250), width=1.0)

    c.line([(208, 320), (224, 104)], rgb((54, 36, 20), 255), 4.6)
    c.line([(208, 320), (224, 104)], rgb((208, 164, 90), 255), 2.6)
    # Clean spearhead finial seated directly on top of the pole at (224, 104)
    c.polygon([(225, 88), (232, 103), (224, 110), (217, 102)], fill=rgb((248, 214, 128), 255), outline=rgb((80, 50, 18), 250), width=1.5)

    # Articulated steel gauntlet gripping the banner pole
    c.polygon([(198, 320), (220, 320), (222, 282), (202, 284)], fill=rgb((78, 94, 108), 255), outline=rgb((18, 24, 30), 250), width=1.9)
    c.ellipse((200, 266, 222, 284), fill=rgb((128, 144, 158), 255), outline=rgb((18, 24, 30), 250), width=1.9)
    for k in range(3):
        c.line([(205 + k * 4.5, 270), (205 + k * 4.5, 280)], rgb((54, 68, 80), 235), 1.4)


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
    """Master Veleho arcane jester — crimson pyromancer (0) & cerulean astromancer (1)."""
    accent1, accent2 = ((222, 72, 48), (242, 198, 98)) if variant == 0 else ((64, 172, 228), (242, 198, 98))
    _glow(c, 22, lambda g: g.circle(150, 206, 94, fill=rgb(accent1, 82)))
    cx, cy = 150, 204
    for r, w, a in [(94, 1.6, 132), (86, 0.9, 100), (62, 1.2, 108)]:
        c.circle(cx, cy, r, outline=rgb(accent2, a), width=w)
    for i in range(24):
        ang = 2 * math.pi * i / 24
        r0, r1 = 94, 103 if i % 2 == 0 else 99
        c.line([(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))], rgb(accent2, 175), 1.15)
    # Keep stars strictly clear of the left 'J O K E R' column (x > 54)!
    rng = random.Random(51 + variant)
    for _ in range(24):
        ang = rng.uniform(0, 2 * math.pi)
        r = rng.uniform(82, 114)
        x, y = cx + r * math.cos(ang), cy + 4 + r * 0.88 * math.sin(ang)
        if 56 < x < 248 and 64 < y < 342:
            c.polygon(four_point_star(x, y, rng.uniform(2.0, 4.0)), fill=rgb(accent2, rng.randint(120, 225)))

    face_base = (242, 228, 212) if variant == 0 else (222, 232, 244)
    face_side = (176, 146, 136) if variant == 0 else (150, 166, 194)
    dark = (44, 26, 34) if variant == 0 else (28, 36, 58)
    robe = (78, 24, 56) if variant == 0 else (20, 50, 92)

    # 1. Properly connected neck & ears FIRST (zero decapitation!)
    draw_neck_and_ears(c, 150, 198, 25.5, 31.0, face_base, dark=dark, neck_bot=256, ears=True)

    # 2. Flared arcane collar wings + harlequin robe + pleated golden ruff at neck base
    for sx in (-1, 1):
        c.polygon([(150 + sx * 28, 252), (150 + sx * 56, 224), (150 + sx * 18, 242)], fill=rgb(accent1, 255), outline=rgb((22, 14, 24), 255), width=1.9)
    _harlequin_torso(c, mix(robe, (16, 12, 24), 0.25), mix(accent1, robe, 0.35), mix(accent2, robe, 0.55), (16, 10, 22), y_collar=244, y_bot=328)
    _ruff_collar(c, 150, 245, mix(accent2, (252, 242, 214), 0.4), (54, 34, 20), n=9, half_span=46)

    # 3. Smoothly shaded porcelain harlequin face + painted eye-diamonds + aligned gleaming eyes!
    shade_face(c, 150, 198, 25.5, 31.0, base=face_base, side=face_side, dark=dark, jaw=0.76, blush=0.10)
    for sx in (-1, 1):
        ex = 150 + sx * 11.2
        c.polygon([(ex, 184), (ex + 7.5, 195), (ex, 206), (ex - 7.5, 195)], fill=rgb(accent1, 175))

    draw_aligned_eyes(
        c, 150, 195.0, 11.2, 6.0, 3.4,
        iris=accent1, sclera=(252, 248, 238), lid=(26, 16, 26),
        brow_col=dark, brow_style="arched", brow_w=1.9,
        gaze=(0.0, 0.0), kohl=True, glow=accent1,
    )
    draw_sculpted_nose_and_mouth(c, 150, 195.0, 207.0, 216.0, face_base, dark=dark, lip_col=(154, 28, 44) if variant == 0 else (56, 112, 168), scale=0.95)
    # Mischievous harlequin smile dimples at mouth corners
    for sx in (-1, 1):
        c.line([(150 + sx * 7.8, 215.8), (150 + sx * 11.2, 213.2)], rgb(dark, 215), 1.4)

    # 4. Curved 3-pointed jester crown with stripes & gleaming golden bells
    hat_main = mix(accent1, (120, 20, 34), 0.16) if variant == 0 else mix(accent1, (24, 62, 126), 0.22)
    hat_side = mix(robe, accent1, 0.38)
    _jester_hat(
        c, 150, 175, 28.0,
        left_col=hat_side, mid_col=hat_main, right_col=hat_side,
        band_col=accent2, outline_col=(22, 14, 24),
        tip_kind="bell", tip_col=mix(accent2, (255, 248, 218), 0.25), stripe_col=accent2,
    )
    diamond(c, 150, 170.5, 4.4, rgb(accent1, 255), rgb((38, 22, 14), 245))

    # 5. Levitating arcane orb & flame/starlight cupped by harlequin-sleeved hands
    ox, oy = 150, 298
    _orb(c, ox, oy, 15.5, mix(accent1, (255, 240, 188), 0.45), mix(accent1, (24, 18, 36), 0.35), glow=accent1, glow_r=30)
    c.circle(ox, oy, 15.5, outline=rgb(accent2, 248), width=2.0)
    _star(c, ox, oy, 8.0, rgb((255, 248, 222), 235))
    draw_sleeved_hands(c, 128, 306, 172, 306, face_base, robe, accent2, dark=dark, scale=0.95)


def draw_ace(c, suit_key):
    col = SUIT_COLORS[suit_key]
    cx, cy = 150, 214
    # Soft layered amber/crimson radial glow
    g = Canvas(c.w, c.h)
    g.circle(cx, cy, 98, fill=(214, 68, 34, 64))
    g.circle(cx, cy, 72, fill=(255, 148, 46, 98))
    g.circle(cx, cy, 42, fill=(255, 224, 124, 92))
    c.paste(g.blur(18))

    # 12 stylized vector flame petals radiating behind the astrolabe rings
    for i in range(12):
        ang = -math.pi / 2 + 2 * math.pi * i / 12
        is_major = (i % 2 == 0)
        r_base = 52
        r_mid = 88 if is_major else 74
        r_tip = 112 if is_major else 94
        spread = 0.24 if is_major else 0.17
        ca, sa = math.cos(ang), math.sin(ang)
        pl = (cx + r_mid * math.cos(ang - spread), cy + r_mid * math.sin(ang - spread))
        pr = (cx + r_mid * math.cos(ang + spread), cy + r_mid * math.sin(ang + spread))
        pb = (cx + r_base * ca, cy + r_base * sa)
        pt = (cx + r_tip * ca, cy + r_tip * sa)
        outer_col = (196, 52, 30) if is_major else (228, 108, 36)
        inner_col = (250, 182, 68) if is_major else (244, 152, 56)
        c.polygon([pb, pl, pt, pr], fill=rgb(outer_col, 148 if is_major else 120), outline=rgb((128, 34, 22), 110), width=1.1)
        im = r_mid * 0.90
        it = r_tip * 0.85
        sp2 = spread * 0.56
        c.polygon(
            [
                pb,
                (cx + im * math.cos(ang - sp2), cy + im * math.sin(ang - sp2)),
                (cx + it * ca, cy + it * sa),
                (cx + im * math.cos(ang + sp2), cy + im * math.sin(ang + sp2)),
            ],
            fill=rgb(inner_col, 165),
        )

    # Crisp astrolabe rings and {8/3} star geometry
    ink = (92, 56, 26)
    for r, w, a in [(92, 1.9, 145), (83, 0.95, 110), (68, 1.25, 120), (42, 1.0, 95)]:
        c.circle(cx, cy, r, outline=rgb(ink, a), width=w)
    for k in range(2):
        pts = [(cx + 88 * math.cos(-math.pi / 2 + 2 * math.pi * i * 3 / 8 + k * math.pi / 8), cy + 88 * math.sin(-math.pi / 2 + 2 * math.pi * i * 3 / 8 + k * math.pi / 8)) for i in range(8)]
        c.polygon(pts, outline=rgb(INK_SOFT, 95), width=1.1)
    for i in range(24):
        ang = 2 * math.pi * i / 24
        r0, r1 = 92, 100 if i % 2 == 0 else 96
        c.line([(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))], rgb(ink, 145), 1.1)

    # Soft blurred drop shadow + bold beveled suit emblem centered on top
    _glow(c, 4.0, lambda g: draw_suit(g, suit_key, cx + 2.8, cy + 3.8, 112, rgb((28, 14, 10), 125)))
    draw_suit(c, suit_key, cx, cy, 112, rgb(col, 255), outline=rgb(GOLD_LIGHT, 235), hi=rgb((255, 248, 224), 125))


def draw_joker_card(c, variant):
    # specialised dark background with stars and corner accents
    W, H = 300, 420
    accent1, accent2 = ((222, 76, 50), (244, 206, 112)) if variant == 0 else ((68, 172, 224), (244, 206, 112))
    # outer frame
    c.rect((7, 7, W - 7, H - 7), outline=rgb((222, 184, 108), 240), width=2.6, radius=12)
    c.rect((14, 14, W - 14, H - 14), outline=rgb(accent1, 205), width=1.3, radius=8)
    c.rect((20, 20, W - 20, H - 20), outline=rgb(accent2, 110), width=0.8, radius=6)
    # corner stars + top-left J index (omits bottom-right J/sparkle so it never collides with the ribbon)
    c.polygon(four_point_star(W - 34, 34, 8, 0.3), fill=rgb(accent2, 220))
    f_j = font("Cinzel.ttf", 22, 900)
    c.text((34, 38), "J", f_j, rgb((244, 222, 166)), anchor="mm")
    draw_sparkle(c, 34, 62, 3.6, rgb(accent2, 210))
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
        c.img = Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), "RGBA")
        c.d = ImageDraw.Draw(c.img, "RGBA")
        # stars in background (keep left 'J O K E R' strip clean!)
        rng = random.Random(120 + variant)
        for _ in range(55):
            x, y = rng.uniform(26, W - 26), rng.uniform(26, H - 26)
            if x < 50 and 86 < y < 220:
                continue
            c.circle(x, y, rng.uniform(0.6, 1.5), fill=rgb(GOLD_LIGHT, rng.randint(50, 145)))
        draw_joker_card(c, variant)
        finish_card(c, W, H, path)
        return
    suit_idx, rank_idx = card_id // 13, card_id % 13
    suit_key = SUITS[suit_idx]
    rank_glyph, _ = RANK_INFO[rank_idx]
    dark = False
    special_dark = (suit_key == "spades" and rank_idx == 11)  # Cursed Queen
    if special_dark:
        c, _, _ = court_canvas((64, 22, 44))
        dark = True
        accent = (218, 180, 96)
        card_common_frame(c, W, H, suit_key, dark=dark, accent=accent)
        g = Canvas(W, H)
        g.circle(150, 212, 105, fill=rgb((186, 48, 76), 34))
        c.paste(g.blur(26))
        draw_rank_index(c, rank_glyph, suit_key, dark=dark)
        draw_cursed_queen(c)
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
# PORTRAITS (Four 256x256 Wizard Medallion Tokens)
# ----------------------------------------------------------------------------
def make_portrait(pid, path):
    OUT_SIZE = 256
    W = H = 180
    c = Canvas(W, H)
    cx, cy = W / 2.0, H / 2.0
    mask = Image.new("L", (W * S, H * S), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, W * S - 1, H * S - 1), fill=255)

    specs = [
        dict(
            key="player",
            bg1=(96, 28, 26),
            bg2=(20, 10, 18),
            accent=(242, 194, 98),
            robe=(136, 28, 34),
            trim=(236, 190, 90),
            skin=(234, 198, 162),
            side=(178, 132, 96),
            dark=(68, 40, 28),
            hair=(212, 206, 194),
            eyes=(118, 72, 34),
        ),
        dict(
            key="morvan",
            bg1=(18, 76, 66),
            bg2=(6, 20, 24),
            accent=(104, 226, 174),
            robe=(22, 82, 66),
            trim=(204, 172, 92),
            skin=(214, 178, 140),
            side=(154, 116, 84),
            dark=(52, 34, 24),
            hair=(46, 34, 26),
            eyes=(98, 232, 168),
        ),
        dict(
            key="selene",
            bg1=(28, 66, 118),
            bg2=(8, 16, 36),
            accent=(164, 218, 255),
            robe=(30, 72, 128),
            trim=(222, 234, 248),
            skin=(244, 220, 196),
            side=(188, 152, 134),
            dark=(62, 44, 46),
            hair=(224, 232, 244),
            eyes=(64, 152, 232),
        ),
        dict(
            key="azrael",
            bg1=(68, 28, 106),
            bg2=(12, 8, 24),
            accent=(202, 136, 255),
            robe=(44, 26, 72),
            trim=(156, 190, 234),
            skin=(192, 180, 204),
            side=(126, 112, 146),
            dark=(40, 28, 52),
            hair=(26, 20, 36),
            eyes=(208, 124, 255),
        ),
    ]
    sp = specs[pid]

    # Textured radial background gradient
    import numpy as np
    yy, xx = np.mgrid[0:H * S, 0:W * S].astype(np.float32)
    d = np.sqrt(((xx - cx * S) / (W * S * 0.55)) ** 2 + ((yy - cy * S) / (H * S * 0.55)) ** 2)
    t = np.clip(d, 0, 1)[..., None]
    arr = np.array(sp["bg1"], dtype=np.float32)[None, None, :] * (1 - t) + np.array(sp["bg2"], dtype=np.float32)[None, None, :] * t
    n = noise_layer(W * S, H * S, 400 + pid, scales=((1.2, 7), (4, 5)))
    arr = np.clip(arr + n[..., None] * 7, 0, 255).astype(np.uint8)
    c.img = Image.fromarray(arr, "RGB").convert("RGBA")
    c.d = ImageDraw.Draw(c.img, "RGBA")

    # Arcane astrolabe & octagram halo behind the character
    _glow(c, 16, lambda g: g.circle(cx, cy - 2, 68, fill=rgb(sp["accent"], 62)))
    for r, w, a in [(75, 1.5, 128), (67, 0.9, 98), (53, 1.0, 86)]:
        c.circle(cx, cy, r, outline=rgb(sp["accent"], a), width=w)
    for i in range(36):
        ang = 2 * math.pi * i / 36
        r0, r1 = 67, 75 if i % 3 == 0 else 71.5
        c.line([(cx + r0 * math.cos(ang), cy + r0 * math.sin(ang)), (cx + r1 * math.cos(ang), cy + r1 * math.sin(ang))], rgb(sp["accent"], 125), 1.05)
    pts_star = [(cx + 55 * math.cos(-math.pi / 2 + 2 * math.pi * i * 3 / 8), cy + 55 * math.sin(-math.pi / 2 + 2 * math.pi * i * 3 / 8)) for i in range(8)]
    c.polygon(pts_star, outline=rgb(sp["accent"], 82), width=1.05)

    rng = random.Random(500 + pid)
    for _ in range(14):
        x, y = rng.uniform(22, W - 22), rng.uniform(18, H - 30)
        if ((x - cx) ** 2 + (y - 82) ** 2) > 46 ** 2:
            c.circle(x, y, rng.uniform(0.7, 1.6), fill=rgb(sp["accent"], rng.randint(90, 190)))

    robe, trim, skin, side, dark, hair, accent = (
        sp["robe"], sp["trim"], sp["skin"], sp["side"], sp["dark"], sp["hair"], sp["accent"]
    )

    if pid == 0:
        # ---- PLAYER 0: Crimson Pyromancer (Wizard hat ON head, never behind!) ----
        hat_red = mix(robe, (164, 34, 38), 0.5)
        hat_dark = (58, 14, 18)
        hat_underside = (78, 22, 24)

        # 1. Back half of wide wizard hat brim (behind head and flowing silver hair)
        back_brim = (
            _quad_pts((33, 86), (52, 98), (90, 98), 10)
            + _quad_pts((90, 98), (128, 98), (147, 86), 10)[1:]
            + _quad_pts((147, 86), (126, 74), (90, 74), 10)[1:]
            + _quad_pts((90, 74), (54, 74), (33, 86), 10)[1:]
        )
        c.polygon(back_brim, fill=rgb(hat_underside, 255), outline=rgb((28, 12, 14), 255), width=2.0)
        c.line(_quad_pts((37, 86), (90, 95), (143, 86), 14), rgb(trim, 165), 1.3)

        # 2. Flowing silver-white wizard hair draping behind ears onto shoulders
        for sx in (-1, 1):
            hair_back = (
                [(cx + sx * 19, 76)]
                + _cubic_pts((cx + sx * 19, 76), (cx + sx * 33, 84), (cx + sx * 38, 110), (cx + sx * 34, 134), 12)[1:]
                + [(cx + sx * 22, 132), (cx + sx * 18, 102)]
            )
            c.polygon(hair_back, fill=rgb(mix(hair, (130, 122, 112), 0.18 if sx == 1 else 0.0), 255), outline=rgb((92, 84, 74), 225), width=1.5)
            c.line(_quad_pts((cx + sx * 25, 86), (cx + sx * 31, 106), (cx + sx * 28, 126), 8), rgb((148, 140, 128), 160), 1.2)

        # 3. Neck & ears, then crimson archmage mantle & gold-trimmed collar
        draw_neck_and_ears(c, 90, 92, 21.5, 26.5, skin, dark=dark, neck_bot=132, ears=True)
        mantle = (
            [(22, 180)]
            + _quad_pts((22, 180), (32, 134), (68, 124), 10)[1:]
            + [(90, 134), (112, 124)]
            + _quad_pts((112, 124), (148, 134), (158, 180), 10)[1:]
        )
        c.polygon(mantle, fill=rgb(mix(robe, (16, 10, 16), 0.22), 255), outline=rgb((20, 10, 14), 255), width=2.2)
        # Inner stole / V-collar
        c.polygon([(64, 125), (90, 168), (116, 125), (124, 182), (56, 182)], fill=rgb(mix(robe, accent, 0.16), 255), outline=rgb(trim, 225), width=1.9)
        for sx in (-1, 1):
            c.line([(cx + sx * 38, 158), (cx + sx * 22, 140)], rgb(trim, 195), 2.0)
            c.line([(cx + sx * 42, 168), (cx + sx * 25, 150)], rgb(trim, 120), 1.2)

        # 4. Sculpted face
        shade_face(c, 90, 92, 21.5, 26.5, base=skin, side=side, dark=dark, jaw=0.80, blush=0.10, brow_shadow=True)

        # 5. Wise aligned amber-brown eyes, sculpted nose, layered flowing beard & moustache
        draw_aligned_eyes(
            c, 90, 90.5, 8.6, 5.2, 3.0,
            iris=sp["eyes"], lid=(48, 30, 22),
            brow_col=(224, 218, 206), brow_style="kind", brow_w=2.7,
            gaze=(0.0, 0.0),
        )
        draw_sculpted_nose_and_mouth(c, 90, 90.5, 100.5, 107.0, skin, dark=dark, expr="none", scale=0.92)

        # Full layered wizard beard & curved handlebar moustache
        beard_pts = (
            [(68.5, 99)]
            + _quad_pts((68.5, 99), (78, 105), (90, 104), 6)[1:]
            + _quad_pts((90, 104), (102, 105), (111.5, 99), 6)[1:]
            + _cubic_pts((111.5, 99), (117, 118), (107, 144), (90, 163), 12)[1:]
            + _cubic_pts((90, 163), (73, 144), (63, 118), (68.5, 99), 12)[1:]
        )
        def _paint_beard(bc):
            bc.polygon(beard_pts, fill=rgb((224, 216, 202), 255))
            bsh = Canvas(W, H)
            bsh.ellipse((88, 102, 124, 164), fill=rgb((164, 152, 136), 115))
            bsh.ellipse((74, 104, 106, 118), fill=rgb((148, 136, 120), 85))
            bc.paste(bsh.blur(4.0))
        clip_to_poly(c, beard_pts, _paint_beard)
        c.line(beard_pts + [beard_pts[0]], rgb((96, 84, 72), 235), 1.7)
        for i in (-2, -1, 0, 1, 2):
            x_top = 90 + i * 5.8
            x_mid = 90 + i * 6.6
            x_bot = 90 + i * 3.4
            y_end = 154 - abs(i) * 5.5
            c.line(_quad_pts((x_top, 111), (x_mid, (111 + y_end) * 0.52), (x_bot, y_end), 8), rgb((152, 140, 124), 145), 1.15)
        for sx in (-1, 1):
            stache = (
                [(90, 103.5)]
                + _quad_pts((90, 103.5), (90 + sx * 10, 100.5), (90 + sx * 18, 107.5), 7)[1:]
                + _quad_pts((90 + sx * 18, 107.5), (90 + sx * 10, 111.5), (90, 107.8), 7)[1:]
            )
            c.polygon(stache, fill=rgb((238, 232, 218) if sx == -1 else (222, 214, 198), 255), outline=rgb((96, 84, 72), 215), width=1.2)

        # Side hair temples tucking up INTO the hat
        for sx in (-1, 1):
            c.polygon(
                [(cx + sx * 18, 76), (cx + sx * 23, 78), (cx + sx * 23, 98), (cx + sx * 19, 92)],
                fill=rgb(hair, 255), outline=rgb((96, 84, 72), 200), width=1.1,
            )

        # 6. FOREGROUND WIZARD HAT (cone + band + sweeping front brim OVER forehead!)
        hat_sh = Canvas(W, H)
        hat_sh.ellipse((62, 73, 118, 86), fill=rgb((24, 10, 12), 115))
        c.paste(hat_sh.blur(2.8))

        # Tall creased wizard cone curving gracefully to a tilted right tip
        cone_pts = (
            [(58, 75)]
            + _cubic_pts((58, 75), (60, 46), (72, 22), (96, 13), 12)[1:]
            + _quad_pts((96, 13), (114, 10), (125, 22), 8)[1:]
            + _quad_pts((125, 22), (111, 23), (105, 34), 7)[1:]
            + _quad_pts((105, 34), (112, 54), (122, 75), 8)[1:]
            + _quad_pts((122, 75), (90, 69), (58, 75), 8)[1:]
        )
        def _paint_cone(hc):
            hc.polygon(cone_pts, fill=rgb(hat_red, 255))
            csh = Canvas(W, H)
            csh.polygon([(90, 12), (130, 12), (128, 78), (94, 76)], fill=rgb(hat_dark, 115))
            csh.polygon([(62, 72), (76, 26), (86, 24), (74, 72)], fill=rgb((218, 78, 72), 85))
            hc.paste(csh.blur(3.6))
        clip_to_poly(c, cone_pts, _paint_cone)
        c.line(cone_pts[:-7], rgb((28, 10, 14), 255), 2.1)
        # Soft cloth crease fold in the cone
        c.line(_quad_pts((68, 52), (86, 45), (104, 51), 8), rgb(hat_dark, 165), 1.8)
        draw_sparkle(c, 77, 41, 3.2, rgb(GOLD_LIGHT, 230))
        draw_sparkle(c, 100, 26, 2.5, rgb(GOLD_LIGHT, 210))

        # Gold hatband & crimson gem buckle sitting above the brim
        band_pts = _quad_pts((57, 74), (90, 67.5), (123, 74), 12) + _quad_pts((122, 79), (90, 72.5), (58, 79), 12)
        c.polygon(band_pts, fill=rgb(trim, 255), outline=rgb((62, 36, 14), 245), width=1.5)

        # Sweeping front brim arching cleanly ACROSS the upper forehead!
        front_brim = (
            _cubic_pts((33, 86), (52, 71), (128, 71), (147, 86), 18)
            + _cubic_pts((147, 86), (124, 77), (56, 77), (33, 86), 18)[1:]
        )
        c.polygon(front_brim, fill=rgb(mix(hat_red, (190, 48, 46), 0.25), 255), outline=rgb((28, 10, 14), 255), width=2.0)
        c.line(_cubic_pts((38, 84.5), (58, 73.5), (122, 73.5), (142, 84.5), 16), rgb(trim, 210), 1.3)
        diamond(c, 90, 73.0, 4.8, rgb((210, 36, 44), 255), rgb(GOLD_LIGHT, 245))

    elif pid == 2:
        # ---- PLAYER 2: Selene, Sapphire Moon Sorceress ----
        # 1. Flowing silver hair behind shoulders
        for sx in (-1, 1):
            back_h = (
                [(cx + sx * 20, 62)]
                + _cubic_pts((cx + sx * 20, 62), (cx + sx * 44, 74), (cx + sx * 52, 124), (cx + sx * 46, 168), 14)[1:]
                + [(cx + sx * 24, 164), (cx + sx * 20, 96)]
            )
            c.polygon(back_h, fill=rgb(mix(hair, (132, 152, 184), 0.22 if sx == 1 else 0.06), 255), outline=rgb((54, 70, 98), 230), width=1.7)
            c.line(_cubic_pts((cx + sx * 30, 82), (cx + sx * 40, 108), (cx + sx * 42, 134), (cx + sx * 38, 156), 10), rgb((152, 172, 202), 165), 1.4)

        # 2. Graceful tapered neck & ears FIRST, then sapphire gown overlapping neck base!
        draw_neck_and_ears(c, 90, 90, 20.5, 26.5, skin, dark=dark, neck_w=0.38, neck_bot=138, ears=True)
        # Delicate lunar silver choker/necklace resting cleanly on the collarbone
        c.line(_quad_pts((79, 124), (90, 130), (101, 124), 10), rgb(trim, 235), 1.7)
        c.circle(90, 129.5, 3.4, fill=rgb((132, 198, 255), 255), outline=rgb((42, 68, 104), 240), width=1.0)

        # Moonlit sapphire gown with curved sweetheart/V collar
        gown = (
            [(24, 180)]
            + _quad_pts((24, 180), (36, 134), (73, 124), 10)[1:]
            + _quad_pts((73, 124), (90, 142), (107, 124), 10)[1:]
            + _quad_pts((107, 124), (144, 134), (156, 180), 10)[1:]
        )
        c.polygon(gown, fill=rgb(mix(robe, (10, 18, 38), 0.22), 255), outline=rgb((12, 20, 42), 255), width=2.1)
        c.polygon([(73, 124), (90, 162), (107, 124), (116, 182), (64, 182)], fill=rgb(mix(robe, accent, 0.22), 255), outline=rgb(trim, 225), width=1.8)
        c.line([(90, 162), (90, 182)], rgb(trim, 205), 1.7)
        for sx in (-1, 1):
            c.line([(cx + sx * 38, 158), (cx + sx * 22, 142)], rgb(trim, 185), 1.8)

        # 3. Serene moonlit face (softer brow shadow for silver hair)
        shade_face(c, 90, 90, 20.5, 26.5, base=skin, side=side, dark=dark, jaw=0.73, blush=0.18, brow_shadow=False)
        b_sh = Canvas(W, H)
        b_sh.ellipse((68, 62, 112, 76), fill=rgb((96, 84, 108), 55))
        c.paste(b_sh.blur(2.8))

        # 4. Aligned sapphire eyes with dark lashes, delicate nose & berry lips
        draw_aligned_eyes(
            c, 90, 88.5, 8.4, 5.2, 3.0,
            iris=sp["eyes"], lid=(30, 26, 40),
            brow_col=(116, 128, 150), brow_style="arched", brow_w=1.7,
            gaze=(0.0, 0.0), kohl=True,
        )
        draw_sculpted_nose_and_mouth(c, 90, 88.5, 98.5, 106.0, skin, dark=dark, lip_col=(158, 46, 68), scale=0.88)

        # Pearl-sapphire drop earrings
        for sx in (-1, 1):
            c.circle(cx + sx * 21.5, 99, 2.2, fill=rgb(trim, 255), outline=rgb((54, 76, 110), 220), width=0.9)
            c.circle(cx + sx * 21.5, 104.5, 2.8, fill=rgb((142, 204, 255), 250), outline=rgb((44, 68, 104), 230), width=1.0)

        # 5. Soft wavy silver locks framing temples UNDER the tiara
        front_hair = (
            _quad_pts((68, 72), (90, 60), (112, 72), 10)
            + _cubic_pts((112, 72), (118, 86), (118, 112), (112, 134), 10)[1:]
            + _cubic_pts((112, 134), (110, 108), (110, 84), (90, 72), 10)[1:]
            + _cubic_pts((90, 72), (70, 84), (70, 108), (68, 134), 10)[1:]
            + _cubic_pts((68, 134), (62, 112), (62, 86), (68, 72), 10)[1:]
        )
        c.polygon(front_hair, fill=rgb(hair, 255), outline=rgb((78, 96, 126), 225), width=1.4)

        # 6. Curved silver lunar tiara + TRUE cutout crescent finial (zero dark circle blotch!)
        draw_curved_crown(
            c, 90, 70.5, 22.5,
            peaks=[(64, 48), (77, 60), (90, 41), (103, 60), (116, 48)],
            fill_col=(222, 234, 248),
            band_col=(198, 216, 238),
            outline_col=(54, 72, 104),
            gems=[(-12, (164, 214, 255), "circle", 2.2), (0, (66, 148, 236), "diamond", 3.8), (12, (164, 214, 255), "circle", 2.2)],
            finials=False,
        )
        for px, py in ((64, 48), (116, 48)):
            c.circle(px, py, 2.4, fill=rgb((244, 250, 255), 255), outline=rgb((54, 72, 104), 235), width=0.9)
        cres = crescent_points(90, 29, 11.5, 9.4, 4.8, -2.6)
        _glow(c, 5, lambda g: g.polygon(cres, fill=rgb((168, 220, 255), 140)))
        c.polygon(cres, fill=rgb((238, 246, 255), 255), outline=rgb((58, 78, 112), 240), width=1.4)

    else:
        # ---- PLAYER 1 (Morvan) & PLAYER 3 (Azrael): Draped Arcane Cowl Hoods ----
        hood_main = mix(robe, sp["bg1"], 0.18)
        hood_deep = mix(sp["bg2"], (4, 4, 10), 0.55)
        hood_shadow = mix(robe, (8, 8, 16), 0.48)

        # 1. Outer draped hood cloak flowing naturally from pointed apex onto shoulders
        outer_hood = (
            [(40, 140)]
            + _cubic_pts((40, 140), (42, 92), (54, 46), (90, 20), 14)[1:]
            + _cubic_pts((90, 20), (126, 46), (138, 92), (140, 140), 14)[1:]
            + [(90, 152)]
        )
        c.polygon(outer_hood, fill=rgb(hood_main, 255), outline=rgb((12, 10, 18), 255), width=2.2)

        # 2. Deep shadowy hood interior behind head & neck
        cavity = (
            _cubic_pts((90, 48), (118, 54), (120, 112), (104, 134), 12)
            + [(76, 134)]
            + _cubic_pts((76, 134), (60, 112), (62, 54), (90, 48), 12)[1:]
        )
        c.polygon(cavity, fill=rgb(hood_deep, 255))

        # 3. Neck & Robe shoulders/mantle
        draw_neck_and_ears(c, 90, 91, 20.5, 26.0, skin, dark=dark, neck_w=0.42, neck_bot=136, ears=False)
        mantle = (
            [(20, 180)]
            + _quad_pts((20, 180), (32, 132), (68, 124), 10)[1:]
            + [(90, 138), (112, 124)]
            + _quad_pts((112, 124), (148, 132), (160, 180), 10)[1:]
        )
        c.polygon(mantle, fill=rgb(mix(robe, (12, 10, 18), 0.24), 255), outline=rgb((12, 10, 18), 255), width=2.2)
        c.polygon([(66, 126), (90, 166), (114, 126), (122, 182), (58, 182)], fill=rgb(mix(robe, accent, 0.16), 255), outline=rgb(trim, 215), width=1.9)
        c.line([(90, 166), (90, 182)], rgb(trim, 195), 1.8)
        for sx in (-1, 1):
            c.line([(cx + sx * 38, 158), (cx + sx * 22, 142)], rgb(trim, 190), 2.0)
            c.line([(cx + sx * 42, 168), (cx + sx * 25, 152)], rgb(trim, 110), 1.2)

        # 4. Sculpted face inside hood
        jaw_taper = 0.78 if pid == 1 else 0.68
        shade_face(c, 90, 91, 20.5, 26.0, base=skin, side=side, dark=dark, jaw=jaw_taper, blush=0.0, brow_shadow=True)

        # Hair temples visible inside the cowl
        for sx in (-1, 1):
            c.polygon(
                [(cx + sx * 17, 68), (cx + sx * 22, 74), (cx + sx * 22, 98), (cx + sx * 18, 90)],
                fill=rgb(hair, 255),
            )

        # 5. Aligned luminous arcane eyes & facial features
        eye_sclera = mix(sp["eyes"], (18, 26, 24), 0.62)
        draw_aligned_eyes(
            c, 90, 89.5, 8.3, 5.2, 2.9,
            iris=sp["eyes"], sclera=eye_sclera, lid=(22, 16, 24),
            brow_col=hair, brow_style="stern", brow_w=2.3,
            gaze=(0.0, 0.0), glow=sp["eyes"],
        )
        if pid == 1:
            # Morvan: sculpted nose, groomed dark woodland beard & moustache, clasp BELOW beard
            draw_sculpted_nose_and_mouth(c, 90, 89.5, 99.5, 106.0, skin, dark=dark, expr="none", scale=0.90)
            m_beard = (
                [(70, 99)]
                + _quad_pts((70, 99), (80, 104), (90, 103.5), 6)[1:]
                + _quad_pts((90, 103.5), (100, 104), (110, 99), 6)[1:]
                + _cubic_pts((110, 99), (113, 118), (104, 136), (90, 148), 10)[1:]
                + _cubic_pts((90, 148), (76, 136), (67, 118), (70, 99), 10)[1:]
            )
            c.polygon(m_beard, fill=rgb((42, 32, 24), 255), outline=rgb((18, 12, 10), 245), width=1.7)
            for i in (-2, -1, 0, 1, 2):
                c.line(_quad_pts((90 + i * 5.2, 110), (90 + i * 5.6, 124), (90 + i * 3.0, 141 - abs(i) * 4.5), 7), rgb((86, 68, 50), 150), 1.1)
            for sx in (-1, 1):
                st = [(90, 103.5), (90 + sx * 10, 100.5), (90 + sx * 16, 107), (90 + sx * 8, 109.5), (90, 107.5)]
                c.polygon(st, fill=rgb((54, 42, 32), 255), outline=rgb((20, 14, 12), 210), width=1.0)
            # Emerald clasp positioned cleanly at chest V-junction below the beard tip!
            _glow(c, 4, lambda g: g.circle(90, 156, 7.5, fill=rgb(sp["eyes"], 150)))
            diamond(c, 90, 156, 5.2, rgb(sp["eyes"], 255), rgb(trim, 245))
        else:
            # Azrael: gaunt cheekbones, subtle violet runic cheek marks, stern dark mouth & sculpted van-dyke goatee
            for sx in (-1, 1):
                c.line(_quad_pts((cx + sx * 15.5, 95), (cx + sx * 12.5, 104), (cx + sx * 9.5, 110), 6), rgb(mix(side, dark, 0.45), 145), 1.2)
                c.line([(cx + sx * 14, 83), (cx + sx * 16.5, 91), (cx + sx * 14.5, 97)], rgb(sp["eyes"], 130), 1.0)
            draw_sculpted_nose_and_mouth(c, 90, 89.5, 99.5, 106.5, skin, dark=dark, expr="stern", scale=0.88)
            # Thin moustache & pointed goatee attached properly to chin
            for sx in (-1, 1):
                c.polygon([(90, 103.8), (90 + sx * 8, 104.2), (90 + sx * 12, 108.5), (90 + sx * 7, 108.8)], fill=rgb(hair, 255))
            goatee = (
                [(82.5, 110)]
                + _quad_pts((82.5, 110), (90, 112), (97.5, 110), 6)[1:]
                + _quad_pts((97.5, 110), (95, 122), (90, 130), 6)[1:]
                + _quad_pts((90, 130), (85, 122), (82.5, 110), 6)[1:]
            )
            c.polygon(goatee, fill=rgb(hair, 255), outline=rgb((12, 8, 18), 240), width=1.4)
            # Amethyst brooch resting cleanly on his robe clasp below neck!
            _glow(c, 4, lambda g: g.circle(90, 142, 7.5, fill=rgb(sp["eyes"], 155)))
            diamond(c, 90, 142, 5.2, rgb(sp["eyes"], 255), rgb(trim, 245))

        # 6. Foreground draped cowl fold wrapping smoothly lower over the brow and down into collar lapels!
        cowl_sh = Canvas(W, H)
        cowl_sh.ellipse((66, 68, 114, 83), fill=rgb((6, 4, 10), 135))
        c.paste(cowl_sh.blur(2.8))

        cowl_fold = (
            [(52, 132)]
            + _cubic_pts((52, 132), (48, 96), (56, 52), (90, 32), 14)[1:]
            + _cubic_pts((90, 32), (124, 52), (132, 96), (128, 132), 14)[1:]
            + [(112, 126)]
            + _cubic_pts((112, 126), (118, 96), (112, 74), (90, 69), 12)[1:]
            + _cubic_pts((90, 69), (68, 74), (62, 96), (68, 126), 12)[1:]
        )
        c.polygon(cowl_fold, fill=rgb(mix(hood_main, hood_shadow, 0.22), 255), outline=rgb((12, 10, 18), 240), width=1.6)
        # Inner gold/silver rune-stitched hood trim curve
        inner_edge = (
            _cubic_pts((68, 126), (62, 96), (68, 74), (90, 69), 12)
            + _cubic_pts((90, 69), (112, 74), (118, 96), (112, 126), 12)[1:]
        )
        c.line(inner_edge, rgb(trim, 225), 1.8)
        outer_seam = (
            _cubic_pts((56, 120), (54, 88), (62, 54), (90, 36), 12)
            + _cubic_pts((90, 36), (118, 54), (126, 88), (124, 120), 12)[1:]
        )
        c.line(outer_seam, rgb(trim, 145), 1.3)

    # Polished bevelled medallion bezel: dark outer edge, gold ring, inner hairline, 16 studs
    c.circle(cx, cy, 88.2, outline=rgb((8, 12, 22), 255), width=5.6)
    c.circle(cx, cy, 85.4, outline=rgb(GOLD, 255), width=3.0)
    c.circle(cx, cy, 82.0, outline=rgb(GOLD_LIGHT, 175), width=1.0)
    c.circle(cx, cy, 79.8, outline=rgb(GOLD_DARK, 195), width=1.0)
    for i in range(16):
        ang = 2 * math.pi * i / 16
        r_stud = 2.1 if i % 4 == 0 else 1.4
        c.circle(cx + 85.4 * math.cos(ang), cy + 85.4 * math.sin(ang), r_stud, fill=rgb(GOLD_LIGHT if i % 2 == 0 else GOLD_DARK, 240))

    c.img.putalpha(mask)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    c.finish(OUT_SIZE, OUT_SIZE).save(path, "PNG", optimize=True)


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
