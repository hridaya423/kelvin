import json
import math

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = "D:/kelvin/brand/film"
BW, BH = 8192, 4096
X0, Y0, X1, Y1 = -20.0, -10.0, 20.0, 10.0
BPXU = BW / (X1 - X0)
SDF_RANGE = 0.15
FLOOD_T0, FLOOD_T1 = 4.6, 7.3

layout = json.load(open(f"{ROOT}/data/layout.json"))


def px(point):
    return ((point[0] - X0) * BPXU, (Y1 - point[1]) * BPXU)


def ipx(point):
    x, y = px(point)
    return (int(round(x)), int(round(y)))


covered = np.zeros((BH, BW), np.uint8)
exposed = np.zeros((BH, BW), np.uint8)
drawn_time = np.full((BH, BW), -1.0, np.float32)


def path_length(points):
    return sum(math.dist(a, b) for a, b in zip(points, points[1:]))


def draw_track(points, width, start, speed, target):
    thickness = max(1, int(round(width * BPXU)))
    travelled = 0.0
    for a, b in zip(points, points[1:]):
        length = math.dist(a, b)
        pieces = max(1, int(length / 0.03))
        for index in range(pieces):
            p = (a[0] + (b[0] - a[0]) * index / pieces, a[1] + (b[1] - a[1]) * index / pieces)
            q = (a[0] + (b[0] - a[0]) * (index + 1) / pieces, a[1] + (b[1] - a[1]) * (index + 1) / pieces)
            when = start + (travelled + length * index / pieces) / speed
            cv2.line(target, ipx(p), ipx(q), 255, thickness, cv2.LINE_8)
            cv2.line(drawn_time, ipx(p), ipx(q), when / 10.0, thickness + 8, cv2.LINE_8)
        travelled += length
    return start + travelled / speed


def draw_disc(centre, radius, when):
    cv2.circle(exposed, ipx(centre), int(round(radius * BPXU)), 255, -1, cv2.LINE_8)
    cv2.circle(drawn_time, ipx(centre), int(round(radius * BPXU)) + 5, when / 10.0, -1, cv2.LINE_8)


def draw_pad(centre, width, height, when):
    a = ipx((centre[0] - width / 2, centre[1] + height / 2))
    b = ipx((centre[0] + width / 2, centre[1] - height / 2))
    cv2.rectangle(exposed, a, b, 255, -1)
    cv2.rectangle(drawn_time, (a[0] - 5, a[1] - 5), (b[0] + 5, b[1] + 5), when / 10.0, -1)


def offset_polyline(points, distance):
    normals = []
    for a, b in zip(points, points[1:]):
        length = math.dist(a, b)
        normals.append((-(b[1] - a[1]) / length, (b[0] - a[0]) / length))
    result = []
    for index, point in enumerate(points):
        first = normals[max(index - 1, 0)]
        second = normals[min(index, len(normals) - 1)]
        scale = distance / (1 + first[0] * second[0] + first[1] * second[1])
        result.append((point[0] + (first[0] + second[0]) * scale, point[1] + (first[1] + second[1]) * scale))
    return result


def draw_bus(centre_path, count, pitch, width, start, speed, stagger, end_vias=True):
    for index in range(count):
        path = offset_polyline(centre_path, (index - (count - 1) / 2) * pitch)
        begin = start + index * stagger
        finish = draw_track(path, width, begin, speed, covered)
        if end_vias:
            if X0 < path[0][0] < X1:
                draw_disc(path[0], 0.085, begin)
            if X0 < path[-1][0] < X1:
                draw_disc(path[-1], 0.085, finish)


targets = []
for name in ("k_stem", "k_leg", "e", "l", "v", "in"):
    component = next(c for c in layout["components"] if c["name"] == name)
    arrive = FLOOD_T0 + component["flood_start"] * (FLOOD_T1 - FLOOD_T0)
    for seed in layout["seeds"][name]:
        targets.append((seed[0], seed[1], arrive))
targets.sort()
PAD_Y = -6.4
pads_x = [(-1.75 + 0.5 * index) for index in range(len(targets))]
left = [i for i, target in enumerate(targets) if target[0] < pads_x[i]]
right = [i for i in range(len(targets)) if i not in left]
CHAMFER = 0.25
FEED_SPEED = 6.5
feeders = []
for rank, index in enumerate(left):
    feeders.append((index, -5.7 + 0.3 * rank, -1))
for rank, index in enumerate(reversed(right)):
    feeders.append((index, -5.7 + 0.3 * rank, 1))
for index, lane, side in feeders:
    tx, ty, arrive = targets[index]
    xp = pads_x[index]
    path = [(xp, PAD_Y), (xp, lane - CHAMFER), (xp + side * CHAMFER, lane), (tx - side * CHAMFER, lane),
            (tx, lane + CHAMFER), (tx, ty + 0.2)]
    start = arrive - path_length(path) / FEED_SPEED
    draw_track(path, 0.09, start, FEED_SPEED, covered)

chip_time = 2.7
for xp in pads_x:
    draw_pad((xp, PAD_Y - 0.1), 0.26, 0.5, chip_time)
    draw_pad((xp, PAD_Y - 2.4), 0.26, 0.5, chip_time)
    draw_track([(xp, PAD_Y - 2.55), (xp, PAD_Y - 3.0 - 0.12 * (xp % 1.0))], 0.07, chip_time + 0.2, 4.0, covered)
    draw_disc((xp, PAD_Y - 3.0 - 0.12 * (xp % 1.0)), 0.085, chip_time + 0.35)
for row in range(4):
    yp = PAD_Y - 0.7 - 0.4 * row
    for side in (-1, 1):
        draw_pad((side * 2.45, yp), 0.5, 0.22, chip_time)
        reach = 3.3 + 0.35 * row
        draw_track([(side * 2.6, yp), (side * reach, yp), (side * (reach + 0.5), yp - 0.5)], 0.07,
                   chip_time + 0.2, 5.0, covered)
        draw_disc((side * (reach + 0.5), yp - 0.5), 0.085, chip_time + 0.5)

channel = layout["channel"]
entry = channel[0]
hero = [(-12.6, entry[1] - 1.5), (entry[0] - 1.5, entry[1] - 1.5)] + [tuple(p) for p in channel[::2]] + [tuple(channel[-1])]
leave = channel[-1]
hero += [(leave[0] + 1.85, leave[1] + 1.85), (-1.1, leave[1] + 1.85)]
HERO_SPEED = 7.5
hero_start = 2.9
draw_disc(hero[0], 0.11, hero_start)
hero_end = draw_track(hero, 0.05, hero_start, HERO_SPEED, exposed)
draw_disc(hero[-1], 0.11, hero_end)

draw_bus([(-20.5, 5.2), (-8.0, 5.2), (-6.8, 6.4), (5.0, 6.4), (6.5, 4.9), (20.5, 4.9)], 9, 0.22, 0.08, 3.0, 22.0, 0.03)
draw_bus([(-20.5, 8.3), (-2.0, 8.3), (-1.2, 9.1), (20.5, 9.1)], 5, 0.22, 0.08, 3.2, 22.0, 0.04)
draw_bus([(2.2, 3.5), (9.0, 3.5), (9.6, 2.9), (13.5, 2.9), (14.4, 3.8), (20.5, 3.8)], 4, 0.22, 0.08, 3.4, 16.0, 0.05)
draw_bus([(-20.5, 3.4), (-14.5, 3.4), (-13.6, 2.5), (-11.4, 2.5)], 3, 0.22, 0.08, 3.3, 14.0, 0.05)
draw_bus([(-20.5, -7.6), (-13.0, -7.6), (-12.2, -8.4), (-5.2, -8.4)], 6, 0.22, 0.08, 3.1, 18.0, 0.04)
draw_bus([(5.2, -8.2), (11.0, -8.2), (11.9, -7.3), (20.5, -7.3)], 6, 0.22, 0.08, 3.1, 18.0, 0.04)
draw_bus([(11.2, -1.2), (14.5, -1.2), (15.3, -2.0), (20.5, -2.0)], 3, 0.22, 0.08, 3.6, 12.0, 0.05)
draw_bus([(-20.5, -0.6), (-15.2, -0.6), (-14.4, 0.2), (-11.6, 0.2)], 3, 0.22, 0.08, 3.5, 12.0, 0.05)

passives = [(-15.6, -4.6), (-13.2, -5.4), (13.4, -4.8), (15.8, -4.0), (-16.5, 1.6), (16.6, 1.2), (-9.0, 7.9), (9.5, 7.8),
            (-17.0, -2.6), (17.4, -5.6)]
for index, (qx, qy) in enumerate(passives):
    when = 2.8 + 0.05 * index
    draw_pad((qx - 0.3, qy), 0.34, 0.42, when)
    draw_pad((qx + 0.3, qy), 0.34, 0.42, when)

metal = cv2.bitwise_or(covered, exposed)
any_drawn = drawn_time >= 0
_, nearest = cv2.distanceTransformWithLabels((~any_drawn).astype(np.uint8), cv2.DIST_L2, cv2.DIST_MASK_5,
                                             labelType=cv2.DIST_LABEL_PIXEL)
lookup = np.zeros(nearest.max() + 1, np.float32)
lookup[nearest[any_drawn]] = drawn_time[any_drawn]
time_channel = lookup[nearest]


def signed_distance(binary):
    solid = (binary > 0).astype(np.uint8)
    inside = cv2.distanceTransform(solid, cv2.DIST_L2, cv2.DIST_MASK_PRECISE)
    outside = cv2.distanceTransform(1 - solid, cv2.DIST_L2, cv2.DIST_MASK_PRECISE)
    return np.clip(0.5 + ((inside - outside) / BPXU) / (2 * SDF_RANGE), 0, 1)


board = np.dstack([time_channel, signed_distance(exposed), signed_distance(covered)])
cv2.imwrite(f"{ROOT}/data/board.png", (board * 65535).astype(np.uint16))

ink = Image.new("L", (BW, BH), 0)
ink_time = Image.new("L", (BW, BH), 0)
silk = Image.new("L", (BW, BH), 0)
pen, pen_time, pen_silk = ImageDraw.Draw(ink), ImageDraw.Draw(ink_time), ImageDraw.Draw(silk)
font = ImageFont.truetype("C:/Windows/Fonts/CascadiaMono.ttf", 46)
small = ImageFont.truetype("C:/Windows/Fonts/CascadiaMono.ttf", 32)


def stroke(a, b, start, duration, width=3, dash=None, level=255):
    length = math.dist(a, b)
    pieces = max(1, int(length / 0.05))
    for index in range(pieces):
        if dash and (index * 0.05) % dash > dash * 0.55:
            continue
        p = (a[0] + (b[0] - a[0]) * index / pieces, a[1] + (b[1] - a[1]) * index / pieces)
        q = (a[0] + (b[0] - a[0]) * (index + 1) / pieces, a[1] + (b[1] - a[1]) * (index + 1) / pieces)
        when = start + duration * index / pieces
        pen.line([px(p), px(q)], fill=level, width=width)
        pen_time.line([px(p), px(q)], fill=int(when / 10.0 * 255), width=width + 6)


def label(text, anchor_point, when, face=small, anchor="lm", level=200):
    pen.text(px(anchor_point), text, font=face, fill=level, anchor=anchor)
    box = pen.textbbox(px(anchor_point), text, font=face, anchor=anchor)
    pen_time.rectangle([box[0] - 6, box[1] - 6, box[2] + 6, box[3] + 6], fill=int(when / 10.0 * 255))


bx0, by0, bx1, by1 = layout["letters_bbox"]
x_height = layout["x_height_y"]
slant = math.tan(math.radians(layout["slant_degrees"]))
for row, (guide_y, name) in enumerate(((by0, "baseline"), (x_height, "x-height"), (by1, "ascender"))):
    stroke((bx0 - 2.2, guide_y), (bx1 + 1.4, guide_y), 1.0 + 0.12 * row, 0.9, width=2, dash=0.3, level=150)
    label(name, (bx0 - 2.3, guide_y), 1.3 + 0.12 * row, anchor="rm", level=170)
stem_x = layout["stem_left_at_baseline"][0]
for base_x, delay in ((stem_x, 0.0), (bx1 + 0.02 - (by1 - by0) * slant, 0.5)):
    stroke((base_x - 0.6 * slant, by0 - 0.6), (base_x + (by1 - by0 + 0.7) * slant, by1 + 0.7), 1.25 + delay, 0.5, width=2, level=150)
label(f"{layout['slant_degrees']:.1f}\u00b0", (stem_x + (by1 - by0 + 0.75) * slant + 0.12, by1 + 0.62), 1.7, level=220)

dim_y = by0 - 0.85
stroke((bx0, dim_y), (bx1, dim_y), 1.9, 0.7, width=3)
for edge_x in (bx0, bx1):
    stroke((edge_x, by0 - 0.2), (edge_x, dim_y - 0.2), 1.85, 0.2, width=2, level=170)
    stroke((edge_x - 0.12, dim_y - 0.12), (edge_x + 0.12, dim_y + 0.12), 2.0, 0.1, width=3)
label(f"{bx1 - bx0:.2f} mm", ((bx0 + bx1) / 2, dim_y - 0.28), 2.4, face=font, anchor="mm", level=235)
dim_x = bx1 + 0.85
stroke((dim_x, by0), (dim_x, by1), 2.1, 0.4, width=3)
for edge_y in (by0, by1):
    stroke((bx1 + 0.2, edge_y), (dim_x + 0.2, edge_y), 2.05, 0.2, width=2, level=170)
    stroke((dim_x - 0.12, edge_y - 0.12), (dim_x + 0.12, edge_y + 0.12), 2.2, 0.1, width=3)
label(f"{by1 - by0:.2f} mm", (dim_x + 0.3, (by0 + by1) / 2), 2.5, face=font, level=235)
label("F.Cu", (bx0, by1 + 0.62), 1.5, face=font, level=235)
for corner in ((bx0, by0), (bx0, by1), (bx1, by0), (bx1, by1)):
    stroke((corner[0] - 0.18, corner[1]), (corner[0] + 0.18, corner[1]), 1.1, 0.05, width=3)
    stroke((corner[0], corner[1] - 0.18), (corner[0], corner[1] + 0.18), 1.1, 0.05, width=3)

chip_a, chip_b = px((-2.0, PAD_Y - 0.55)), px((2.0, PAD_Y - 1.95))
pen_silk.rectangle([chip_a, chip_b], outline=255, width=5)
dot = px((-1.7, PAD_Y - 0.85))
pen_silk.ellipse([dot[0] - 14, dot[1] - 14, dot[0] + 14, dot[1] + 14], fill=255)
pen_silk.text(px((0.0, PAD_Y - 1.25)), "U1", font=font, fill=255, anchor="mm")
for index, (qx, qy) in enumerate(passives):
    a, b = px((qx - 0.62, qy + 0.34)), px((qx + 0.62, qy - 0.34))
    pen_silk.rectangle([a, b], outline=255, width=4)
    pen_silk.text(px((qx, qy + 0.55)), f"C{index + 1}", font=small, fill=255, anchor="mm")

paper = np.dstack([np.asarray(silk), np.asarray(ink_time), np.asarray(ink)])
cv2.imwrite(f"{ROOT}/data/blueprint.png", paper)

preview = np.zeros((BH, BW, 3), np.uint8)
preview[covered > 0] = (90, 70, 40)
preview[exposed > 0] = (60, 160, 255)
preview[np.asarray(ink) > 0] = (255, 220, 120)
preview[np.asarray(silk) > 0] = (230, 230, 230)
letters = cv2.imread(f"{ROOT}/data/letters.png", cv2.IMREAD_UNCHANGED)
lx0, ly0, lx1, ly1 = layout["letters_rect"]
a, b = ipx((lx0, ly1)), ipx((lx1, ly0))
solid = cv2.resize(letters[:, :, 2], (b[0] - a[0], b[1] - a[1])) > 32767
region = preview[a[1]:b[1], a[0]:b[0]]
region[solid & (region.sum(axis=2) == 0)] = (40, 110, 200)
cv2.imwrite(f"{ROOT}/data/debug-board.png", cv2.resize(preview, (2048, 1024), interpolation=cv2.INTER_AREA))
print("hero end", round(hero_end, 2), "feeders", len(feeders), "left", left, "right", right)
