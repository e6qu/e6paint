"""Regenerate the equal-area Earth land mask with python3 coast.py land.geojson.

Public domain, Natural Earth. https://www.naturalearthdata.com/about/terms-of-use/
https://raw.githubusercontent.com/nvkelso/natural-earth-vector/ca96624a56bd078437bca8184e78163e5039ad19/geojson/ne_110m_land.geojson
"""
import json
import math
from pathlib import Path
import sys

size = 512
land = bytearray(size * size // 8)
features = json.loads(Path(sys.argv[1]).read_text())["features"]
for feature in features:
    geometry = feature["geometry"]
    if geometry["type"] != "Polygon":
        raise ValueError(geometry["type"])
    for ring in geometry["coordinates"]:
        for y in range(size):
            lat = math.degrees(math.asin(1 - 2 * (y + 0.5) / size))
            crossings = sorted(
                a + (c - a) * (lat - b) / (d - b)
                for (a, b), (c, d) in zip(ring, ring[1:])
                if (b <= lat < d) or (d <= lat < b)
            )
            for west, east in zip(crossings[::2], crossings[1::2], strict=True):
                for i in range(round(west * size / 360), round(east * size / 360)):
                    x = i % size
                    land[(y * size + x) // 8] ^= 1 << (x % 8)
Path(__file__).with_name("earth.mask").write_bytes(land)
