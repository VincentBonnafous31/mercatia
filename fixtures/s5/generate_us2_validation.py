"""Build the versioned T028 scenes without external data or packages."""

import argparse
import json
import math
import struct
import zlib
from pathlib import Path

STEP = 180.0 / 4096
MID = STEP / 2
HALF_WIDTH = 5 * STEP / 64
COLOR = bytes((86, 93, 110, 255))


def elevation(lon, lat):
    ridge = max(0.0, 1.0 - abs(lon - MID) / HALF_WIDTH)
    span = min(1.0, max(0.0, 2.0 - abs(lat - MID) / STEP))
    return 700.0 * ridge * span


def polygon(object_id, west, south, east, north):
    return {
        "id": object_id, "layer": 0,
        "geometry": {
            "type": "polygon", "holes": [],
            "outer": [[west, south, 0], [east, south, 0],
                      [east, north, 0], [west, north, 0]],
        },
    }


def ridge_pixel(east, north):
    # Independent WGS84 position and east/north/up camera basis.
    def ecef(lon, lat, height):
        lon, lat = math.radians(lon), math.radians(lat)
        a = 6378137.0
        f = 1.0 / 298.257223563
        e2 = f * (2 - f)
        n = a / math.sqrt(1 - e2 * math.sin(lat)**2)
        return ((n + height) * math.cos(lat) * math.cos(lon),
                (n + height) * math.cos(lat) * math.sin(lon),
                (n * (1 - e2) + height) * math.sin(lat))

    lon, lat = MID + east, MID + north
    px, py, pz = ecef(lon, lat, elevation(lon, lat))
    ox, oy, oz = ecef(MID, MID, 0)
    x, y, z = px - ox, py - oy, pz - oz
    s, c = math.sin(math.radians(MID)), math.cos(math.radians(MID))
    east_m = -x * s + y * c
    north_m = -x * s * c - y * s * s + z * c
    up_m = x * c * c + y * c * s + z * s
    q, r = math.sin(math.radians(60)), 0.5
    depth = 2200 + q * east_m - r * up_m
    focal = 360 / math.tan(math.radians(22.5))
    return [640 - focal * north_m / depth, 360 - focal * (r * east_m + q * up_m) / depth]


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def png(size):
    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress((b"\0" + COLOR * size) * size))
            + chunk(b"IEND", b""))


def generate(root, name):
    root.mkdir(parents=True, exist_ok=True)
    if any(root.iterdir()):
        raise ValueError(f"{root} must be empty")
    if name == "precision":
        fixture = json.loads(Path(__file__).with_name("precision.json").read_text(encoding="utf-8"))
        objects = []
        d = 0.0000014
        for marker in fixture["markers"]:
            lon, lat = marker["geodetic_deg"]
            objects.append(polygon(marker["id"], lon - d, lat - d, lon + d, lat + d))
        max_level, target, size = 16, (0.0, 0.0), 5
        orbit = [0, 0, 30, 0, 0]
        height = lambda lon, lat: 0.0
    else:
        objects = [
            polygon(1, MID - 0.014, MID - 0.003, MID + 0.014, MID + 0.003),
            {"id": 2, "layer": 0, "geometry": {"type": "line",
                "points": [[MID - 0.014, MID + 0.005, 0], [MID + 0.014, MID + 0.005, 0]]}},
            polygon(3, MID + 0.006, MID - 0.012, MID + 0.010, MID - 0.008),
        ]
        max_level, target, size = 12, (MID, MID), 65
        orbit = [MID, MID, 2200, 90, 60]
        height = elevation
        fixture = {
            "viewport": [1280, 720],
            "markers": [
                {"id": 1, "pixel": ridge_pixel(-0.006, 0)},
                {"id": 2, "pixel": ridge_pixel(-0.006, 0.005)},
                {"id": None, "pixel": ridge_pixel(0.008, 0.005)},
                {"id": None, "pixel": ridge_pixel(0.008, -0.010)},
            ],
            "edges": [
                {"pixel": ridge_pixel(east, north), "role": role}
                for east in [-0.008, -0.006, -0.0045, -0.0025, -0.0015, -0.0007]
                for north, role in [(-0.003, "right"), (0.003, "left"), (0.005, "line")]
            ],
        }
    keys = {(0, 0, 0), (0, 1, 0)}
    for level in range(1, max_level + 1):
        step = 180 / (1 << level)
        col = math.floor((target[0] + 180) / step)
        row = math.floor((90 - target[1]) / step)
        for y in range((row - 1) // 2 * 2, (row + 1) // 2 * 2 + 2):
            for x in range((col - 1) // 2 * 2, (col + 1) // 2 * 2 + 2):
                if 0 <= y < 1 << level:
                    keys.add((level, x % (2 << level), y))
    tiles = []
    image = png(size)
    for level, x, y in sorted(keys):
        step = 180 / (1 << level)
        w, n = -180 + x * step, 90 - y * step
        bounds = [w, n - step, w + step, n]
        heights = [
            height(w + step * col / (size - 1), n - step * row / (size - 1))
            for row in range(size) for col in range(size)
        ]
        for kind, extension, content in [
            ("height", "bin", struct.pack(f"<II{size * size}f", size, size, *heights)),
            ("imagery", "png", image),
        ]:
            path = root / kind / str(level) / str(x) / f"{y}.{extension}"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
            tiles.append(dict(level=level, x=x, y=y, kind=kind, path=path.relative_to(root).as_posix(),
                              width=size, height=size, bounds=bounds))
    write_json(root / "manifest.json", dict(
        schema_version=1, id=f"s5-us2-{name}", version="1", tile_scheme="geographic-2x1-north-origin",
        bounds=[-180, -90, 180, 90], levels=list(range(max_level + 1)), tile_size=size,
        layers=["height", "imagery"], license="MIT OR Apache-2.0",
        attribution="Mercatia contributors; synthetic control terrain", tiles=tiles))
    write_json(root / "control-scene.json", dict(schema_version=1, layers=[0], objects=objects))
    write_json(root / "replay.json", dict(orbit=orbit, **fixture))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=["ridge", "precision"])
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    generate(args.output, args.case)
