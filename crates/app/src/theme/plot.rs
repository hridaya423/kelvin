use rune::{Color, oklch};

const HUES: [f32; 8] = [250.0, 45.0, 150.0, 320.0, 95.0, 200.0, 20.0, 285.0];

pub fn trace(index: usize) -> Color {
    oklch(0.76, 0.13, HUES[index % HUES.len()])
}

pub fn trace_on_light_ground(index: usize) -> Color {
    oklch(0.6, 0.13, HUES[index % HUES.len()])
}

pub fn well() -> Color {
    oklch(0.12, 0.0, 0.0)
}

pub fn dark_grid() -> Color {
    oklch(0.32, 0.0, 0.0)
}

pub fn dark_frame() -> Color {
    oklch(0.7, 0.0, 0.0)
}
