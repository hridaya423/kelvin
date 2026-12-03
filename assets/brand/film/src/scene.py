import argparse
import json
import math
import os
import random
import sys

import bmesh
import bpy

ROOT = "D:/kelvin/brand/film"
FPS = 60
DURATION = 10.0
FLOOD_T0, FLOOD_T1 = 4.6, 7.3
OUTLINE_T0, OUTLINE_SPAN = 1.2, 1.9
BOARD_RECT = (-20.0, -10.0, 20.0, 10.0)
COPPER_HEIGHT = 0.075
COLD = (0.10, 0.45, 1.0, 1.0)
COPPER = (0.97, 0.46, 0.22, 1.0)
MASK_DARK = (0.006, 0.010, 0.018, 1.0)
MASK_OVER_COPPER = (0.018, 0.032, 0.056, 1.0)
SILK = (0.62, 0.66, 0.70, 1.0)

CAMERA_KEYS = [
    (0.0, (-9.0, -1.3, 3.6), None, 1.2),
    (1.2, (-8.4, -0.4, 6.0), None, 1.2),
    (3.0, (-3.0, 0.0, 13.0), None, 1.2),
    (3.7, (-9.5, -3.6, 7.0), (-5.5, -0.2, 0.0), 0.8),
    (4.4, (-12.5, -5.2, 2.1), (-6.0, -0.3, 0.0), 0.45),
    (5.9, (-7.5, -8.2, 2.3), (-0.5, -0.5, 0.0), 0.45),
    (7.0, (2.5, -10.5, 3.2), (3.5, -0.3, 0.0), 0.5),
    (8.4, (1.5, -14.5, 9.0), (0.3, -0.5, 0.0), 0.9),
    (10.0, (0.0, 0.0, 25.0), None, 1.6),
]
HORIZON_LIGHT = [(0.0, 0), (3.0, 0), (4.4, 13000), (8.4, 13000), (10.0, 4500)]
SKY_LIGHT = [(0.0, 0), (3.0, 0), (4.4, 3500), (8.4, 3500), (10.0, 1200)]
TOP_LIGHT = [(0.0, 60), (3.0, 60), (4.6, 300), (8.3, 500), (9.0, 2200), (10.0, 2200)]
TOP_TRAVEL = [(8.4, 16.0), (10.0, 3.5)]
SWEEP = (7.0, 8.4, -15.0, 15.0)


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
    cursor_x = g.animated("CursorX", [(0.0, -8.1), (0.25, -8.1), (1.15, first[0])])
    cursor_y = g.animated("CursorY", [(0.0, -1.0), (0.25, -1.0), (1.15, first[1])])
    sweep_x = g.animated("SweepX", [(SWEEP[0], SWEEP[2]), (SWEEP[1], SWEEP[3])])

    sdf_raw, flood_raw, param_raw = g.image(f"{ROOT}/data/letters.png", layout["letters_rect"], x, y, "Cubic")
    covered_raw, exposed_raw, time_raw = g.image(f"{ROOT}/data/board.png", BOARD_RECT, x, y, "Cubic")
    ink, ink_time_raw, silk = g.image(f"{ROOT}/data/blueprint.png", BOARD_RECT, x, y, "Linear")

    letter_d = g.math("MULTIPLY", g.math("SUBTRACT", sdf_raw, 0.5), 2 * layout["sdf_range"])
    flood_at = g.math("MULTIPLY_ADD", flood_raw, FLOOD_T1 - FLOOD_T0, FLOOD_T0)
    flood_age = g.math("SUBTRACT", now, flood_at)
    letter_rise = g.smooth(0.0, 0.32, flood_age)
    letter_profile = g.smooth(-0.004, 0.05, letter_d)
    letter_height = g.math("MULTIPLY", g.math("MULTIPLY", letter_profile, letter_rise), COPPER_HEIGHT)
    letter_metal = g.math("MULTIPLY", g.smooth(-0.002, 0.008, letter_d), g.smooth(0.0, 0.03, flood_age))
    letter_heat = g.math("MULTIPLY", g.fade_out(0.0, 0.5, flood_age), letter_metal)

    board_at = g.math("MULTIPLY", time_raw, 10.0)
    board_age = g.math("SUBTRACT", now, board_at)
    board_rise = g.smooth(0.0, 0.12, board_age)
    exposed_d = g.math("MULTIPLY", g.math("SUBTRACT", exposed_raw, 0.5), 0.3)
    covered_d = g.math("MULTIPLY", g.math("SUBTRACT", covered_raw, 0.5), 0.3)
    exposed_height = g.math("MULTIPLY", g.math("MULTIPLY", g.smooth(-0.002, 0.02, exposed_d), board_rise), 0.036)
    covered_height = g.math("MULTIPLY", g.math("MULTIPLY", g.smooth(-0.02, 0.025, covered_d), board_rise), 0.026)
    exposed_metal = g.math("MULTIPLY", g.smooth(-0.002, 0.006, exposed_d), g.smooth(0.0, 0.02, board_age))
    exposed_heat = g.math("MULTIPLY", g.fade_out(0.0, 0.45, board_age), exposed_metal)
    covered_mask = g.math("MULTIPLY", g.smooth(-0.012, 0.01, covered_d), g.smooth(0.0, 0.05, board_age))
    covered_head = g.math("MULTIPLY", g.fade_out(0.0, 0.11, board_age), covered_mask)

    metal = g.math("MAXIMUM", letter_metal, exposed_metal)
    heat = g.math("MAXIMUM", letter_heat, exposed_heat)
    height = g.math("MAXIMUM", g.math("MAXIMUM", letter_height, exposed_height), covered_height)

    paper_out = g.fade_out(4.3, 5.4, now)
    ink_on = g.smooth(0.0, 0.08, g.math("SUBTRACT", now, g.math("MULTIPLY", ink_time_raw, 10.0)))
    ink_light = g.math("MULTIPLY", g.math("MULTIPLY", ink, ink_on), paper_out)
    outline_at = g.math("MULTIPLY_ADD", param_raw, OUTLINE_SPAN, OUTLINE_T0)
    outline_age = g.math("SUBTRACT", now, outline_at)
    outline_band = g.fade_out(0.010, 0.022, g.math("ABSOLUTE", letter_d))
    pen_tip = g.math("MULTIPLY", g.fade_out(0.0, 0.09, outline_age), 5.0)
    outline_light = g.math("MULTIPLY", g.math("MULTIPLY", outline_band, g.smooth(0.0, 0.02, outline_age)),
                           g.math("MULTIPLY", g.math("ADD", 1.0, pen_tip), g.fade_out(-0.05, 0.12, flood_age)))
    cross = g.math("MAXIMUM", g.fade_out(0.006, 0.014, g.math("ABSOLUTE", g.math("SUBTRACT", x, cursor_x))),
                   g.fade_out(0.006, 0.014, g.math("ABSOLUTE", g.math("SUBTRACT", y, cursor_y))))
    cross_light = g.math("MULTIPLY", cross, g.math("MULTIPLY", g.smooth(0.05, 0.25, now), g.fade_out(1.2, 1.7, now)))
    cell_x = g.math("SUBTRACT", g.math("FRACT", g.math("ADD", g.math("MULTIPLY", x, 2.0), 0.5)), 0.5)
    cell_y = g.math("SUBTRACT", g.math("FRACT", g.math("ADD", g.math("MULTIPLY", y, 2.0), 0.5)), 0.5)
    dot_distance = g.math("MULTIPLY", g.math("SQRT", g.math("ADD", g.math("POWER", cell_x, 2.0), g.math("POWER", cell_y, 2.0))), 0.5)
    reach = g.math("SQRT", g.math("ADD", g.math("POWER", x, 2.0), g.math("POWER", y, 2.0)))
    grid_light = g.math("MULTIPLY", g.math("MULTIPLY", g.fade_out(0.010, 0.02, dot_distance), g.fade_out(11.0, 24.0, reach)),
                        g.math("MULTIPLY", g.smooth(0.1, 0.9, now), g.math("MULTIPLY", paper_out, 0.30)))
    behind = g.math("SUBTRACT", sweep_x, x)
    sweep_core = g.fade_out(0.0, 0.07, g.math("ABSOLUTE", behind))
    sweep_trail = g.math("MULTIPLY", g.math("MULTIPLY", g.fade_out(0.0, 3.0, behind), g.smooth(-0.01, 0.0, behind)), 0.10)
    sweep_live = g.math("MULTIPLY", g.smooth(SWEEP[0] - 0.05, SWEEP[0], now), g.fade_out(SWEEP[1], SWEEP[1] + 0.1, now))
    sweep_light = g.math("MULTIPLY", g.math("ADD", sweep_core, sweep_trail), sweep_live)

    paper_light = g.math("MULTIPLY", g.math("MULTIPLY", g.math("MAXIMUM", g.math("MAXIMUM", ink_light, outline_light),
                                                                g.math("MAXIMUM", cross_light, grid_light)),
                                             g.math("SUBTRACT", 1.0, metal)), 1.3)
    cold_strength = g.math("ADD", g.math("ADD", paper_light, g.math("MULTIPLY", covered_head, 6.0)),
                           g.math("MULTIPLY", sweep_light, 6.0))
    cold = g.new("ShaderNodeEmission")
    g.feed(cold.inputs["Color"], COLD)
    g.feed(cold.inputs["Strength"], cold_strength)
    glow = g.new("ShaderNodeBlackbody")
    g.feed(glow.inputs[0], g.math("MULTIPLY_ADD", heat, 1900.0, 1000.0))
    hot = g.new("ShaderNodeEmission")
    tree.links.new(glow.outputs[0], hot.inputs["Color"])
    g.feed(hot.inputs["Strength"], g.math("MULTIPLY", g.math("POWER", heat, 2.2), 4.5))

    grain = g.new("ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value = 55.0
    grain.inputs["Detail"].default_value = 3.0
    tree.links.new(coords.outputs["Object"], grain.inputs["Vector"])
    stretch = g.new("ShaderNodeMapping")
    stretch.inputs["Scale"].default_value = (2.0, 260.0, 1.0)
    tree.links.new(coords.outputs["Object"], stretch.inputs["Vector"])
    brushed = g.new("ShaderNodeTexNoise")
    brushed.inputs["Scale"].default_value = 1.0
    brushed.inputs["Detail"].default_value = 2.0
    tree.links.new(stretch.outputs[0], brushed.inputs["Vector"])

    silk_on = g.math("MULTIPLY", g.smooth(0.45, 0.55, silk), g.smooth(2.7, 3.1, now))
    mask_color = g.mix_color(covered_mask, MASK_DARK, MASK_OVER_COPPER)
    painted = g.mix_color(silk_on, mask_color, SILK)
    surface_color = g.mix_color(metal, painted, COPPER)
    mask_rough = g.math("ADD", 0.42, g.math("MULTIPLY", grain.outputs["Fac"], 0.12))
    copper_rough = g.math("ADD", 0.16, g.math("MULTIPLY", brushed.outputs["Fac"], 0.16))
    roughness = g.mix_float(metal, g.mix_float(silk_on, mask_rough, 0.6), copper_rough)
    relief = g.mix_float(metal, g.math("MULTIPLY", grain.outputs["Fac"], 0.004), g.math("MULTIPLY", brushed.outputs["Fac"], 0.003))
    bump = g.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.5
    g.feed(bump.inputs["Height"], relief)

    surface = g.new("ShaderNodeBsdfPrincipled")
    g.feed(surface.inputs["Base Color"], surface_color)
    g.feed(surface.inputs["Metallic"], metal)
    g.feed(surface.inputs["Roughness"], roughness)
    tree.links.new(bump.outputs[0], surface.inputs["Normal"])
    lit = g.new("ShaderNodeAddShader")
    tree.links.new(surface.outputs[0], lit.inputs[0])
    tree.links.new(cold.outputs[0], lit.inputs[1])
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


def area_light(name, location, rotation, size, size_y, color, keys):
    data = bpy.data.lights.new(name, "AREA")
    data.shape = "RECTANGLE"
    data.size, data.size_y = size, size_y
    data.color = color
    light = bpy.data.objects.new(name, data)
    light.location = location
    light.rotation_euler = [math.radians(v) for v in rotation]
    light.visible_camera = False
    bpy.context.collection.objects.link(light)
    for seconds, energy in keys:
        data.energy = energy
        data.keyframe_insert("energy", frame=frame_of(seconds))
    return light


def build_lights():
    white = (0.90, 0.95, 1.0)
    area_light("Horizon", (0.0, 30.0, 2.2), (-90, 0, 0), 300.0, 2.0, white, HORIZON_LIGHT)
    area_light("Sky", (0.0, 30.0, 10.0), (-70, 0, 0), 300.0, 12.0, (0.70, 0.85, 1.0), SKY_LIGHT)
    top = area_light("Top", (0.0, TOP_TRAVEL[0][1], 22.0), (0, 0, 0), 50.0, 8.0, white, TOP_LIGHT)
    for seconds, position in TOP_TRAVEL:
        top.location.y = position
        top.keyframe_insert("location", index=1, frame=frame_of(seconds))
    bar = area_light("Sweep", (SWEEP[2], 0.0, 0.7), (0, 0, 0), 0.18, 34.0, COLD[:3],
                     [(SWEEP[0] - 0.05, 0), (SWEEP[0], 2600), (SWEEP[1], 2600), (SWEEP[1] + 0.1, 0)])
    for seconds, position in ((SWEEP[0], SWEEP[2]), (SWEEP[1], SWEEP[3])):
        bar.location.x = position
        bar.keyframe_insert("location", index=0, frame=frame_of(seconds))
    linear_keys(bar)
    world = bpy.data.worlds.new("World")
    world.use_nodes = True
    background = world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = (0.008, 0.014, 0.026, 1.0)
    background.inputs["Strength"].default_value = 0.35
    bpy.context.scene.world = world


def build_haze():
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=(0, 0, 10.0))
    haze = bpy.context.object
    haze.name = "Haze"
    haze.scale = (130.0, 130.0, 20.2)
    material = bpy.data.materials.new("Haze")
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    scatter = tree.nodes.new("ShaderNodeVolumeScatter")
    scatter.inputs["Color"].default_value = (0.75, 0.86, 1.0, 1.0)
    scatter.inputs["Density"].default_value = 0.004
    scatter.inputs["Anisotropy"].default_value = 0.55
    output = tree.nodes.new("ShaderNodeOutputMaterial")
    tree.links.new(scatter.outputs[0], output.inputs["Volume"])
    haze.data.materials.append(material)


def build_dust():
    random.seed(7)
    mesh = bpy.data.meshes.new("Dust")
    builder = bmesh.new()
    for _ in range(170):
        centre = (random.uniform(-17, 17), random.uniform(-2.5, 10), random.uniform(0.35, 5.0))
        radius = random.uniform(0.008, 0.028)
        made = bmesh.ops.create_icosphere(builder, subdivisions=1, radius=radius)
        bmesh.ops.translate(builder, verts=made["verts"], vec=centre)
    builder.to_mesh(mesh)
    builder.free()
    dust = bpy.data.objects.new("Dust", mesh)
    bpy.context.collection.objects.link(dust)
    material = bpy.data.materials.new("Dust")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (0.8, 0.88, 1.0, 1.0)
    shader.inputs["Roughness"].default_value = 0.9
    shader.inputs["Emission Color"].default_value = (0.55, 0.78, 1.0, 1.0)
    for seconds, strength in ((3.6, 0.0), (4.6, 1.6), (8.2, 1.6), (9.0, 0.0)):
        shader.inputs["Emission Strength"].default_value = strength
        shader.inputs["Emission Strength"].keyframe_insert("default_value", frame=frame_of(seconds))
    mesh.materials.append(material)
    for seconds, location in ((0.0, (0.0, 0.0, 0.0)), (DURATION, (0.9, 0.35, 0.22))):
        dust.location = location
        dust.keyframe_insert("location", frame=frame_of(seconds))
    linear_keys(dust)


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
    bloom.threshold = 1.2
    bloom.size = 8
    bloom.mix = -0.55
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
    scene.render.resolution_x, scene.render.resolution_y = 1920, 804
    scene.render.resolution_percentage = args.scale
    scene.render.use_motion_blur = not args.no_blur
    scene.render.motion_blur_shutter = 0.5
    scene.render.use_persistent_data = True
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - High Contrast"
    scene.view_settings.exposure = args.exposure


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--frames", default="")
    parser.add_argument("--range", nargs=3, type=int)
    parser.add_argument("--scale", type=int, default=100)
    parser.add_argument("--samples", type=int, default=96)
    parser.add_argument("--dicing", type=float, default=1.0)
    parser.add_argument("--exposure", type=float, default=0.0)
    parser.add_argument("--out", default=f"{ROOT}/out/stills")
    parser.add_argument("--no-blur", action="store_true")
    parser.add_argument("--save-blend", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])

    bpy.ops.wm.read_factory_settings(use_empty=True)
    layout = json.load(open(f"{ROOT}/data/layout.json"))
    configure_render(args)
    build_board(layout, args.dicing)
    build_lights()
    build_haze()
    build_dust()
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
