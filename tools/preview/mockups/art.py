#!/usr/bin/env python3
"""Original artwork for the direction mockups: isometric voxel scenes, icon tiles, a blocky player.
Writes tools/preview/.cache/mock/*.png. Corners and scrims are baked in: Slint's software renderer clips neither
children nor gradients to a border radius. Needs Pillow."""
import os, random, re, math
from PIL import Image, ImageDraw, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", ".cache", "mock")
ROOT = os.path.join(HERE, "..", "..", "..")


def rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def mix(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def vgrad(w, h, stops):
    col = Image.new("RGB", (1, h))
    for y in range(h):
        t = y / max(1, h - 1)
        for (p0, c0), (p1, c1) in zip(stops, stops[1:]):
            if p0 <= t <= p1:
                col.putpixel((0, y), mix(rgb(c0), rgb(c1), (t - p0) / (p1 - p0)))
                break
    return col.resize((w, h))


def noise(seed, scale):
    r = random.Random(seed)
    g = {}

    def v(x, y):
        if (x, y) not in g:
            g[(x, y)] = r.random()
        return g[(x, y)]

    def f(x, y):
        x /= scale
        y /= scale
        x0, y0 = math.floor(x), math.floor(y)
        fx, fy = x - x0, y - y0
        fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
        a = v(x0, y0) + (v(x0 + 1, y0) - v(x0, y0)) * fx
        b = v(x0, y0 + 1) + (v(x0 + 1, y0 + 1) - v(x0, y0 + 1)) * fx
        return a + (b - a) * fy
    return f


# sky stops, sun, top colour, side colour, water, fog
BIOMES = {
    "survival": (["#2b5f9e", "#7fb6d9", "#f3d9a4"], "#fff1c4", "#6fbf4a", "#8a5a34", "#3d8fd1", "#cfe0d8"),
    "create":   (["#241c3a", "#a0526a", "#f4a261"], "#ffd9a0", "#8d8f7a", "#5e5148", "#3b6e75", "#d98f72"),
    "vanilla":  (["#3b78c4", "#8fc6ee", "#e6f3f7"], "#ffffff", "#83cc4f", "#96673d", "#4aa3e0", "#d4ecf5"),
    "atm":      (["#0e0a26", "#3b2470", "#9d5fd0"], "#e7d4ff", "#7a63b8", "#3d2f66", "#38d6c9", "#6f4aa8"),
    "horizon":  (["#131c3d", "#5b3f7a", "#ff8a5c"], "#ffc27a", "#d9894a", "#8c4a32", "#5a4a8a", "#c96f66"),
    "skyblock": (["#1f6fb2", "#6cc3e8", "#d8f4ff"], "#fffbe0", "#79c24c", "#8a5f3a", "#4aa3e0", "#bfe6f7"),
    "hardcore": (["#120507", "#4a0f12", "#b5381f"], "#ff9a4a", "#7c3a34", "#3f1d1e", "#ff7a1a", "#7a2418"),
}


def cube(d, x, y, tw, hh, depth, top, side, edge=True):
    hw = tw / 2
    qh = tw / 4
    d.polygon([(x - hw, y), (x, y + qh), (x, y + qh + depth), (x - hw, y + depth)], fill=mix(side, (0, 0, 0), 0.08))
    d.polygon([(x, y + qh), (x + hw, y), (x + hw, y + depth), (x, y + qh + depth)], fill=mix(side, (0, 0, 0), 0.32))
    d.polygon([(x, y - qh), (x + hw, y), (x, y + qh), (x - hw, y)], fill=top)
    if edge:
        d.line([(x - hw, y), (x, y + qh), (x + hw, y)], fill=mix(top, (255, 255, 255), 0.18), width=1)


def scene(kind, w, h, seed=7, focus=0.5):
    """focus: where the raised landmark sits, as a fraction of the width."""
    S = 2
    W, H = w * S, h * S
    stops, sun, top, side, water, fog = BIOMES[kind]
    top, side, water, fog, sun = map(rgb, (top, side, water, fog, sun))
    img = vgrad(W, H, [(0, stops[0]), (0.34, stops[1]), (0.62, stops[2]), (1, stops[2])])
    glow = Image.new("L", (W, H), 0)
    g = ImageDraw.Draw(glow)
    sx, sy, sr = W * (0.78 if focus < 0.6 else 0.2), H * 0.2, H * 0.09
    g.ellipse([sx - sr * 2.6, sy - sr * 2.6, sx + sr * 2.6, sy + sr * 2.6], fill=90)
    glow = glow.filter(ImageFilter.GaussianBlur(sr))
    img.paste(Image.new("RGB", (W, H), sun), (0, 0), glow)
    d = ImageDraw.Draw(img)
    d.rectangle([sx - sr * .7, sy - sr * .7, sx + sr * .7, sy + sr * .7], fill=sun)
    r = random.Random(seed)
    if kind in ("atm", "hardcore", "horizon"):
        for _ in range(70):
            x, y = r.random() * W, r.random() * H * 0.35
            d.rectangle([x, y, x + S * 1.5, y + S * 1.5], fill=mix(sun, (255, 255, 255), 0.5))
    else:
        for _ in range(7):
            x, y, u = r.random() * W, H * (0.04 + r.random() * 0.22), H * 0.025
            c = mix((255, 255, 255), rgb(stops[1]), 0.25)
            d.rectangle([x, y, x + u * 6, y + u], fill=c)
            d.rectangle([x + u, y - u, x + u * 4, y], fill=c)
    # far silhouettes
    for layer, (base, amp, t) in enumerate([(0.46, 0.17, 0.78), (0.53, 0.13, 0.55)]):
        n = noise(seed + 31 + layer, 5)
        step = max(4, H // 40)
        for i in range(W // step + 1):
            top_y = H * (base - amp * n(i, layer))
            top_y = int(top_y / step) * step
            d.rectangle([i * step, top_y, (i + 1) * step, H], fill=mix(side, fog, t))
    n1, n2 = noise(seed, 7), noise(seed + 1, 3)
    tw = max(18.0, H / 17)
    qh = tw / 4
    step_h = tw * 0.36
    N = int(W / tw * 1.5) + 14
    oy = H * 0.50
    island = kind == "skyblock"
    mid = N * 0.42
    if island:
        oy = H * 0.34
    trees = []
    for s in range(2 * N - 1):
        for i in range(max(0, s - N + 1), min(N, s + 1)):
            j = s - i
            x = W * 0.5 + (i - j) * tw / 2
            y = oy + s * qh - mid * qh * 0.55
            if x < -tw or x > W + tw or y < -tw * 4 or y > H + tw * 8:
                continue
            e = n1(i, j) * 0.75 + n2(i, j) * 0.25
            dist = math.hypot((x - W * focus) / (W * 0.22), (y - H * 0.66) / (H * 0.2))
            lift = max(0.0, 1 - dist) * 3.2
            level = int(e * 7 + lift)
            wet = level <= 2
            if island:
                dd = math.hypot((x - W * focus) / (W * 0.30), (y - H * 0.63) / (H * 0.21)) + (n2(i, j) - 0.5) * 0.35
                if dd > 1:
                    continue
                level = int(e * 3) + 3
                depth = tw * (0.4 + (1 - dd) * 4.5)
                wet = False
            else:
                depth = tw * 3
            if wet:
                level = 2
            ty = y - level * step_h
            haze = max(0.0, 0.62 - (y - oy) / (H * 0.42)) if not island else 0.0
            t, sd = top, side
            if wet:
                t, sd = water, mix(water, (0, 0, 0), 0.2)
            elif level >= 7:
                if kind in ("survival", "vanilla"):
                    t, sd = rgb("#a7adb3"), rgb("#6d737a")
                elif kind == "atm":
                    t = rgb("#a98ee6")
            elif level == 3 and kind in ("survival", "vanilla"):
                t = rgb("#e3cf8f")
            t = mix(t, (0, 0, 0), r.random() * 0.07)
            cube(d, x, ty, tw, step_h, depth, mix(t, fog, haze), mix(sd, fog, haze), edge=haze < 0.4)
            if wet:
                continue
            p = r.random()
            if kind in ("survival", "vanilla", "skyblock") and level in (4, 5, 6) and p < (0.07 if kind != "vanilla" else 0.035):
                leaf = rgb("#2f7d3a") if kind == "survival" else rgb("#4f9c38")
                for k in range(1, 3):
                    cube(d, x, ty - k * step_h, tw * 0.45, step_h, step_h, mix(rgb("#7a5132"), fog, haze), mix(rgb("#5a3a22"), fog, haze), False)
                for k, sz in ((3, 1.5), (4, 1.1), (5, 0.65)):
                    cube(d, x, ty - k * step_h, tw * sz, step_h, step_h, mix(leaf, fog, haze), mix(leaf, (0, 0, 0), 0.15) if haze < .3 else mix(leaf, fog, haze), True)
            elif kind == "create" and p < 0.035 and level >= 4:
                tall = r.randint(3, 7)
                body = rgb("#b8683a") if r.random() < 0.6 else rgb("#6f7378")
                for k in range(1, tall):
                    cube(d, x, ty - k * step_h, tw * 0.9, step_h, step_h, mix(body, fog, haze), mix(body, (0, 0, 0), 0.2), True)
                cube(d, x, ty - tall * step_h, tw * 1.15, step_h, step_h * .5, mix(rgb("#e8b04a"), fog, haze), rgb("#9a6a24"), True)
            elif kind == "atm" and p < 0.03:
                c = rgb(r.choice(["#46e6d6", "#ff7ad9", "#b69bff"]))
                for k in range(1, r.randint(3, 6)):
                    cube(d, x, ty - k * step_h, tw * (0.7 - k * 0.08), step_h, step_h, mix(c, (255, 255, 255), 0.35), c, True)
            elif kind == "horizon" and p < 0.025:
                for k in range(1, r.randint(2, 6)):
                    cube(d, x, ty - k * step_h, tw * 0.8, step_h, step_h, rgb("#e8a15c"), rgb("#a55a36"), True)
            elif kind == "hardcore" and p < 0.03:
                for k in range(1, r.randint(2, 7)):
                    cube(d, x, ty - k * step_h, tw * 0.75, step_h, step_h, rgb("#3a2226"), rgb("#1f1013"), True)
            elif kind in ("survival", "vanilla", "skyblock") and p > 0.975:
                cube(d, x, ty - step_h * .35, tw * 0.22, step_h, step_h * .35, rgb(r.choice(["#ffd84a", "#ff6f61", "#ffffff"])), rgb("#4d8a30"), False)
    if kind == "vanilla":
        hx, hy, u = W * focus, H * 0.63, tw * 1.25
        for a, b in ((0, 0), (1, 0), (0, 1), (1, 1)):
            px, py = hx + (a - b) * u / 2, hy + (a + b) * u / 4
            cube(d, px, py - u * .55, u, u, u * .6, rgb("#d6a865"), rgb("#b5813f"))
        for a, b in ((0, 0), (1, 0), (0, 1), (1, 1)):
            px, py = hx + (a - b) * u / 2, hy + (a + b) * u / 4
            cube(d, px, py - u * 1.0, u * 1.08, u, u * .4, rgb("#c4503c"), rgb("#8f3428"))
    return img.resize((w, h), Image.LANCZOS)


def scrim(img, direction, colour, stops):
    """Alpha ramp of `colour` over img; stops = [(position, alpha 0..1)]."""
    w, h = img.size
    n = w if direction == "x" else h
    line = Image.new("L", (n, 1) if direction == "x" else (1, n))
    for k in range(n):
        t = k / max(1, n - 1)
        a = stops[-1][1]
        for (p0, a0), (p1, a1) in zip(stops, stops[1:]):
            if p0 <= t <= p1:
                a = a0 + (a1 - a0) * (t - p0) / (p1 - p0)
                break
        else:
            if t < stops[0][0]:
                a = stops[0][1]
        line.putpixel((k, 0) if direction == "x" else (0, k), int(a * 255))
    img = img.copy()
    img.paste(Image.new("RGB", (w, h), rgb(colour)), (0, 0), line.resize((w, h)))
    return img


def rounded(img, r, corners=(True, True, True, True)):
    w, h = img.size
    S = 4
    m = Image.new("L", (w * S, h * S), 0)
    ImageDraw.Draw(m).rounded_rectangle([0, 0, w * S - 1, h * S - 1], r * S, fill=255, corners=corners)
    img = img.convert("RGBA")
    a = m.resize((w, h), Image.LANCZOS)
    from PIL import ImageChops
    img.putalpha(ImageChops.multiply(img.getchannel("A"), a))
    return img


# ---------------------------------------------------------------- icons (the app's own 16x16 pictures)
def load_art():
    src = open(os.path.join(ROOT, "crates/vx-ui/src/block_art.rs")).read()
    pal = dict(re.findall(r"\('(\w)', \"(#\w{6})\"\)", src))
    art = {}
    body = src[src.index("pub static ART"):]
    for m in re.finditer(r'\(\s*"(\w+)",\s*&\[(.*?)\],?\s*\),(?=\s*(?:\(\s*"|\]))', body, re.S):
        art[m.group(1)] = [(int(a), int(b), int(c), int(e), pal[f]) for a, b, c, e, f in
                           re.findall(r"\((\d+),\s*(\d+),\s*(\d+),\s*(\d+),\s*'(\w)'\)", m.group(2))]
    return art


KEYS = ["workbench", "enchanter", "chest", "furnace", "grass", "dirt", "stone", "ore", "crate", "bookshelf", "lantern", "anvil"]
CUBES = {"workbench": "#c4914f", "chest": "#c4914f", "furnace": "#a3a9b0", "grass": "#62b53f", "dirt": "#8c5b34", "stone": "#a3a9b0",
         "ore": "#a3a9b0", "crate": "#c4914f", "bookshelf": "#c4914f"}
BACK = {"workbench": ("#ffd28a", "#9a4f24"), "enchanter": ("#c9b3ff", "#43307e"), "chest": ("#8fd3ff", "#27407e"), "furnace": ("#ffb37a", "#5a3040"),
        "grass": ("#b9e58a", "#3f7f4f"), "dirt": ("#ffd0a0", "#6a3f2a"), "stone": ("#aab6c8", "#3c4558"), "ore": ("#8ff0ee", "#1e6a8c"),
        "crate": ("#ffe58a", "#a8620f"), "bookshelf": ("#ffa6b8", "#8e2147"), "lantern": ("#6f7fd0", "#1a1c40"), "anvil": ("#fff08a", "#5b3fa0")}


def pixels(art, key):
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    for x, y, w, h, c in art[key]:
        d.rectangle([x, y, x + w - 1, y + h - 1], fill=rgb(c) + (255,))
    box = im.getbbox()
    return im.crop(box) if box else im


def iso_cube(face, topc, size):
    """face (16x16) on the two sides of an isometric cube, a speckled top."""
    r = random.Random(sum(face.tobytes()) & 0xffff)
    top = Image.new("RGBA", (16, 16), rgb(topc) + (255,))
    for _ in range(55):
        x, y = r.randrange(16), r.randrange(16)
        top.putpixel((x, y), mix(rgb(topc), (0, 0, 0) if r.random() < .6 else (255, 255, 255), 0.16) + (255,))
    S = size * 4
    k = 16 * 8
    face = face.resize((k, k), Image.NEAREST)
    top = top.resize((k, k), Image.NEAREST)
    hw, qh, dp = S * 0.44, S * 0.22, S * 0.47
    cx, y0 = S / 2, (S - (2 * qh + dp)) / 2
    out = Image.new("RGBA", (S, S), (0, 0, 0, 0))

    def put(tex, o, u, v, shade):
        # affine: texture (0..k) -> parallelogram o + u*a + v*b; PIL wants the inverse
        a, b, c, d_ = u[0] / k, v[0] / k, u[1] / k, v[1] / k
        det = a * d_ - b * c
        ia, ib, ic, id_ = d_ / det, -b / det, -c / det, a / det
        data = (ia, ib, -(ia * o[0] + ib * o[1]), ic, id_, -(ic * o[0] + id_ * o[1]))
        t = Image.alpha_composite(tex, Image.new("RGBA", tex.size, (0, 0, 0, shade)))
        out.alpha_composite(t.transform((S, S), Image.AFFINE, data, Image.NEAREST))

    base = Image.new("RGBA", (k, k), rgb(topc) + (255,))
    base.alpha_composite(face)
    put(top, (cx - hw, y0 + qh), (hw, -qh), (hw, qh), 0)
    put(base, (cx - hw, y0 + qh), (hw, qh), (0, dp), 35)
    put(base, (cx, y0 + 2 * qh), (hw, -qh), (0, dp), 100)
    return out.resize((size, size), Image.LANCZOS)


def icon_tile(art, key, size, radius):
    a, b = BACK[key]
    im = vgrad(size, size, [(0, a), (1, b)]).convert("RGBA")
    inner = int(size * (0.84 if key in CUBES else 0.62))
    if key in CUBES:
        full = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
        d = ImageDraw.Draw(full)
        for x, y, w, h, c in art[key]:
            d.rectangle([x, y, x + w - 1, y + h - 1], fill=rgb(c) + (255,))
        full = full.crop(full.getbbox()).resize((16, 16), Image.NEAREST)
        pic = iso_cube(full, CUBES[key], inner)
    else:
        p = pixels(art, key)
        inner = int(size * 0.68)
        big = p.resize((p.width * 24, p.height * 24), Image.NEAREST)
        k = inner / max(big.size)
        pic = big.resize((max(1, int(big.width * k)), max(1, int(big.height * k))), Image.LANCZOS)
    x, y = (size - pic.width) // 2, (size - pic.height) // 2
    sh = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    sh.paste(Image.new("RGBA", pic.size, (0, 0, 0, 120)), (x, y + max(2, size // 18)), pic.getchannel("A"))
    im.alpha_composite(sh.filter(ImageFilter.GaussianBlur(size / 28)))
    im.alpha_composite(pic, (x, y))
    return rounded(im, radius)


def player(h):
    """A blocky figure, own colours, seen slightly from the side."""
    u = h * 2 / 34
    W, H = int(u * 20), h * 2
    im = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sh = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(sh).ellipse([0, H - u * 2.6, W, H - u * .2], fill=(0, 0, 0, 110))
    im.alpha_composite(sh.filter(ImageFilter.GaussianBlur(u * .5)))
    d = ImageDraw.Draw(im)

    def box(x, y, w, ht, c, dx=2.2):
        c = rgb(c)
        x, y, w, ht, dx = x * u, y * u, w * u, ht * u, dx * u
        d.polygon([(x, y), (x + dx, y - dx * .5), (x + w + dx, y - dx * .5), (x + w, y)], fill=mix(c, (255, 255, 255), .2))
        d.polygon([(x + w, y), (x + w + dx, y - dx * .5), (x + w + dx, y + ht - dx * .5), (x + w, y + ht)], fill=mix(c, (0, 0, 0), .35))
        d.rectangle([x, y, x + w, y + ht], fill=c)

    box(5, 22, 4, 11, "#2f3b66"); box(9.2, 22, 4, 11, "#283359")
    box(1, 11, 4, 11.5, "#b9794f", 1.6); box(1, 11, 4, 4.5, "#e8892e", 1.6)
    box(5, 11, 8.2, 11.2, "#e8892e"); box(8.2, 11, 1.8, 3, "#b9794f", 0)
    box(13.2, 11, 4, 11.5, "#b9794f"); box(13.2, 11, 4, 4.5, "#c9721f")
    box(4.6, 2, 9, 9, "#c98a5e", 3)
    box(4.6, 2, 9, 2.6, "#3a2417", 3)
    for x in (6.2, 10.2):
        d.rectangle([x * u, 6.2 * u, (x + 1.8) * u, 7.6 * u], fill=(255, 255, 255))
        d.rectangle([(x + .9) * u, 6.2 * u, (x + 1.8) * u, 7.6 * u], fill=(45, 70, 130))
    d.rectangle([7.6 * u, 9 * u, 10.8 * u, 9.9 * u], fill=(110, 62, 45))
    return im.resize((W // 2, H // 2), Image.LANCZOS)


NAMES = ["survival", "create", "vanilla", "atm", "horizon", "skyblock", "hardcore"]
SEEDS = {"survival": 4, "create": 11, "vanilla": 23, "atm": 5, "horizon": 9, "skyblock": 14, "hardcore": 3}


def main():
    os.makedirs(OUT, exist_ok=True)
    art = load_art()
    assert all(k in art and art[k] for k in KEYS), "block_art.rs parse failed"

    def save(name, im):
        im.save(os.path.join(OUT, name + ".png"))

    def sc(k, w, h, focus=0.5):
        return scene(k, w, h, SEEDS[k], focus)

    for size, r, tag in ((32, 8, "xs"), (44, 11, "s"), (56, 14, "m"), (92, 18, "l"), (104, 20, "xl"), (128, 22, "xxl"), (150, 14, "tile"), (176, 26, "big")):
        for k in KEYS:
            save(f"ic-{tag}-{k}", icon_tile(art, k, size, r))
    save("player", player(300))
    save("player-s", player(170))
    # A: cinema
    hero = scrim(scrim(sc("survival", 1232, 440, 0.66), "x", "#0c0f15", [(0, .93), (0.34, .72), (0.62, 0)]), "y", "#0c0f15", [(0.55, 0), (1, .75)])
    save("a-hero", rounded(hero, 20))
    for k in NAMES:
        save(f"a-shelf-{k}", rounded(sc(k, 296, 150), 14, (True, True, False, False)))
        save(f"a-card-{k}", rounded(scrim(sc(k, 400, 200), "y", "#171b24", [(0.55, 0), (1, .55)]), 16, (True, True, False, False)))
    save("a-prev", rounded(sc("survival", 268, 150), 14, (True, True, False, False)))
    # B: dock
    for k in NAMES:
        save(f"b-banner-{k}", rounded(scrim(sc(k, 292, 160), "y", "#17191d", [(0.5, 0), (1, 1)]), 14, (True, True, False, False)))
    save("b-jump", rounded(scrim(sc("survival", 860, 200, 0.7), "x", "#17191d", [(0, 1), (0.35, .85), (0.7, .1), (1, 0)]), 16))
    save("b-news", rounded(sc("horizon", 256, 120), 10))
    # C: bento
    save("c-hero", rounded(scrim(sc("create", 776, 436, 0.62), "y", "#14101c", [(0.45, 0), (1, .92)]), 28))
    save("c-news", rounded(scrim(sc("atm", 440, 236), "y", "#14101c", [(0.3, 0), (1, .92)]), 28))
    for k in NAMES:
        save(f"c-art-{k}", rounded(sc(k, 190, 184), 22, (True, False, False, True)))
    save("c-sheet", rounded(sc("survival", 400, 190), 22))
    print("art written to", os.path.relpath(OUT, ROOT))


if __name__ == "__main__":
    main()
