// Port of KiCad 10.0.8 common/view/wx_view_controls.cpp (WX_VIEW_CONTROLS::handleAutoPanning, onTimer): the view pans while a tool holds the pointer at the edge of the canvas.

use super::Canvas;

const MARGIN: f64 = 0.02;
const TICK_SECONDS: f64 = 0.004;
const MAX_TICKS: f64 = 8.0;

pub fn auto_pan_vector(point: [f64; 2], viewport: [f64; 2]) -> [f64; 2] {
    let start = (MARGIN * viewport[0]).min(MARGIN * viewport[1]).trunc().max(2.0);
    let beyond = |at: f64, size: f64| {
        if at < start {
            -(start - at)
        } else if at > size - start {
            at - (size - start)
        } else {
            0.0
        }
    };
    [beyond(point[0], viewport[0]).trunc(), beyond(point[1], viewport[1]).trunc()]
}

fn pan_step(direction: [f64; 2], viewport: [f64; 2], acceleration: i32) -> [f64; 2] {
    let border = (MARGIN * viewport[0]).min(MARGIN * viewport[1]);
    let norm = direction[0].hypot(direction[1]);
    if norm == 0.0 {
        return direction;
    }
    let accel = 0.5 + f64::from(acceleration) / 5.0;
    let length = if norm >= border {
        border * accel
    } else if norm > border / 2.0 {
        border
    } else {
        return direction;
    };
    [direction[0] / norm * length, direction[1] / norm * length]
}

impl Canvas {
    pub fn set_auto_pan(&mut self, direction: [f64; 2], acceleration: i32) {
        self.auto_pan = pan_step(direction, self.viewport, acceleration);
    }

    pub(super) fn auto_pan_step(&mut self, clock: f64) -> bool {
        if self.auto_pan == [0.0; 2] {
            self.auto_panned_at = None;
            return false;
        }
        let ticks = self.auto_panned_at.map_or(1.0, |last| ((clock - last) / TICK_SECONDS).clamp(0.0, MAX_TICKS));
        self.auto_panned_at = Some(clock);
        self.flight = None;
        self.center = [
            self.center[0] + self.mirror_x() * self.auto_pan[0] * ticks / self.points_per_nm,
            self.center[1] + self.auto_pan[1] * ticks / self.points_per_nm,
        ];
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: [f64; 2] = [1000.0, 800.0];

    #[test]
    fn the_pan_direction_is_the_distance_beyond_the_border_and_zero_inside() {
        assert_eq!(auto_pan_vector([500.0, 400.0], VIEWPORT), [0.0, 0.0]);
        assert_eq!(auto_pan_vector([1000.0, 400.0], VIEWPORT), [16.0, 0.0]);
        assert_eq!(auto_pan_vector([4.0, 799.0], VIEWPORT), [-12.0, 15.0]);
    }

    #[test]
    fn the_pan_step_grows_with_the_distance_and_with_the_acceleration_setting() {
        assert_eq!(pan_step([4.0, 0.0], VIEWPORT, 5), [4.0, 0.0]);
        assert_eq!(pan_step([10.0, 0.0], VIEWPORT, 5), [16.0, 0.0]);
        assert_eq!(pan_step([30.0, 0.0], VIEWPORT, 5), [24.0, 0.0]);
        assert_eq!(pan_step([30.0, 0.0], VIEWPORT, 10), [40.0, 0.0]);
    }
}
