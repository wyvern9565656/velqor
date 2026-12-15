import math, os, re, sys
import numpy as np
import cv2
from PIL import Image, ImageDraw

SRC = "/home/claude/ic/velqor-icone/velqor.svg"
OUT = "/home/claude/ic/out"
FRAMES = os.path.join(OUT, "frames")
os.makedirs(FRAMES, exist_ok=True)

FPS = 30
N = 72                   # 2,4 s
SS = 2                   # supersampling sobre o viewBox 1024
SIZE = 1024 * SS
OUTSZ = 512
OFF = float(os.environ.get("OFF", "0"))
COLOR = (0x85, 0xFF, 0x85)
CX = CY = 512.0

svg = open(SRC).read()
paths = re.findall(r'<path[^>]*d="([^"]*)"', svg)  # fantasma .22, fantasma .41, anel


def ring_mask(d):
    """even-odd: XOR dos subpaths (externo e interno)."""
    m = np.zeros((SIZE, SIZE), np.uint8)
    for sub in [x for x in re.split(r"(?=M)", d) if x.strip()]:
        pts = np.array(
            [[float(a), float(b)] for a, b in re.findall(r"[ML]\s*([-\d.]+)[, ]([-\d.]+)", sub)]
        )
        img = Image.new("L", (SIZE, SIZE), 0)
        ImageDraw.Draw(img).polygon([tuple(p * SS - OFF) for p in pts], fill=1)
        m ^= np.asarray(img, np.uint8)
    return m.astype(np.float32)


ghost1, ghost2, main = (ring_mask(d) for d in paths)

# ---- V: polyline 307.7,307.7 -> 512,672 -> 716.3,307.7, traço 84, junta redonda, clip y>=360
VX, VY = 512.0, 672.0
EX, EY = 307.7, 307.7
W = 84.0
vimg = Image.new("L", (SIZE, SIZE), 0)
dv = ImageDraw.Draw(vimg)
for sign in (-1, 1):
    ex = 512 + sign * (512 - EX)
    dx, dy = ex - VX, EY - VY
    L = math.hypot(dx, dy)
    px, py = -dy / L * W / 2, dx / L * W / 2
    quad = [(VX + px, VY + py), (VX - px, VY - py), (ex - px, EY - py), (ex + px, EY + py)]
    dv.polygon([(x * SS - OFF, y * SS - OFF) for x, y in quad], fill=255)
dv.ellipse([(VX - W / 2) * SS - OFF, (VY - W / 2) * SS - OFF, (VX + W / 2) * SS - OFF, (VY + W / 2) * SS - OFF], fill=255)
vmask = np.asarray(vimg, np.float32) / 255.0
vmask[: int(360 * SS), :] = 0.0

yy, xx = np.mgrid[0:SIZE, 0:SIZE].astype(np.float32)
xx /= SS
yy /= SS

# ângulo no sentido horário a partir do topo, [0, 2π)
theta = np.mod(np.arctan2(xx - CX, -(yy - CY)), 2 * math.pi).astype(np.float32)

# coordenada ao longo do braço (distância a partir do vértice)
L_arm = math.hypot(512 - EX, EY - VY)
dl = np.array([(EX - VX) / L_arm, (EY - VY) / L_arm], np.float32)       # braço esquerdo
dr = np.array([(512 + (512 - EX) - VX) / L_arm, (EY - VY) / L_arm], np.float32)
s_left = (xx - VX) * dl[0] + (yy - VY) * dl[1]
s_right = (xx - VX) * dr[0] + (yy - VY) * dr[1]
s_arm = np.where(xx < VX, s_left, s_right).astype(np.float32)
S_MAX = float(s_arm[vmask > 0.5].max())
del s_left, s_right, xx, yy


def clamp01(x):
    return np.clip(x, 0.0, 1.0)


def smooth(x):
    x = clamp01(x)
    return x * x * (3 - 2 * x)


def ease_in_out_sine(x):
    x = min(max(x, 0.0), 1.0)
    return -(math.cos(math.pi * x) - 1) / 2


def ease_out_cubic(x):
    x = min(max(x, 0.0), 1.0)
    return 1 - (1 - x) ** 3


def shift(mask, dx, dy):
    if abs(dx) < 1e-4 and abs(dy) < 1e-4:
        return mask
    M = np.float32([[1, 0, dx * SS], [0, 1, dy * SS]])
    return cv2.warpAffine(mask, M, (SIZE, SIZE), flags=cv2.INTER_LINEAR,
                          borderMode=cv2.BORDER_CONSTANT, borderValue=0)


def ring_reveal(t, start, dur, lag, feather):
    p = ease_in_out_sine((t - lag - start) / dur)
    head = p * (2 * math.pi + feather)
    lead = smooth((head - theta) / feather)
    # ponta inicial do arco: suave no começo, preenchida quando o anel fecha
    tail = np.maximum(smooth(theta / 0.40), float(smooth(np.float32((p - 0.60) / 0.35))))
    return lead * tail


def frame(i):
    t = i / FPS

    # tremor do ruído: some por completo no final (último quadro = ícone exato)
    amp = 7.0 * (1.0 - float(smooth(np.float32((t - 0.15) / 1.85))))
    g1 = shift(ghost1, amp * math.sin(2 * math.pi * 1.7 * t + 0.3),
               amp * math.cos(2 * math.pi * 2.3 * t + 1.1))
    g2 = shift(ghost2, 0.7 * amp * math.cos(2 * math.pi * 2.1 * t),
               0.7 * amp * math.sin(2 * math.pi * 1.3 * t + 2.0))
    mn = shift(main, 0.25 * amp * math.sin(2 * math.pi * 1.1 * t + 0.8),
               0.25 * amp * math.cos(2 * math.pi * 1.5 * t))

    RS, RD, F = 0.05, 1.45, 0.45
    a_g1 = g1 * 0.22 * ring_reveal(t, RS, RD, 0.10, F)
    a_g2 = g2 * 0.41 * ring_reveal(t, RS, RD, 0.05, F)
    a_mn = mn * ring_reveal(t, RS, RD, 0.00, F)

    # V cresce a partir do vértice até as pontas
    VS, VD, VF = 0.55, 1.10, 90.0
    pv = ease_out_cubic((t - VS) / VD)
    head = pv * (S_MAX + VF) - 0.0
    fade = float(smooth(np.float32((t - VS) / 0.45)))
    a_v = vmask * smooth((head - s_arm) / VF) * fade

    # composição "over" (cor única => só alfa)
    a = 1.0 - (1 - a_g1) * (1 - a_g2) * (1 - a_mn) * (1 - a_v)

    # leve "assentar" de escala 0,94 -> 1
    sc = 0.94 + 0.06 * ease_out_cubic(t / 1.6)
    if sc < 0.9999:
        c = CX * SS
        M = np.float32([[sc, 0, c * (1 - sc)], [0, sc, c * (1 - sc)]])
        a = cv2.warpAffine(a, M, (SIZE, SIZE), flags=cv2.INTER_LINEAR,
                           borderMode=cv2.BORDER_CONSTANT, borderValue=0)

    a = cv2.resize(a, (OUTSZ, OUTSZ), interpolation=cv2.INTER_AREA)
    a8 = np.clip(a * 255 + 0.5, 0, 255).astype(np.uint8)
    rgba = np.zeros((OUTSZ, OUTSZ, 4), np.uint8)
    rgba[..., 0], rgba[..., 1], rgba[..., 2] = COLOR
    rgba[..., 3] = a8
    return Image.fromarray(rgba, "RGBA")


if __name__ == "__main__":
    only = [int(x) for x in sys.argv[1:]]
    for i in (only or range(N)):
        frame(i).save(os.path.join(FRAMES, f"velqor_splash_{i:03d}.png"))
        print("frame", i, flush=True)
