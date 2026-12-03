import heapq
import json
import math

import cv2
import numpy as np
from scipy import ndimage as ndi
from scipy.spatial import cKDTree

ROOT = "D:/kelvin/brand/film"
PXU = 100.0
UP = 4
SDF_RANGE = 0.25

src = cv2.imread(f"{ROOT}/data/wordmark-source.png", cv2.IMREAD_GRAYSCALE)
H, W = src.shape

mask = cv2.GaussianBlur(src, (0, 0), 1.2) < 128
ys, xs = np.nonzero(mask)
cx, cy = (xs.min() + xs.max()) / 2.0, (ys.min() + ys.max()) / 2.0


def world(px, py):
    return ((px - cx) / PXU, (cy - py) / PXU)


big = cv2.resize(src, (W * UP, H * UP), interpolation=cv2.INTER_CUBIC)
mask_hi = cv2.GaussianBlur(big, (0, 0), 1.2 * UP) < 128
inside = cv2.distanceTransform(mask_hi.astype(np.uint8), cv2.DIST_L2, cv2.DIST_MASK_PRECISE)
outside = cv2.distanceTransform((~mask_hi).astype(np.uint8), cv2.DIST_L2, cv2.DIST_MASK_PRECISE)
sdf_units = (inside - outside) / (PXU * UP)
sdf_channel = np.clip(0.5 + sdf_units / (2 * SDF_RANGE), 0, 1)

count, labels, stats, centroids = cv2.connectedComponentsWithStats(mask.astype(np.uint8), 8)
components = []
for index in range(1, count):
    x, y, w, h, area = stats[index]
    if area < 500:
        continue
    components.append({"label": index, "x": int(x), "y": int(y), "w": int(w), "h": int(h), "area": int(area)})
components.sort(key=lambda c: c["x"])
names = ["k_stem", "k_leg", "e", "l", "v", "in", "i_dot"]
for component, name in zip(components, names):
    component["name"] = name

geo = np.full((H, W), np.inf, dtype=np.float64)
heap = []
seeds_world = {}
for component in components:
    lab = labels == component["label"]
    if component["name"] == "i_dot":
        sy, sx = (int(v) for v in ndi.center_of_mass(lab))
        seed_pixels = [(sy, sx)]
        clusters = [(sx, sy)]
    else:
        bottom = component["y"] + component["h"] - 1
        band = lab & (np.arange(H)[:, None] >= bottom - 6)
        band_count, band_labels = cv2.connectedComponents(band.astype(np.uint8), 8)
        seed_pixels = []
        clusters = []
        for band_index in range(1, band_count):
            by, bx = np.nonzero(band_labels == band_index)
            lowest = by.max()
            row = bx[by == lowest]
            seed_pixels.extend((int(lowest), int(v)) for v in row)
            clusters.append((float(row.mean()), float(lowest)))
    for sy, sx in seed_pixels:
        geo[sy, sx] = 0.0
        heap.append((0.0, sy, sx))
    seeds_world[component["name"]] = [world(px, py) for px, py in clusters]

heapq.heapify(heap)
steps = [(-1, 0, 1.0), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0),
         (-1, -1, math.sqrt(2)), (-1, 1, math.sqrt(2)), (1, -1, math.sqrt(2)), (1, 1, math.sqrt(2))]
while heap:
    dist, y, x = heapq.heappop(heap)
    if dist > geo[y, x]:
        continue
    for dy, dx, cost in steps:
        ny, nx = y + dy, x + dx
        if 0 <= ny < H and 0 <= nx < W and mask[ny, nx]:
            candidate = dist + cost
            if candidate < geo[ny, nx]:
                geo[ny, nx] = candidate
                heapq.heappush(heap, (candidate, ny, nx))

reached = np.isfinite(geo) & mask
geo_max = geo[reached].max()
x_min = min(c["x"] for c in components)
x_max = max(c["x"] + c["w"] for c in components)
flood = np.ones((H, W), dtype=np.float32)
for component in components:
    lab = (labels == component["label"]) & reached
    centre = component["x"] + component["w"] / 2.0
    start = 0.58 * (centre - x_min) / (x_max - x_min)
    if component["name"] == "k_leg":
        start = 0.03
    if component["name"] == "i_dot":
        start += 0.12
    component["flood_start"] = float(start)
    flood[lab] = start + 0.42 * geo[lab] / geo_max
flood = np.clip(flood, 0, 1)
nearest = ndi.distance_transform_edt(~reached, return_distances=False, return_indices=True)
flood_ext = flood[nearest[0], nearest[1]]

contours, _ = cv2.findContours(mask.astype(np.uint8), cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE)
points = []
params = []
outline_json = []
for contour in contours:
    pts = contour[:, 0, :].astype(np.float64)
    if len(pts) < 40:
        continue
    seg = np.linalg.norm(np.diff(np.vstack([pts, pts[:1]]), axis=0), axis=1)
    arc = np.concatenate([[0], np.cumsum(seg)[:-1]]) / seg.sum()
    centre = pts[:, 0].mean()
    start = 0.68 * (centre - x_min) / (x_max - x_min)
    points.append(pts)
    params.append(start + 0.30 * arc)
    simple = cv2.approxPolyDP(contour, 0.6, True)[:, 0, :]
    outline_json.append([world(float(px), float(py)) for px, py in simple])
tree = cKDTree(np.vstack(points))
grid_y, grid_x = np.mgrid[0:H, 0:W]
_, nearest_point = tree.query(np.column_stack([grid_x.ravel(), grid_y.ravel()]))
outline_param = np.clip(np.concatenate(params)[nearest_point].reshape(H, W), 0, 1).astype(np.float32)

stem = labels == components[0]["label"]
rows = np.arange(components[0]["y"] + 120, components[0]["y"] + components[0]["h"] - 40)
left_edge = np.array([np.nonzero(stem[r])[0].min() for r in rows])
slope, intercept = np.polyfit(rows, left_edge, 1)
slant_degrees = math.degrees(math.atan(-slope))
stem_bottom = world(slope * (cy + 1.94 * PXU) + intercept, cy + 1.94 * PXU)

def centre_between(first, second, reach):
    d_first = ndi.distance_transform_edt(labels != first)
    d_second = ndi.distance_transform_edt(labels != second)
    between = (~mask) & (d_first < reach) & (d_second < reach) & (np.abs(d_first - d_second) < 1.0)
    by, bx = np.nonzero(between)
    line = []
    for lo in np.arange(bx.min(), bx.max() + 1, 6):
        sel = (bx >= lo) & (bx < lo + 6)
        if sel.any():
            line.append((float(bx[sel].mean()), float(by[sel].mean())))
    width = float(np.median((d_first + d_second)[between])) / PXU
    return line, width


by_name = {c["name"]: c["label"] for c in components}
line_a, width_a = centre_between(by_name["k_stem"], by_name["k_leg"], 16)
line_b, width_b = centre_between(by_name["k_stem"], by_name["e"], 12)
line_a = [p for p in line_a if p[0] < line_b[0][0] - 4]
channel_px = line_a + line_b
ch_pts = np.array(channel_px)
centre_line = [world(px, py) for px, py in channel_px]
gap_width = min(width_a, width_b)
print("channel widths", round(width_a, 3), round(width_b, 3))

hi_size = (W * UP, H * UP)
flood_hi = cv2.resize(flood_ext, hi_size, interpolation=cv2.INTER_LINEAR)
param_hi = cv2.resize(outline_param, hi_size, interpolation=cv2.INTER_NEAREST)
texture = np.dstack([param_hi, flood_hi, sdf_channel])
texture = (texture * 65535).astype(np.uint16)
cv2.imwrite(f"{ROOT}/data/letters.png", texture)

layout = {
    "letters_rect": [world(0, H)[0], world(0, H)[1], world(W, 0)[0], world(W, 0)[1]],
    "letters_bbox": [world(xs.min(), ys.max())[0], world(xs.min(), ys.max())[1],
                     world(xs.max(), ys.min())[0], world(xs.max(), ys.min())[1]],
    "sdf_range": SDF_RANGE,
    "slant_degrees": slant_degrees,
    "stem_left_at_baseline": stem_bottom,
    "components": components,
    "seeds": seeds_world,
    "channel": centre_line,
    "channel_gap": gap_width,
    "x_height_y": world(0, components[2]["y"])[1],
    "outlines": outline_json,
}
with open(f"{ROOT}/data/layout.json", "w") as handle:
    json.dump(layout, handle, indent=1)

debug = cv2.cvtColor((flood_ext * 255).astype(np.uint8), cv2.COLOR_GRAY2BGR)
debug[~mask] = debug[~mask] // 4
for px, py in ch_pts[::3].astype(int):
    cv2.circle(debug, (px, py), 1, (0, 255, 255), -1)
for name, seeds in seeds_world.items():
    for wx, wy in seeds:
        cv2.circle(debug, (int(wx * PXU + cx), int(cy - wy * PXU)), 6, (0, 0, 255), -1)
cv2.imwrite(f"{ROOT}/data/debug-letters.png", debug)
print("bbox", layout["letters_bbox"], "slant", round(slant_degrees, 2), "gap", round(gap_width, 3))
print("x-height y", layout["x_height_y"])
for component in components:
    print(component["name"], component["x"], component["w"], round(component["flood_start"], 3), seeds_world[component["name"]])
print("channel points", len(centre_line), centre_line[0], centre_line[-1])
