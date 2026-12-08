import argparse
import json
import math
import os
import sys

import bmesh
import bpy

ROOT = "D:/kelvin/brand/film"
FPS = 60
DURATION = 8.0
FLOOD_T0, FLOOD_T1 = 4.6, 6.5
OUTLINE_T0, OUTLINE_SPAN = 0.8, 2.2
POUR_DELAY = 1.3
POCKET_T0 = 2.75
BOARD_RECT = (-20.0, -10.0, 20.0, 10.0)
LETTER_DEPTH = 0.13
TRACK_DEPTH = 0.05
DRY_DEPTH = 0.034
CERAMIC = (0.80, 0.80, 0.795, 1.0)
GRAPHITE = (0.07, 0.07, 0.08, 1.0)
INK = (0.50, 0.18, 0.07, 1.0)
PRINT = (0.52, 0.52, 0.53, 1.0)
COPPER = (0.98, 0.52, 0.36, 1.0)
SPARK = (1.0, 0.82, 0.60, 1.0)

CAMERA_KEYS = [
    (0.0, (-9.0, -1.3, 3.6), None, 1.2),
    (1.2, (-8.4, -0.4, 6.0), None, 1.2),
    (3.0, (-3.0, 0.0, 13.0), None, 1.2),
    (4.6, (-0.9, -2.4, 19.0), (-0.9, 0.0, 0.0), 1.2),
    (6.5, (0.3, -3.0, 22.0), (0.3, -0.2, 0.0), 1.4),
    (7.3, (0.15, -1.4, 24.0), (0.15, -0.2, 0.0), 1.6),
    (8.0, (0.0, 0.0, 25.0), None, 1.6),
]
KEY_LIGHT = [(0.0, 0.72), (0.7, 1.0), (8.0, 1.0)]
SWEEP = (6.4, 7.7, -15.0, 15.0)


def frame_of(seconds):
    return seconds * FPS


class Graph:
    def __init__(self, tree):
        self.tree = tree

    def new(self, kind, **props):
        node = self.tree.nodes.new(kind)
        for name, value in props.items():
            setattr(node, name, value)
        return node

    def feed(self, socket, value):
        if isinstance(value, (int, float, tuple)):
            socket.default_value = value
        else:
            self.tree.links.new(value, socket)

    def math(self, operation, *values, clamp=False):
        node = self.new("ShaderNodeMath", operation=operation, use_clamp=clamp)
        for index, value in enumerate(values):
            self.feed(node.inputs[index], value)
        return node.outputs[0]

    def smooth(self, low, high, value):
        node = self.new("ShaderNodeMapRange", interpolation_type="SMOOTHSTEP")
        self.feed(node.inputs["Value"], value)
        self.feed(node.inputs["From Min"], low)
        self.feed(node.inputs["From Max"], high)
        return node.outputs["Result"]

    def fade_out(self, low, high, value):
        return self.math("SUBTRACT", 1.0, self.smooth(low, high, value))

    def mix_color(self, factor, first, second):
        node = self.new("ShaderNodeMix", data_type="RGBA")
        self.feed(node.inputs[0], factor)
        self.feed(node.inputs[6], first)
        self.feed(node.inputs[7], second)
        return node.outputs[2]

    def mix_float(self, factor, first, second):
        node = self.new("ShaderNodeMix", data_type="FLOAT")
        self.feed(node.inputs[0], factor)
        self.feed(node.inputs[2], first)
        self.feed(node.inputs[3], second)
        return node.outputs[0]

    def image(self, path, rect, x, y, interpolation):
        image = bpy.data.images.load(path)
        image.colorspace_settings.name = "Non-Color"
        u = self.math("DIVIDE", self.math("SUBTRACT", x, rect[0]), rect[2] - rect[0])
        v = self.math("DIVIDE", self.math("SUBTRACT", y, rect[1]), rect[3] - rect[1])
        vector = self.new("ShaderNodeCombineXYZ")
        self.feed(vector.inputs[0], u)
        self.feed(vector.inputs[1], v)
        node = self.new("ShaderNodeTexImage", image=image, interpolation=interpolation, extension="CLIP")
        self.tree.links.new(vector.outputs[0], node.inputs["Vector"])
        split = self.new("ShaderNodeSeparateColor")
        self.tree.links.new(node.outputs["Color"], split.inputs[0])
        return split.outputs[0], split.outputs[1], split.outputs[2]

    def animated(self, name, keys):
        node = self.new("ShaderNodeValue", name=name)
        for seconds, value in keys:
            node.outputs[0].default_value = value
            node.outputs[0].keyframe_insert("default_value", frame=frame_of(seconds))
        return node.outputs[0]


def linear_keys(owner):
    for curve in owner.animation_data.action.fcurves:
        for point in curve.keyframe_points:
            point.interpolation = "LINEAR"


HEAT_GAIN = 38.0


def board_material(layout):
    material = bpy.data.materials.new("Board")
    material.use_nodes = True
    material.displacement_method = "BOTH"
    material.cycles.emission_sampling = "NONE"
    tree = material.node_tree
    tree.nodes.clear()
    g = Graph(tree)

    coords = g.new("ShaderNodeTexCoord")
    split = g.new("ShaderNodeSeparateXYZ")
    tree.links.new(coords.outputs["Object"], split.inputs[0])
    x, y = split.outputs[0], split.outputs[1]
    now = g.animated("Time", [(0.0, 0.0), (DURATION, DURATION)])
    first = min(layout["outlines"], key=lambda outline: sum(point[0] for point in outline) / len(outline))[0]
    cursor_x = g.animated("CursorX", [(0.0, -8.1), (0.12, -8.1), (0.76, first[0])])
    cursor_y = g.animated("CursorY", [(0.0, -1.0), (0.12, -1.0), (0.76, first[1])])

    sdf_raw, flood_raw, param_raw = g.image(f"{ROOT}/data/letters.png", layout["letters_rect"], x, y, "Cubic")
    covered_raw, exposed_raw, time_raw = g.image(f"{ROOT}/data/board.png", BOARD_RECT, x, y, "Cubic")
    ink, ink_time_raw, silk = g.image(f"{ROOT}/data/blueprint.png", BOARD_RECT, x, y, "Linear")

    letter_d = g.math("MULTIPLY", g.math("SUBTRACT", sdf_raw, 0.5), 2 * layout["sdf_range"])
    outline_at = g.math("MULTIPLY_ADD", param_raw, OUTLINE_SPAN, OUTLINE_T0)
    outline_age = g.math("SUBTRACT", now, outline_at)
    letter_wall = g.smooth(-0.003, 0.022, letter_d)
    inside = g.math("MAXIMUM", letter_d, 0.0)
    edge_cut = g.math("MULTIPLY", g.smooth(0.0, 0.30, outline_age), g.fade_out(0.035, 0.085, inside))
    floor_cut = g.smooth(0.0, 0.55, g.math("SUBTRACT", g.math("SUBTRACT", now, POCKET_T0), g.math("MULTIPLY", inside, 0.9)))
    letter_cut = g.math("MAXIMUM", edge_cut, floor_cut)
    letter_groove = g.math("MULTIPLY", g.math("MULTIPLY", letter_wall, letter_cut), -LETTER_DEPTH)

    flood_at = g.math("MULTIPLY_ADD", flood_raw, FLOOD_T1 - FLOOD_T0, FLOOD_T0)
    flood_age = g.math("SUBTRACT", now, flood_at)
    letter_rise = g.smooth(0.0, 0.34, flood_age)
    letter_dome = g.smooth(0.0, 0.11, letter_d)
    letter_level = g.math("ADD", LETTER_DEPTH - 0.016, g.math("MULTIPLY", letter_dome, 0.030))
    letter_fill = g.math("MULTIPLY", g.math("MULTIPLY", letter_wall, letter_rise), letter_level)
    letter_metal = g.math("MULTIPLY", g.smooth(-0.001, 0.007, letter_d), g.smooth(0.0, 0.03, flood_age))
    letter_edge = g.math("MULTIPLY", g.fade_out(0.0, 0.10, letter_d), 0.35)
    letter_heat = g.math("MULTIPLY", g.fade_out(0.0, 1.5, g.math("ADD", flood_age, letter_edge)), letter_metal)

    board_at = g.math("MULTIPLY", time_raw, 10.0)
    board_age = g.math("SUBTRACT", now, board_at)
    track_cut = g.smooth(0.0, 0.14, board_age)
    exposed_d = g.math("MULTIPLY", g.math("SUBTRACT", exposed_raw, 0.5), 0.3)
    covered_d = g.math("MULTIPLY", g.math("SUBTRACT", covered_raw, 0.5), 0.3)
    exposed_wall = g.smooth(-0.002, 0.014, exposed_d)
    covered_wall = g.smooth(-0.003, 0.012, covered_d)
    exposed_groove = g.math("MULTIPLY", g.math("MULTIPLY", exposed_wall, track_cut), -TRACK_DEPTH)
    covered_groove = g.math("MULTIPLY", g.math("MULTIPLY", covered_wall, track_cut), -DRY_DEPTH)
    pour_age = g.math("SUBTRACT", board_age, POUR_DELAY)
    track_rise = g.smooth(0.0, 0.16, pour_age)
    track_level = g.math("ADD", TRACK_DEPTH - 0.010, g.math("MULTIPLY", g.smooth(0.0, 0.05, exposed_d), 0.014))
    track_fill = g.math("MULTIPLY", g.math("MULTIPLY", exposed_wall, track_rise), track_level)
    exposed_metal = g.math("MULTIPLY", g.smooth(-0.001, 0.006, exposed_d), g.smooth(0.0, 0.02, pour_age))
    exposed_heat = g.math("MULTIPLY", g.fade_out(0.0, 1.4, pour_age), exposed_metal)
    cut_head = g.math("MULTIPLY", g.math("MULTIPLY", g.fade_out(0.0, 0.10, board_age), g.smooth(0.0, 0.02, board_age)),
                      g.math("MAXIMUM", exposed_wall, covered_wall))

    metal = g.math("MAXIMUM", letter_metal, exposed_metal)
    heat = g.math("MAXIMUM", letter_heat, exposed_heat)
    groove = g.math("MINIMUM", g.math("MINIMUM", letter_groove, exposed_groove), covered_groove)
    height = g.math("ADD", groove, g.math("MAXIMUM", letter_fill, track_fill))

    paper_out = g.fade_out(4.0, 5.2, now)
    ink_on = g.smooth(0.0, 0.08, g.math("SUBTRACT", now, g.math("MULTIPLY", ink_time_raw, 10.0)))
    ink_mark = g.math("MULTIPLY", g.math("MULTIPLY", ink, ink_on), g.math("MULTIPLY", paper_out, 0.85))
    pencil_age = g.math("ADD", outline_age, 0.28)
    outline_band = g.fade_out(0.008, 0.020, g.math("ABSOLUTE", g.math("ADD", letter_d, 0.012)))
    outline_mark = g.math("MULTIPLY", g.math("MULTIPLY", outline_band, g.smooth(0.0, 0.03, pencil_age)), g.fade_out(0.0, 0.2, outline_age))
    mill_tip = g.math("MULTIPLY", g.math("MULTIPLY", g.fade_out(0.0, 0.10, outline_age), g.smooth(0.0, 0.02, outline_age)),
                      g.fade_out(0.0, 0.03, g.math("ABSOLUTE", letter_d)))
    cross = g.math("MAXIMUM", g.fade_out(0.009, 0.017, g.math("ABSOLUTE", g.math("SUBTRACT", x, cursor_x))),
                   g.fade_out(0.009, 0.017, g.math("ABSOLUTE", g.math("SUBTRACT", y, cursor_y))))
    cross_mark = g.math("MULTIPLY", cross, g.math("MULTIPLY", g.smooth(0.02, 0.16, now), g.fade_out(0.85, 1.3, now)))
    cell_x = g.math("SUBTRACT", g.math("FRACT", g.math("ADD", g.math("MULTIPLY", x, 2.0), 0.5)), 0.5)
    cell_y = g.math("SUBTRACT", g.math("FRACT", g.math("ADD", g.math("MULTIPLY", y, 2.0), 0.5)), 0.5)
    dot_distance = g.math("MULTIPLY", g.math("SQRT", g.math("ADD", g.math("POWER", cell_x, 2.0), g.math("POWER", cell_y, 2.0))), 0.5)
    reach = g.math("SQRT", g.math("ADD", g.math("POWER", x, 2.0), g.math("POWER", y, 2.0)))
    grid_mark = g.math("MULTIPLY", g.math("MULTIPLY", g.fade_out(0.012, 0.022, dot_distance), g.fade_out(11.0, 24.0, reach)),
                       g.math("MULTIPLY", g.smooth(0.0, 0.5, now), g.math("MULTIPLY", paper_out, 0.55)))
    flat = g.smooth(-0.004, -0.0005, groove)
    graphite = g.math("MULTIPLY", g.math("MAXIMUM", g.math("MAXIMUM", ink_mark, outline_mark), grid_mark), flat, clamp=True)
    copper_ink = g.math("MULTIPLY", cross_mark, 0.9, clamp=True)

    spark = g.new("ShaderNodeEmission")
    g.feed(spark.inputs["Color"], SPARK)
    g.feed(spark.inputs["Strength"], g.math("MULTIPLY", g.math("ADD", mill_tip, cut_head), 1.4))

    grain = g.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = 70.0
    grain.inputs["Detail"].default_value = 4.0
    tree.links.new(coords.outputs["Object"], grain.inputs["Vector"])
    cloud = g.new("ShaderNodeTexNoise")
    cloud.inputs["Scale"].default_value = 0.6
    cloud.inputs["Detail"].default_value = 2.0
    tree.links.new(coords.outputs["Object"], cloud.inputs["Vector"])
    stretch = g.new("ShaderNodeMapping")
    stretch.inputs["Scale"].default_value = (2.0, 260.0, 1.0)
    tree.links.new(coords.outputs["Object"], stretch.inputs["Vector"])
    brushed = g.new("ShaderNodeTexNoise")
    brushed.inputs["Scale"].default_value = 1.0
    brushed.inputs["Detail"].default_value = 2.0
    tree.links.new(stretch.outputs[0], brushed.inputs["Vector"])
    ripple = g.new("ShaderNodeTexNoise")
    ripple.inputs["Scale"].default_value = 1.1
    ripple.inputs["Detail"].default_value = 1.0
    drift = g.new("ShaderNodeCombineXYZ")
    g.feed(drift.inputs[0], x)
    g.feed(drift.inputs[1], y)
    g.feed(drift.inputs[2], g.math("MULTIPLY", now, 0.5))
    tree.links.new(drift.outputs[0], ripple.inputs["Vector"])
    glow = g.mix_color(g.smooth(0.90, 1.0, heat), g.mix_color(g.smooth(0.0, 0.6, heat), (0.75, 0.07, 0.01, 1.0), (1.0, 0.24, 0.025, 1.0)), (1.0, 0.36, 0.05, 1.0))
    swirl = g.math("ADD", 0.80, g.math("MULTIPLY", ripple.outputs["Fac"], 0.40))
    hot = g.new("ShaderNodeEmission")
    g.feed(hot.inputs["Color"], glow)
    g.feed(hot.inputs["Strength"], g.math("MULTIPLY", g.math("MULTIPLY", g.math("POWER", heat, 1.6), swirl), HEAT_GAIN))

    print_on = g.math("MULTIPLY", g.math("MULTIPLY", g.smooth(0.45, 0.55, silk), g.smooth(2.7, 3.1, now)), flat)
    tone = g.mix_color(g.math("MULTIPLY", cloud.outputs["Fac"], 0.10), CERAMIC, (0.74, 0.74, 0.745, 1.0))
    marked = g.mix_color(copper_ink, g.mix_color(graphite, g.mix_color(print_on, tone, PRINT), GRAPHITE), INK)
    surface_color = g.mix_color(metal, marked, g.mix_color(g.smooth(0.0, 0.7, heat), COPPER, (0.30, 0.07, 0.02, 1.0)))
    ceramic_rough = g.math("ADD", 0.74, g.math("MULTIPLY", grain.outputs["Fac"], 0.08))
    copper_rough = g.mix_float(g.smooth(0.0, 0.5, heat), g.math("ADD", 0.17, g.math("MULTIPLY", brushed.outputs["Fac"], 0.13)), 0.07)
    roughness = g.mix_float(metal, ceramic_rough, copper_rough)
    molten = g.math("MULTIPLY", g.math("MULTIPLY", ripple.outputs["Fac"], g.smooth(0.0, 0.6, heat)), 0.008)
    relief = g.mix_float(metal, g.math("MULTIPLY", grain.outputs["Fac"], 0.0025), g.math("ADD", g.math("MULTIPLY", brushed.outputs["Fac"], 0.002), molten))
    bump = g.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.5
    g.feed(bump.inputs["Height"], relief)

    surface = g.new("ShaderNodeBsdfPrincipled")
    g.feed(surface.inputs["Base Color"], surface_color)
    g.feed(surface.inputs["Metallic"], metal)
    g.feed(surface.inputs["Roughness"], roughness)
    g.feed(surface.inputs["Specular IOR Level"], g.mix_float(metal, 0.14, 0.5))
    tree.links.new(bump.outputs[0], surface.inputs["Normal"])
    lit = g.new("ShaderNodeAddShader")
    tree.links.new(surface.outputs[0], lit.inputs[0])
    tree.links.new(spark.outputs[0], lit.inputs[1])
    total = g.new("ShaderNodeAddShader")
    tree.links.new(lit.outputs[0], total.inputs[0])
    tree.links.new(hot.outputs[0], total.inputs[1])
    lift = g.new("ShaderNodeDisplacement")
    lift.inputs["Midlevel"].default_value = 0.0
    lift.inputs["Scale"].default_value = 1.0
    g.feed(lift.inputs["Height"], height)
    output = g.new("ShaderNodeOutputMaterial")
    tree.links.new(total.outputs[0], output.inputs["Surface"])
    tree.links.new(lift.outputs[0], output.inputs["Displacement"])
    linear_keys(tree)
    return material


def build_board(layout, dicing):
    mesh = bpy.data.meshes.new("Board")
    size = 70.0
    mesh.from_pydata([(-size, -size, 0), (size, -size, 0), (size, size, 0), (-size, size, 0)], [], [(0, 1, 2, 3)])
    board = bpy.data.objects.new("Board", mesh)
    bpy.context.collection.objects.link(board)
    modifier = board.modifiers.new("Dice", "SUBSURF")
    modifier.subdivision_type = "SIMPLE"
    board.cycles.use_adaptive_subdivision = True
    board.cycles.dicing_rate = dicing
    mesh.materials.append(board_material(layout))


def area_light(name, location, target, size, size_y, color, energy, keys=KEY_LIGHT):
    data = bpy.data.lights.new(name, "AREA")
    data.shape = "RECTANGLE"
    data.size, data.size_y = size, size_y
    data.color = color
    light = bpy.data.objects.new(name, data)
    light.location = location
    dx, dy, dz = target[0] - location[0], target[1] - location[1], location[2] - target[2]
    light.rotation_euler = (math.atan2(math.hypot(dx, dy), dz), 0.0, math.atan2(-dx, dy))
    light.visible_camera = False
    light.visible_glossy = name == "Sweep"
    bpy.context.collection.objects.link(light)
    for seconds, level in keys:
        data.energy = energy * level
        data.keyframe_insert("energy", frame=frame_of(seconds))
    return light


def build_cards():
    mesh = bpy.data.meshes.new("Cards")
    size = 260.0
    mesh.from_pydata([(-size, -size, 0), (size, -size, 0), (size, size, 0), (-size, size, 0)], [], [(0, 3, 2, 1)])
    cards = bpy.data.objects.new("Cards", mesh)
    cards.location = (0.0, 0.0, 42.0)
    bpy.context.collection.objects.link(cards)
    cards.visible_camera = False
    cards.visible_diffuse = False
    cards.visible_shadow = False
    cards.visible_transmission = False
    cards.visible_volume_scatter = False
    material = bpy.data.materials.new("Cards")
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    g = Graph(tree)
    coords = g.new("ShaderNodeTexCoord")
    split = g.new("ShaderNodeSeparateXYZ")
    tree.links.new(coords.outputs["Object"], split.inputs[0])
    along = g.math("ADD", g.math("MULTIPLY", split.outputs[0], 0.80), g.math("MULTIPLY", split.outputs[1], 0.60))
    wave = g.math("MULTIPLY_ADD", g.math("SINE", g.math("MULTIPLY", along, 0.21)), 0.5, 0.5)
    fine = g.math("MULTIPLY_ADD", g.math("SINE", g.math("MULTIPLY_ADD", along, 0.83, 1.3)), 0.5, 0.5)
    level = g.math("ADD", g.math("MULTIPLY", g.smooth(0.30, 0.86, wave), 1.05), g.math("MULTIPLY", g.smooth(0.82, 0.98, fine), 0.5))
    glow = g.new("ShaderNodeEmission")
    g.feed(glow.inputs["Color"], (1.0, 0.99, 0.97, 1.0))
    g.feed(glow.inputs["Strength"], g.math("ADD", level, 0.22))
    output = g.new("ShaderNodeOutputMaterial")
    tree.links.new(glow.outputs[0], output.inputs["Surface"])
    material.cycles.emission_sampling = "NONE"
    mesh.materials.append(material)


def build_lights(args):
    area_light("Key", (-30.0, 20.0, 24.0), (0.0, 0.0, 0.0), 30.0, 20.0, (1.0, 0.985, 0.96), 17000 * args.key)
    area_light("Fill", (22.0, -24.0, 16.0), (0.0, 0.0, 0.0), 40.0, 30.0, (0.93, 0.96, 1.0), 1500 * args.key)
    build_cards()
    bar = area_light("Sweep", (SWEEP[2], 0.0, 6.0), (SWEEP[2], 0.0, 0.0), 0.9, 34.0, (1.0, 0.97, 0.92), 170 * args.key,
                     [(SWEEP[0] - 0.05, 0), (SWEEP[0], 1), (SWEEP[1], 1), (SWEEP[1] + 0.1, 0)])
    bar.rotation_euler = (0.0, 0.0, 0.0)
    bar.visible_diffuse = False
    for seconds, position in ((SWEEP[0], SWEEP[2]), (SWEEP[1], SWEEP[3])):
        bar.location.x = position
        bar.keyframe_insert("location", index=0, frame=frame_of(seconds))
    linear_keys(bar)
    world = bpy.data.worlds.new("World")
    world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (0.80, 0.80, 0.81, 1.0)
    g = Graph(world.node_tree)
    path = g.new("ShaderNodeLightPath")
    g.feed(background.inputs["Strength"], g.mix_float(path.outputs["Is Camera Ray"], args.world, args.backdrop))
    bpy.context.scene.world = world


def build_camera():
    data = bpy.data.cameras.new("Camera")
    data.lens = 32.0
    data.sensor_width = 36.0
    data.clip_start = 0.05
    data.clip_end = 400.0
    camera = bpy.data.objects.new("Camera", data)
    bpy.context.collection.objects.link(camera)
    bpy.context.scene.camera = camera
    focus = bpy.data.objects.new("Focus", None)
    bpy.context.collection.objects.link(focus)
    data.dof.use_dof = True
    data.dof.focus_object = focus
    data.dof.aperture_blades = 7
    for seconds, location, target, fstop in CAMERA_KEYS:
        frame = frame_of(seconds)
        aim = target or (location[0], location[1], 0.0)
        dx, dy, dz = aim[0] - location[0], aim[1] - location[1], location[2] - aim[2]
        tilt = math.atan2(math.hypot(dx, dy), dz)
        yaw = math.atan2(-dx, dy) if target else 0.0
        camera.location = location
        camera.rotation_euler = (tilt, 0.0, yaw)
        camera.keyframe_insert("location", frame=frame)
        camera.keyframe_insert("rotation_euler", frame=frame)
        focus.location = aim
        focus.keyframe_insert("location", frame=frame)
        data.dof.aperture_fstop = fstop
        data.dof.keyframe_insert("aperture_fstop", frame=frame)


def build_compositor():
    scene = bpy.context.scene
    scene.use_nodes = True
    tree = scene.node_tree
    tree.nodes.clear()
    layers = tree.nodes.new("CompositorNodeRLayers")
    bloom = tree.nodes.new("CompositorNodeGlare")
    bloom.glare_type = "FOG_GLOW"
    bloom.quality = "HIGH"
    bloom.threshold = 1.0
    bloom.size = 7
    bloom.mix = -0.72
    lens = tree.nodes.new("CompositorNodeLensdist")
    lens.inputs[1].default_value = 0.006
    lens.inputs[2].default_value = 0.010
    lens.use_fit = True
    output = tree.nodes.new("CompositorNodeComposite")
    tree.links.new(layers.outputs["Image"], bloom.inputs[0])
    tree.links.new(bloom.outputs[0], lens.inputs["Image"])
    tree.links.new(lens.outputs[0], output.inputs["Image"])


def configure_render(args):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    preferences = bpy.context.preferences.addons["cycles"].preferences
    preferences.compute_device_type = "OPTIX"
    preferences.get_devices()
    for device in preferences.devices:
        device.use = device.type == "OPTIX"
    cycles = scene.cycles
    cycles.device = "GPU"
    cycles.feature_set = "EXPERIMENTAL"
    cycles.samples = args.samples
    cycles.use_adaptive_sampling = True
    cycles.adaptive_threshold = 0.02
    cycles.use_denoising = True
    cycles.denoiser = "OPENIMAGEDENOISE"
    cycles.max_bounces = 6
    cycles.volume_bounces = 0
    cycles.caustics_reflective = False
    cycles.caustics_refractive = False
    cycles.sample_clamp_indirect = 6.0
    cycles.offscreen_dicing_scale = 6.0
    scene.render.fps = FPS
    scene.frame_start, scene.frame_end = 0, int(DURATION * FPS)
    scene.render.resolution_x, scene.render.resolution_y = 1920, args.height
    scene.render.resolution_percentage = args.scale
    scene.render.use_motion_blur = not args.no_blur
    scene.render.motion_blur_shutter = 0.5
    scene.render.use_persistent_data = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.view_settings.view_transform = args.view
    scene.view_settings.look = args.look
    scene.view_settings.exposure = args.exposure


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--frames", default="")
    parser.add_argument("--range", nargs=3, type=int)
    parser.add_argument("--scale", type=int, default=100)
    parser.add_argument("--samples", type=int, default=96)
    parser.add_argument("--dicing", type=float, default=1.0)
    parser.add_argument("--exposure", type=float, default=0.0)
    parser.add_argument("--key", type=float, default=1.0)
    parser.add_argument("--world", type=float, default=0.50)
    parser.add_argument("--backdrop", type=float, default=0.95)
    parser.add_argument("--view", default="Standard")
    parser.add_argument("--heat", type=float, default=1.5)
    parser.add_argument("--look", default="None")
    parser.add_argument("--height", type=int, default=1200)
    parser.add_argument("--out", default=f"{ROOT}/out/stills")
    parser.add_argument("--no-blur", action="store_true")
    parser.add_argument("--save-blend", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    global HEAT_GAIN
    HEAT_GAIN = args.heat

    bpy.ops.wm.read_factory_settings(use_empty=True)
    layout = json.load(open(f"{ROOT}/data/layout.json"))
    configure_render(args)
    build_board(layout, args.dicing)
    build_lights(args)
    build_camera()
    build_compositor()
    if args.save_blend:
        bpy.ops.wm.save_as_mainfile(filepath=f"{ROOT}/out/kelvin-intro.blend")

    frames = [int(v) for v in args.frames.split(",") if v]
    if args.range:
        frames += list(range(args.range[0], args.range[1] + 1, args.range[2]))
    os.makedirs(args.out, exist_ok=True)
    scene = bpy.context.scene
    for frame in frames:
        path = f"{args.out}/f_{frame:04d}.png"
        if os.path.exists(path):
            continue
        scene.frame_set(frame)
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print(f"RENDERED {frame}", flush=True)


main()
