"""Gera a abertura em 60 fps a partir dos quadros originais (30 fps) da pasta
`velqor-splash-frames/frames`, interpolando quadros intermediários por fluxo óptico.

A animação original dura 2,4 s e o app a toca a metade da velocidade (~4,2 s). Em 30 fps
isso vira ~15 quadros/s e fica travado; aqui cada intervalo ganha K-1 quadros novos
(K=4: 15 -> 60 quadros/s), mantendo a mesma duração. Os quadros originais ficam intactos.

Uso (na raiz do projeto):  python3 animaçao/interpolar_splash.py
Saída: assets/splash/velqor_splash_NNN.png e src/splash.rs (lista dos quadros).
Requer: numpy, opencv-python, pillow.
"""
import glob, os
import cv2
import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "animaçao", "velqor-splash-frames", "frames", "velqor_splash_%03d.png")
OUT = os.path.join(ROOT, "assets", "splash")
START, END, K = 8, 71, 4          # os 8 primeiros quadros são transparentes
COLOR = (0x85, 0xFF, 0x85)


def alpha(i):
    return np.asarray(Image.open(SRC % i).convert("RGBA"))[..., 3].astype(np.float32) / 255.0


def flow(a, b):
    return cv2.calcOpticalFlowFarneback((a * 255).astype(np.uint8), (b * 255).astype(np.uint8),
                                        None, 0.5, 5, 41, 5, 7, 1.5, 0)


def warp(img, f, t):
    h, w = img.shape
    gx, gy = np.meshgrid(np.arange(w, dtype=np.float32), np.arange(h, dtype=np.float32))
    return cv2.remap(img, gx - t * f[..., 0], gy - t * f[..., 1], cv2.INTER_LINEAR,
                     borderMode=cv2.BORDER_CONSTANT, borderValue=0)


def save(a, idx):
    a8 = np.clip(a * 255 + 0.5, 0, 255).astype(np.uint8)
    rgba = np.zeros(a8.shape + (4,), np.uint8)
    rgba[..., 0], rgba[..., 1], rgba[..., 2], rgba[..., 3] = COLOR + (a8,)
    Image.fromarray(rgba, "RGBA").save(os.path.join(OUT, "velqor_splash_%03d.png" % idx),
                                       optimize=True, compress_level=9)


os.makedirs(OUT, exist_ok=True)
for old in glob.glob(os.path.join(OUT, "velqor_splash_*.png")):
    os.remove(old)
n = 0
for i in range(START, END):
    a, b = alpha(i), alpha(i + 1)
    fab, fba = flow(a, b), flow(b, a)
    save(a, n); n += 1
    for k in range(1, K):
        t = k / K
        save((1 - t) * warp(a, fab, t) + t * warp(b, fba, 1 - t), n); n += 1
save(alpha(END), n); n += 1

lines = "".join('    include_bytes!("../assets/splash/velqor_splash_%03d.png"),\n' % i for i in range(n))
path = os.path.join(ROOT, "src", "splash.rs")
src = open(path, encoding="utf-8").read()
head = src[: src.index("pub const FRAMES")]
tail = src[src.index("];", src.index("pub const FRAMES")) + 2:]
open(path, "w", encoding="utf-8").write(f"{head}pub const FRAMES: [&[u8]; {n}] = [\n{lines}];{tail}")
print("quadros:", n)
