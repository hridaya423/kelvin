import math

EYE_IN1 = (234, 189)


def pan():
    return [{"t": 0.5 + i * 0.7, "type": "drag", "x": 720, "y": 450, "dx": 300 * (-1 if i % 2 == 0 else 1), "dy": 160 * (-1 if i % 2 == 0 else 1), "dur": 0.5, "button": "middle"} for i in range(6)]


def zoom():
    return [{"t": 0.6 + i * 0.4, "type": "wheel", "x": 700, "y": 420, "dx": 0, "dy": 60 if (i // 3) % 2 == 0 else -60, "precise": False} for i in range(12)]


def drag():
    moves = [{"t": 0.5 + k / 120, "type": "move", "x": 720 + 150 * math.cos(k / 300 * math.tau), "y": 450 + 150 * math.sin(k / 300 * math.tau)} for k in range(300)]
    return moves + [{"t": 3.1, "type": "click", "x": 870, "y": 450}]


def delete():
    return [
        {"t": 0.4, "type": "key", "name": "Escape"},
        {"t": 0.6, "type": "key", "name": "k", "cmd": True},
        {"t": 0.8, "type": "type", "text": "delete"},
        {"t": 1.4, "type": "key", "name": "Enter", "measure": True},
    ]


def undo():
    return delete() + [{"t": 2.6, "type": "key", "name": "z", "cmd": True}]


def rotate():
    return [{"t": 0.4, "type": "key", "name": "Escape"}, {"t": 1.0, "type": "key", "name": "r", "measure": True}, {"t": 2.0, "type": "key", "name": "r"}]


def layer():
    return [{"t": 0.6 + i * 0.8, "type": "click", "x": EYE_IN1[0], "y": EYE_IN1[1]} for i in range(4)]


def route():
    return [
        {"t": 0.6, "type": "move", "x": 700, "y": 430},
        {"t": 0.7, "type": "key", "name": "x"},
        {"t": 0.9, "type": "click", "x": 700, "y": 430},
        *[{"t": 1.0 + k / 120, "type": "move", "x": 700 + k * 0.8, "y": 430 + k * 0.3} for k in range(120)],
        {"t": 2.1, "type": "double-click", "x": 796, "y": 466},
        {"t": 2.6, "type": "key", "name": "Escape"},
    ]


def route2():
    first = route()[:-1]
    return first + [
        {"t": 2.5, "type": "click", "x": 796, "y": 466},
        *[{"t": 2.6 + k / 120, "type": "move", "x": 796 + k * 0.8, "y": 466 - k * 0.3} for k in range(120)],
        {"t": 3.7, "type": "double-click", "x": 892, "y": 430},
        {"t": 4.2, "type": "key", "name": "Escape"},
    ]


ALL = {"pan": (pan, None), "zoom": (zoom, None), "drag": (drag, "bench-drag"), "delete": (delete, "bench-drag"), "undo": (undo, "bench-drag"), "rotate": (rotate, "bench-drag"), "layer": (layer, None), "route": (route, None), "route2": (route2, None)}
