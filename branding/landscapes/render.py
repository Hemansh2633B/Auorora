"""Rebuild the three original, GPL-3.0-only Aurora desktop scenes (stdlib only)."""
import math
from pathlib import Path
import random
import struct
import zlib

ROOT = Path(__file__).resolve().parents[2] / 'wallpapers'
W, H = 480, 270
# Sky high / horizon / moon / ribbon / far ridge / mid ridge / lake / shore
SCENES = {
    'polar': ('121631', '6361a1', 'e3e8fe', '68e3bf', '595385', '33355d', '394568', '171e37'),
    'alpine': ('5689a5', 'fae4bc', 'fff4c7', 'c5eae4', '9499aa', '536e78', '77949a', '283f4c'),
    'ember': ('392746', 'f6a06e', 'ffddb1', 'f7ad96', 'a35c69', '674052', '9a6268', '352939'),
}


def mix(a, b, t):
    return tuple(round(x + (y-x)*t) for x, y in zip(a, b))


def chunk(tag, data):
    return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', zlib.crc32(tag + data))


def render(name, colors):
    sky, horizon, moon, ribbon, far, mid, lake, shore = map(bytes.fromhex, colors)
    points = random.Random(name)
    stars = {(points.randrange(W), points.randrange(H//2)) for _ in range(100)}
    rows = bytearray()
    for y in range(H):
        rows.append(0)
        for x in range(W):
            c = mix(sky, horizon, min(1, (y//3)*3/179))
            if (x, y) in stars and name == 'polar':
                c = mix(c, moon, .7)
            if name == 'polar':
                ribbon_y = 42 + 19*math.sin(x/67) + 9*math.sin(x/34)
                strength = max(0, 1 - abs(ribbon_y-y)/16)
                c = mix(c, ribbon, .55*strength**2)
            if (x-350)**2 + (y-85)**2 < 19**2:
                c = moon
            for level, scale, ink in [(153, 1, far), (173, .62, mid)]:
                crest = level + scale*(27*math.sin(x/48+scale) + 9*math.cos(x/13+2*scale) + 5*math.sin(x/7))
                if y >= crest:
                    c = ink
            if y >= 190:
                c = mix(lake, mid, (y-190)/110)
                if abs(x-350+7*math.sin(y)) < (y-187)*.34 and y%5==2:
                    c = mix(c, moon, .38)
            if y > 244+14*math.sin(x/62)+6*math.cos(x/22):
                c = shore
            rows.extend(c)
    # Lossless pixels. Compositors scale the logical canvas to each output.
    hdr = struct.pack('>IIBBBBB', W, H, 8, 2, 0, 0, 0)
    (ROOT / f'aurora-{name}.png').write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', hdr)
        + chunk(b'IDAT', zlib.compress(rows, 9)) + chunk(b'IEND', b''))


if __name__ == '__main__':
    for scene, palette in SCENES.items():
        render(scene, palette)
