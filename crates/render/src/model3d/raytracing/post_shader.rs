// Port of KiCad 10.0.8 3d-viewer/3d_rendering/post_shader.cpp (POST_SHADER) and post_shader_ssao.cpp
// (POST_SHADER_SSAO).

use super::fastmath::FastRand;
use crate::model3d::glm::{add, dot, length, normalize, scale, sub, Vec3};

const ROUNDS: usize = 3;

pub struct PostShaderSsao {
    size: [u32; 2],
    normals: Vec<Vec3>,
    color: Vec<[f32; 4]>,
    depth: Vec<f32>,
    wc_hit_position: Vec<Vec3>,
    shadow_att_factor: Vec<f32>,
    pub shaded_buffer: Vec<Vec3>,
    pub is_using_shadows: bool,
}

fn mix(x: f32, y: f32, a: f32) -> f32 {
    x * (1.0 - a) + y * a
}

fn mix3(x: Vec3, y: Vec3, a: Vec3) -> Vec3 {
    std::array::from_fn(|i| mix(x[i], y[i], a[i]))
}

impl PostShaderSsao {
    pub fn new(size: [u32; 2]) -> PostShaderSsao {
        let count = (size[0] * size[1]) as usize;
        PostShaderSsao {
            size,
            normals: vec![[0.0; 3]; count],
            color: vec![[0.0; 4]; count],
            depth: vec![0.0; count],
            wc_hit_position: vec![[0.0; 3]; count],
            shadow_att_factor: vec![0.0; count],
            shaded_buffer: vec![[0.0; 3]; count],
            is_using_shadows: false,
        }
    }

    pub fn set_pixel_data(&mut self, x: u32, y: u32, normal: Vec3, color: [f32; 4], hit_position: Vec3, depth: f32, shadow_att_factor: f32) {
        let idx = (x + y * self.size[0]) as usize;
        self.normals[idx] = normal;
        self.color[idx] = color;
        self.depth[idx] = depth;
        self.shadow_att_factor[idx] = shadow_att_factor;
        self.wc_hit_position[idx] = hit_position;
    }

    fn index(&self, x: i32, y: i32) -> usize {
        let clamp_x = x.clamp(0, self.size[0] as i32 - 1);
        let clamp_y = y.clamp(0, self.size[1] as i32 - 1);
        (clamp_x as u32 + self.size[0] * clamp_y as u32) as usize
    }

    pub fn color_at_not_protected(&self, x: i32, y: i32) -> [f32; 4] {
        self.color[(x as u32 + self.size[0] * y as u32) as usize]
    }

    fn normal_at(&self, x: i32, y: i32) -> Vec3 {
        self.normals[self.index(x, y)]
    }

    fn color_at(&self, x: i32, y: i32) -> [f32; 4] {
        self.color[self.index(x, y)]
    }

    fn depth_at(&self, x: i32, y: i32) -> f32 {
        self.depth[self.index(x, y)]
    }

    fn position_at(&self, x: i32, y: i32) -> Vec3 {
        self.wc_hit_position[self.index(x, y)]
    }

    fn shadow_factor_at(&self, x: i32, y: i32) -> f32 {
        self.shadow_att_factor[self.index(x, y)]
    }

    fn ao_ff(&self, shader_pos: [i32; 2], ddiff: Vec3, cnorm: Vec3, shadow_at_sample_pos: f32, shadow_at_center_pos: f32, c1: i32, c2: i32) -> f32 {
        let shadow_gain = 0.60;
        let ao_gain = 1.0;
        let shadow_factor_at_sample = (1.0 - shadow_at_sample_pos) * shadow_gain;
        let shadow_factor_at_center = (1.0 - shadow_at_center_pos) * shadow_gain;
        let mut return_value = shadow_factor_at_center;
        let rd = length(ddiff);
        if rd < 2.0 && rd > f32::EPSILON {
            let vv = normalize(ddiff);
            let att_dist_factor = 1.0 / (rd * rd * 8.0 + 1.0);
            let vr = [shader_pos[0] + c1, shader_pos[1] + c2];
            let mut sampled_normal_factor = dot(self.normal_at(vr[0], vr[1]), cnorm).max(0.0);
            sampled_normal_factor = (1.0 - sampled_normal_factor * sampled_normal_factor).max(0.0);
            let shadow_att_dist_factor = (rd * 5.0 - 0.25).min(1.0).max(0.0);
            let shadow_att_factor = (sampled_normal_factor + shadow_att_dist_factor).min(1.0);
            let shadow_factor = mix(shadow_factor_at_sample, shadow_factor_at_center, shadow_att_factor);
            let a_dot_threshold = 0.15;
            let local_normal_factor = dot(cnorm, vv);
            let local_normal_factor_with_threshold = (local_normal_factor.max(a_dot_threshold) - a_dot_threshold) / (1.0 - a_dot_threshold);
            let ao_factor = local_normal_factor_with_threshold * ao_gain * att_dist_factor;
            return_value = (ao_factor + shadow_factor).min(1.0);
        }
        return_value
    }

    fn gi_ff(&self, shader_pos: [i32; 2], ddiff: Vec3, cnorm: Vec3, shadow: f32, c1: i32, c2: i32) -> f32 {
        if ddiff[0] > f32::EPSILON || ddiff[1] > f32::EPSILON || ddiff[2] > f32::EPSILON {
            let vv = normalize(ddiff);
            let rd = length(ddiff);
            let vr = [shader_pos[0] + c1, shader_pos[1] + c2];
            let att_dist_factor = 1.0 / (rd * rd + 1.0);
            return (dot(self.normal_at(vr[0], vr[1]), scale(vv, -1.0)).clamp(0.0, 1.0) * dot(cnorm, vv).clamp(0.0, 1.0) * att_dist_factor) * (0.03 + shadow) * 3.0;
        }
        0.0
    }

    fn gi_color_curve_shade(color: [f32; 4]) -> Vec3 {
        std::array::from_fn(|i| 1.0 - (1.0 / (color[i] * 9.0 + 1.0)) + color[i] * 0.10)
    }

    pub fn shade(&self, shader_pos: [i32; 2], rng: &mut FastRand) -> Vec3 {
        let mut cdepth = self.depth_at(shader_pos[0], shader_pos[1]);
        if cdepth <= f32::EPSILON {
            return [0.0; 3];
        }
        cdepth = 30.0 / (cdepth * 2.0 + 1.0);
        let n = self.normal_at(shader_pos[0], shader_pos[1]);
        let p = self.position_at(shader_pos[0], shader_pos[1]);
        let shadow_at0 = self.shadow_factor_at(shader_pos[0], shader_pos[1]);
        let mut ao = 0.0;
        let mut gi = [0.0f32; 3];
        const LIMIT: [i32; ROUNDS] = [0x01, 0x03, 0x03];
        for i in 0..ROUNDS {
            let pw = rng.rand() & LIMIT[i];
            let ph = rng.rand() & LIMIT[i];
            let npw = ((pw + i as i32) as f32 * cdepth) as i32 + (i as i32 + 1);
            let nph = ((ph + i as i32) as f32 * cdepth) as i32 + (i as i32 + 1);
            let offsets = [(npw, nph), (npw, -nph), (-npw, nph), (-npw, -nph), (pw, nph), (pw, -nph), (npw, ph), (-npw, ph)];
            for (dx, dy) in offsets {
                let at = [shader_pos[0] + dx, shader_pos[1] + dy];
                let ddiff = sub(self.position_at(at[0], at[1]), p);
                let shadow_at = self.shadow_factor_at(at[0], at[1]);
                ao += self.ao_ff(shader_pos, ddiff, n, shadow_at, shadow_at0, dx, dy);
                let curve = PostShaderSsao::gi_color_curve_shade(self.color_at(at[0], at[1]));
                gi = add(gi, scale(curve, self.gi_ff(shader_pos, ddiff, n, shadow_at, dx, dy)));
            }
        }
        let reduce_ao_when_no_shadow = if self.is_using_shadows { 1.0 - shadow_at0 * 0.3 } else { 1.0 };
        ao = reduce_ao_when_no_shadow * (ao / (ROUNDS as f32 * 8.0));
        ao = (1.0 - 1.0 / (ao * ao * 5.0 + 1.0)) * 1.2;
        gi = scale(gi, 1.0 / (ROUNDS as f32 * 8.0));
        let mut gi_l = (length(gi) * 4.0).min(1.0);
        gi_l = (1.0 - 1.0 / (gi_l * 4.0 + 1.0)) * 1.5;
        mix3([ao; 3], scale(gi, -1.0), [gi_l; 3])
    }

    pub fn apply_shade_color(&self, input_color: [f32; 4], shade_color: Vec3) -> [f32; 4] {
        let in_color = [input_color[0], input_color[1], input_color[2]];
        let subtracted = sub(in_color, shade_color);
        let half_in: Vec3 = std::array::from_fn(|i| in_color[i] * 0.50 - shade_color[i] * 0.05);
        let min_shade: Vec3 = shade_color.map(|c| c.min(1.0));
        let mixed = mix3(in_color, half_in, min_shade);
        let pick = |i: usize| if shade_color[i] < 0.0 { subtracted[i] } else { mixed[i] };
        [pick(0), pick(1), pick(2), input_color[3].max((shade_color[0] + shade_color[1] + shade_color[2]) / 3.0)]
    }

    pub fn blur(&self, shader_pos: [i32; 2]) -> Vec3 {
        let d_center = self.depth_at(shader_pos[0], shader_pos[1]);
        let mut shaded_out = [0.0f32; 3];
        let mut total_weight = 1.0;
        for y in -3..3 {
            for x in -3..3 {
                let idx = self.index(shader_pos[0] + x, shader_pos[1] + y);
                let s = self.shaded_buffer[idx];
                if !(x == 0 && y == 0) {
                    let d = self.depth_at(shader_pos[0] + x, shader_pos[1] + y);
                    let depth_att = (d_center - d) * d_center * 25.0;
                    let depth_att_sqr = depth_att * depth_att;
                    let weight = ((1.0 / (depth_att_sqr + 1.0)) - 0.02 * depth_att_sqr).max(0.0);
                    shaded_out = add(shaded_out, scale(s, weight));
                    total_weight += weight;
                } else {
                    shaded_out = add(shaded_out, s);
                }
            }
        }
        scale(shaded_out, 1.0 / total_weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_floor(size: u32) -> PostShaderSsao {
        let mut shader = PostShaderSsao::new([size, size]);
        for y in 0..size {
            for x in 0..size {
                shader.set_pixel_data(x, y, [0.0, 0.0, 1.0], [0.5, 0.5, 0.5, 1.0], [x as f32 * 0.01, y as f32 * 0.01, 0.0], 5.0, 1.0);
            }
        }
        shader
    }

    #[test]
    fn a_flat_lit_floor_gets_no_ambient_occlusion_and_background_pixels_get_none() {
        let shader = flat_floor(32);
        let mut rng = FastRand::new(1);
        let shade = shader.shade([16, 16], &mut rng);
        assert!(shade[0].abs() < 0.05, "{shade:?}");
        let mut background = PostShaderSsao::new([4, 4]);
        background.set_pixel_data(1, 1, [0.0; 3], [0.1, 0.2, 0.3, 1.0], [0.0; 3], 0.0, 1.0);
        assert_eq!(background.shade([1, 1], &mut rng), [0.0; 3]);
    }

    #[test]
    fn the_shade_colour_darkens_a_pixel_and_a_negative_shade_is_subtracted() {
        let shader = PostShaderSsao::new([2, 2]);
        let dark = shader.apply_shade_color([0.8, 0.8, 0.8, 1.0], [1.0, 1.0, 1.0]);
        assert!((dark[0] - 0.35).abs() < 1e-6);
        let subtracted = shader.apply_shade_color([0.8, 0.8, 0.8, 1.0], [-0.1, 0.0, 0.0]);
        assert!((subtracted[0] - 0.9).abs() < 1e-6);
        assert_eq!(subtracted[1], 0.8);
    }
}
