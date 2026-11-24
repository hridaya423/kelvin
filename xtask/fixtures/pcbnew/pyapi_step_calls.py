STEP_LIBRARY = "D:/KiCad/share/kicad/3dmodels/"
STEP_MODELS = {
    "resistor_tht": "Resistor_THT.3dshapes/R_Axial_DIN0204_L3.6mm_D1.6mm_P5.08mm_Horizontal.step",
    "resistor_smd": "Resistor_SMD.3dshapes/R_0805_2012Metric.step",
    "capacitor_smd": "Capacitor_SMD.3dshapes/C_0603_1608Metric.step",
    "soic8": "Package_SO.3dshapes/SOIC-8_3.9x4.9mm_P1.27mm.step",
    "pin_header": "Connector_PinHeader_2.54mm.3dshapes/PinHeader_1x02_P2.54mm_Vertical.step",
    "led": "LED_THT.3dshapes/LED_D5.0mm.step",
    "lqfp48": "Package_QFP.3dshapes/LQFP-48_7x7mm_P0.5mm.step",
    "crystal": "Crystal.3dshapes/Crystal_HC49-4H_Vertical.step",
    "electrolytic": "Capacitor_THT.3dshapes/CP_Radial_D5.0mm_P2.00mm.step",
    "to220": "Package_TO_SOT_THT.3dshapes/TO-220-3_Vertical.step",
    "usb_a": "Connector_USB.3dshapes/USB_A_CNCTech_1001-011-01101_Horizontal.step",
    "dip8": "Package_DIP.3dshapes/DIP-8_W7.62mm.step",
    "buzzer": "Buzzer_Beeper.3dshapes/Buzzer_12x9.5RM7.6.step",
}
STEP_FOLDER = os.path.join(BOARD_FOLDER, "step-calls")
os.makedirs(STEP_FOLDER, exist_ok=True)
with open(os.path.join(STEP_FOLDER, "header_only.step"), "w", encoding="utf-8") as handle:
    handle.write("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('a','',(''),(''),'','','');\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n")


def step_box(model):
    box = model.GetBoundingBox()
    return [box.Min().x, box.Min().y, box.Min().z, box.Max().x, box.Max().y, box.Max().z]


def step_load(name):
    return pcbnew.UTILS_STEP_MODEL.LoadSTEP(STEP_LIBRARY + STEP_MODELS[name])


def step_state(moves):
    scale, offset = 1.0, [0.0, 0.0, 0.0]
    for move in moves:
        if len(move) == 1:
            scale *= move[0]
            offset = [value * move[0] for value in offset]
        else:
            offset = [value + shift for value, shift in zip(offset, move)]
    return {"scale": scale, "offset": offset}


def step_moved(name, moves):
    model = step_load(name)
    for move in moves:
        if len(move) == 1:
            model.Scale(move[0])
        else:
            model.Translate(*move)
    return model


def step_boxed(name, moves):
    return dict(step_state(moves), box=step_box(step_moved(name, moves)))


def step_reload(name, moves, label):
    path = os.path.join(STEP_FOLDER, label + ".step")
    saved = step_moved(name, moves).SaveSTEP(path)
    reloaded = pcbnew.UTILS_STEP_MODEL.LoadSTEP(path)
    return dict(step_state(moves), saved=saved, box=None if reloaded is None else step_box(reloaded))


STEP_MOVES = {
    "none": [],
    "translate": [(1.0, 2.0, 3.0)],
    "translate_zero": [(0, 0, 0)],
    "translate_negative": [(-5.5, 0.25, -7)],
    "scale": [(2.0,)],
    "scale_half": [(0.5,)],
    "scale_negative": [(-1.0,)],
    "translate_scale": [(1.0, 2.0, 3.0), (2.0,)],
    "scale_translate": [(2.0,), (1.0, 2.0, 3.0)],
    "scale_scale": [(2.0,), (3.0,)],
}
for model_name in STEP_MODELS:
    call(f"step.load.{model_name}", lambda: type(step_load(model_name)).__name__)
    for move_name, moves in STEP_MOVES.items():
        call(f"step.box.{model_name}.{move_name}", lambda: step_boxed(model_name, moves))
    for move_name in ("none", "translate_scale", "scale_negative"):
        call(f"step.box.{model_name}.{move_name}.saved", lambda: step_reload(model_name, STEP_MOVES[move_name], f"{model_name}-{move_name}"))

call("step.load.header_only", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP(os.path.join(STEP_FOLDER, "header_only.step")))
call("step.load.empty", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP(""))
call("step.load.folder", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP(STEP_FOLDER))
call("step.load.int", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP(5))
call("step.load.float", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP(5.5))
call("step.load.bytes", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP(b"absent.step"))
call("step.load.noargs", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP())
call("step.load.twoargs", lambda: pcbnew.UTILS_STEP_MODEL.LoadSTEP("a", "b"))

box_model = step_load("resistor_smd")
call("step.box.type", lambda: [type(box_model.GetBoundingBox()).__name__, type(box_model.GetBoundingBox().Min()).__name__, type(box_model.GetBoundingBox().GetCenter()).__name__])
call("step.box.fresh", lambda: [box_model.GetBoundingBox() is box_model.GetBoundingBox()])
call("step.box.args", lambda: box_model.GetBoundingBox(1))
call("step.translate.return", lambda: box_model.Translate(0, 0, 0))
call("step.scale.return", lambda: box_model.Scale(1))
call("step.translate.x_string", lambda: box_model.Translate("1", 2, 3))
call("step.translate.y_none", lambda: box_model.Translate(1, None, 3))
call("step.translate.z_list", lambda: box_model.Translate(1, 2, [3]))
call("step.translate.bool", lambda: box_model.Translate(True, False, 2))
call("step.translate.few", lambda: box_model.Translate(1, 2))
call("step.translate.many", lambda: box_model.Translate(1, 2, 3, 4))
call("step.translate.keyword", lambda: box_model.Translate(aX=1, aY=2, aZ=3))
def step_after_failure():
    model = step_load("resistor_smd")
    before = step_box(model)
    for failing in (lambda: model.Translate("1", 2, 3), lambda: model.Scale("2"), lambda: model.Translate(1, 2)):
        try:
            failing()
        except TypeError:
            pass
    return step_box(model) == before


call("step.translate.after_failure", step_after_failure)
call("step.scale.string", lambda: box_model.Scale("2"))
call("step.scale.none", lambda: box_model.Scale(None))
call("step.scale.bool", lambda: box_model.Scale(True))
call("step.scale.few", lambda: box_model.Scale())
call("step.scale.many", lambda: box_model.Scale(1, 2))
call("step.scale.keyword", lambda: box_model.Scale(aScale=1))
call("step.save.return", lambda: step_load("resistor_smd").SaveSTEP(os.path.join(STEP_FOLDER, "return.step")))
call("step.save.empty", lambda: step_load("resistor_smd").SaveSTEP(""))
call("step.save.folder", lambda: step_load("resistor_smd").SaveSTEP(STEP_FOLDER))
call("step.save.missing_folder", lambda: step_load("resistor_smd").SaveSTEP(os.path.join(STEP_FOLDER, "absent", "x.step")))
call("step.save.few", lambda: step_load("resistor_smd").SaveSTEP())
call("step.save.many", lambda: step_load("resistor_smd").SaveSTEP("a", "b"))
call("step.save.bytes", lambda: step_load("resistor_smd").SaveSTEP(os.path.join(STEP_FOLDER, "bytes.step").encode("utf-8")))
call("step.save.failure_keeps_model", lambda: (lambda model, before: [model.SaveSTEP(""), step_box(model) == before])(*(lambda model: (model, step_box(model)))(step_moved("resistor_smd", STEP_MOVES["translate"]))))
call("step.save.file_exists", lambda: (lambda path: [step_load("resistor_smd").SaveSTEP(path), os.path.getsize(path) > 0])(os.path.join(STEP_FOLDER, "exists.step")))
call("step.save.header", lambda: (lambda path: [step_load("resistor_smd").SaveSTEP(path), open(path, encoding="utf-8", errors="replace").read(13)])(os.path.join(STEP_FOLDER, "header.step")))
