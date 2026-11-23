// Port of KiCad 10.0.8 3d-viewer/3d_spacenav/spnav_viewer_plugin.cpp (OnPan and OnRotate; OnButton ignores the buttons).

use kelvin_engine::settings::common_settings::CommonSettings;
use kelvin_render::model3d::camera::TrackBall;

pub fn on_pan(camera: &mut TrackBall, common: &CommonSettings, x: f64, y: f64, z: f64) {
    let scale = 0.0005f32 * (common.spacemouse_pan_speed as f32 / 5.0);
    let x = if common.spacemouse_reverse_pan_x { -x } else { x };
    let y = if common.spacemouse_reverse_pan_y { -y } else { y };
    let z = if common.spacemouse_reverse_zoom { -z } else { z };
    let scale = f64::from(scale);
    camera.pan([(x * scale) as f32, (z * scale) as f32, (y * scale) as f32]);
}

pub fn on_rotate(camera: &mut TrackBall, common: &CommonSettings, rx: f64, ry: f64, rz: f64) {
    let mut scale = 0.001f32 * (common.spacemouse_rotate_speed as f32 / 20.0);
    if common.spacemouse_reverse_rotate {
        scale = -scale;
    }
    let scale = f64::from(scale);
    camera.rotate_x((rx * scale) as f32);
    camera.rotate_y((rz * scale) as f32);
    camera.rotate_z((ry * scale) as f32);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> TrackBall {
        let mut camera = TrackBall::new(16.0);
        camera.set_cur_window_size([800, 600]);
        camera
    }

    #[test]
    fn a_pan_moves_the_camera_by_the_motion_times_the_scale_of_the_pan_speed_with_y_and_z_exchanged() {
        let common = CommonSettings::default();
        let mut moved = camera();
        let start = moved.camera_pos;
        on_pan(&mut moved, &common, 100.0, 200.0, 300.0);
        let delta: Vec<f32> = (0..3).map(|i| moved.camera_pos[i] - start[i]).collect();
        let expected = [0.05f32, 0.15, 0.1];
        assert!(delta.iter().zip(expected).all(|(d, e)| (d - e).abs() < 1e-5), "{delta:?}");
    }

    #[test]
    fn the_reverse_flags_flip_the_axes_and_the_speeds_scale_the_motion() {
        let mut common = CommonSettings::default();
        common.spacemouse_reverse_pan_x = true;
        common.spacemouse_reverse_zoom = true;
        common.spacemouse_pan_speed = 10;
        let mut moved = camera();
        let start = moved.camera_pos;
        on_pan(&mut moved, &common, 100.0, 200.0, 300.0);
        let delta: Vec<f32> = (0..3).map(|i| moved.camera_pos[i] - start[i]).collect();
        let expected = [-0.1f32, -0.3, 0.2];
        assert!(delta.iter().zip(expected).all(|(d, e)| (d - e).abs() < 1e-5), "{delta:?}");
    }

    #[test]
    fn a_rotation_turns_x_with_rx_y_with_rz_and_z_with_ry_and_reverses_with_its_flag() {
        let mut common = CommonSettings::default();
        let mut turned = camera();
        let mut reference = camera();
        on_rotate(&mut turned, &common, 40.0, 80.0, 120.0);
        reference.rotate_x(0.04 * 0.25);
        reference.rotate_y(0.12 * 0.25);
        reference.rotate_z(0.08 * 0.25);
        assert!(turned.view_matrix.iter().flatten().zip(reference.view_matrix.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-6));
        common.spacemouse_reverse_rotate = true;
        let mut back = camera();
        on_rotate(&mut back, &common, 40.0, 80.0, 120.0);
        assert_ne!(back.view_matrix, turned.view_matrix);
    }
}
