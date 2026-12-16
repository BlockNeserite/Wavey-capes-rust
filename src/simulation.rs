//! 16-segment cape Verlet/stick physics simulation matching original Wavey Capes v1.11.3.

use crate::config::{CapeMovement, Config};
use crate::math::Vec3;

pub const PART_COUNT: usize = 16;
pub const CAPE_IDLE_TICKS: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimKind {
    Stick2d,
    Stick3d,
    Dungeons,
}

impl SimKind {
    #[inline]
    pub const fn from_movement(movement: CapeMovement) -> Option<Self> {
        match movement {
            CapeMovement::Vanilla => None,
            CapeMovement::BasicSimulation => Some(Self::Stick2d),
            CapeMovement::BasicSimulation3d => Some(Self::Stick3d),
            CapeMovement::Dungeons => Some(Self::Dungeons),
        }
    }
}

/// Snapshot of player motion inputs for one cape simulation tick.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayerMotionInput {
    pub pos: [f64; 3],
    pub prev_pos: [f64; 3],
    pub cloak: [f64; 3],
    pub y_body_rot: f32,
    pub y_body_rot_o: f32,
    pub y_rot: f32,
    pub x_rot: f32,
    pub crouching: bool,
    pub underwater: bool,
    pub visually_swimming: bool,
}

#[derive(Clone, Debug)]
pub struct CapeSimulation {
    pub kind: SimKind,
    pub x: [f32; PART_COUNT],
    pub y: [f32; PART_COUNT],
    pub z: [f32; PART_COUNT],
    pub prev_x: [f32; PART_COUNT],
    pub prev_y: [f32; PART_COUNT],
    pub prev_z: [f32; PART_COUNT],
    pub gravity_dir: Vec3,
    pub gravity: f32,
    pub sneaking: bool,
}

impl CapeSimulation {
    pub fn new(kind: SimKind) -> Self {
        let mut x = [0.0_f32; PART_COUNT];
        let mut y = [0.0_f32; PART_COUNT];
        for i in 0..PART_COUNT {
            y[i] = -(i as f32);
            if kind == SimKind::Stick3d {
                x[i] = -(i as f32);
            }
        }
        Self {
            kind,
            x,
            y,
            z: [0.0_f32; PART_COUNT],
            prev_x: [0.0_f32; PART_COUNT],
            prev_y: [0.0_f32; PART_COUNT],
            prev_z: [0.0_f32; PART_COUNT],
            gravity_dir: Vec3::new(0.0, -1.0, 0.0),
            gravity: 0.0,
            sneaking: false,
        }
    }

    #[inline]
    pub fn lerp_point(&self, index: usize, delta: f32) -> Vec3 {
        let i = index.min(PART_COUNT - 1);
        Vec3::new(
            self.prev_x[i] + delta * (self.x[i] - self.prev_x[i]),
            self.prev_y[i] + delta * (self.y[i] - self.prev_y[i]),
            self.prev_z[i] + delta * (self.z[i] - self.prev_z[i]),
        )
    }

    #[inline]
    pub fn set_gravity_direction(&mut self, dir: Vec3) {
        self.gravity_dir.x = dir.x;
        self.gravity_dir.y = dir.y;
        if self.kind != SimKind::Stick2d {
            self.gravity_dir.z = dir.z;
        }
    }

    #[inline]
    pub fn apply_movement(&mut self, mov: Vec3) {
        self.prev_x[0] = self.x[0];
        self.prev_y[0] = self.y[0];
        self.prev_z[0] = self.z[0];
        self.x[0] += mov.x;
        self.y[0] += mov.y;
        if self.kind != SimKind::Stick2d {
            self.z[0] += mov.z;
        }
    }

    fn apply_gravity(&mut self) {
        let g = self.gravity * 0.05;
        for i in 1..PART_COUNT {
            self.prev_x[i] = self.x[i];
            self.prev_y[i] = self.y[i];
            self.prev_z[i] = self.z[i];
            self.x[i] += self.gravity_dir.x * g;
            self.y[i] += self.gravity_dir.y * g;
            self.z[i] += self.gravity_dir.z * g;
        }
    }

    fn prevent_clipping(&mut self) {
        for i in 1..PART_COUNT {
            if self.x[i] - self.x[0] > 0.0 {
                self.x[i] = self.x[0];
            }
            let frac = i as f32 / PART_COUNT as f32;
            let max_z = frac * frac * 5.0;
            let dz = self.z[0] - self.z[i];
            if dz > max_z {
                self.z[i] = self.z[0] - max_z;
            }
            if dz < -max_z {
                self.z[i] = self.z[0] + max_z;
            }
        }
    }

    #[inline]
    fn direction(&self, a: usize, b: usize) -> Vec3 {
        let dx = self.x[a] - self.x[b];
        let dy = self.y[a] - self.y[b];
        let dz = self.z[a] - self.z[b];
        let len = (dx * dx + dy * dy + dz * dz).sqrt();
        if len < 1.0e-4 {
            Vec3::ZERO
        } else {
            Vec3::new(dx / len, dy / len, dz / len)
        }
    }

    #[inline]
    fn separate(&mut self, a: usize, b: usize, dir: Vec3) {
        let mid_x = (self.x[a] + self.x[b]) * 0.5;
        let mid_y = (self.y[a] + self.y[b]) * 0.5;
        let mid_z = (self.z[a] + self.z[b]) * 0.5;
        if a != 0 {
            self.x[a] = mid_x + dir.x * 0.5;
            self.y[a] = mid_y + dir.y * 0.5;
            self.z[a] = mid_z + dir.z * 0.5;
        }
        self.x[b] = mid_x - dir.x * 0.5;
        self.y[b] = mid_y - dir.y * 0.5;
        self.z[b] = mid_z - dir.z * 0.5;
    }

    fn apply_motion(&mut self, iterations: usize) {
        for _ in 0..iterations {
            for i in (0..PART_COUNT - 1).rev() {
                let dir = self.direction(i, i + 1);
                self.separate(i, i + 1, dir);
            }
        }
    }

    fn limit_length(&mut self) {
        for i in 0..PART_COUNT - 1 {
            let dir = self.direction(i, i + 1);
            self.x[i + 1] = self.x[i] - dir.x;
            self.y[i + 1] = self.y[i] - dir.y;
            self.z[i + 1] = self.z[i] - dir.z;
        }
    }

    fn prevent_self_clipping(&mut self, max_iters: usize) {
        let mut count = 0;
        loop {
            let mut changed = false;
            for i in 0..PART_COUNT {
                for j in (i + 1)..PART_COUNT {
                    let dx = self.x[i] - self.x[j];
                    let dy = self.y[i] - self.y[j];
                    let dz = self.z[i] - self.z[j];
                    if f64::from(dx * dx + dy * dy + dz * dz) < 0.99 {
                        changed = true;
                        count += 1;
                        let dir = self.direction(i, j);
                        self.separate(i, j, dir);
                    }
                }
            }
            if !changed || count >= max_iters {
                break;
            }
        }
    }

    fn prevent_hard_bend(&mut self, i: usize, max_angle_deg: f32) {
        let v1x = self.x[i - 1] - self.x[i];
        let v1y = self.y[i - 1] - self.y[i];
        let v2x = self.x[i - 1] - self.x[i + 1];
        let v2y = self.y[i - 1] - self.y[i + 1];
        let dot = v1x * v2x + v1y * v2y;
        let det = v1x * v2y - v1y * v2x;
        let angle = f64::from(det).atan2(f64::from(dot)) * 180.0 / std::f64::consts::PI;
        if angle < -f64::from(max_angle_deg) {
            self.swing(i, -2.0 * max_angle_deg);
        }
        if angle > f64::from(max_angle_deg) {
            self.swing(i, 2.0 * max_angle_deg);
        }
    }

    fn swing(&mut self, i: usize, deg: f32) {
        let dx = self.x[i] - self.x[i - 1];
        let dy = self.y[i] - self.y[i - 1];
        let dz = self.z[i] - self.z[i - 1];
        let rad = (deg as f64).to_radians() as f32;
        let (s, c) = rad.sin_cos();
        self.x[i + 1] = c * dx - s * dy + self.x[i];
        self.y[i + 1] = s * dx + c * dy + self.y[i];
        self.z[i + 1] = dz + self.z[i];
    }

    fn prevent_hard_bends_2d(&mut self) {
        for i in (1..=PART_COUNT - 2).rev() {
            let mut angle = (f64::from(self.y[i + 1] - self.y[i])
                .atan2(f64::from(self.x[i + 1] - self.x[i]))
                - f64::from(self.y[i - 1] - self.y[i])
                    .atan2(f64::from(self.x[i - 1] - self.x[i])))
                * 57.2958;
            if angle > 360.0 {
                angle -= 360.0;
            }
            if angle < -360.0 {
                angle += 360.0;
            }
            let abs_a = angle.abs();
            if abs_a < 175.0 {
                self.replace_2d(i, angle, 176.0);
            }
            if abs_a > 185.0 {
                self.replace_2d(i, angle, 184.0);
            }
        }
    }

    fn replace_2d(&mut self, i: usize, signed_angle: f64, target_deg: f64) {
        let mut rad = target_deg / 57.2958;
        let dx = f64::from(self.x[i - 1] - self.x[i]);
        let dy = f64::from(self.y[i - 1] - self.y[i]);
        if signed_angle < 0.0 {
            rad = -rad;
        }
        let (s, c) = rad.sin_cos();
        self.x[i + 1] = (dx * c - dy * s + f64::from(self.x[i])) as f32;
        self.y[i + 1] = (dx * s + dy * c + f64::from(self.y[i])) as f32;
    }

    pub fn step(&mut self) {
        match self.kind {
            SimKind::Stick2d => {
                self.apply_gravity();
                self.prevent_clipping();
                self.prevent_hard_bends_2d();
                self.apply_motion(3);
                self.limit_length();
            }
            SimKind::Stick3d => {
                self.apply_gravity();
                self.prevent_clipping();
                self.prevent_self_clipping(32);
                self.apply_motion(3);
                self.prevent_self_clipping(32);
                for i in 1..(PART_COUNT - 2) {
                    self.prevent_hard_bend(i, 20.0);
                }
                self.limit_length();
            }
            SimKind::Dungeons => {
                self.apply_gravity();
                self.prevent_clipping();
                self.apply_motion(30);
                for i in 1..(PART_COUNT - 1) {
                    let max_bend = if i == PART_COUNT / 2 { 20.0 } else { 0.0 };
                    self.prevent_hard_bend(i, max_bend);
                }
                self.prevent_self_clipping(10);
                self.limit_length();
            }
        }
    }

    /// Runs one tick of cape physics from player motion inputs (`CapeHolder.simulate`).
    pub fn simulate_player(&mut self, input: &PlayerMotionInput, cfg: Config) {
        let d = input.cloak[0] - input.pos[0];
        let m = input.cloak[2] - input.pos[2];
        let n = input.y_body_rot_o + (input.y_body_rot - input.y_body_rot_o);
        let body_rad = n * 0.017_453_292_f32;
        let o = f64::from(body_rad.sin());
        let p = f64::from(-body_rad.cos());

        let mut height_mul = cfg.height_multiplier as f32;
        let strafe_mul = cfg.strafe_multiplier as f32;
        if input.underwater {
            height_mul *= 2.0;
        }
        let fall_drop = ((input.prev_pos[1] - input.pos[1]) * 10.0).clamp(0.0, 1.0);
        self.gravity = if input.underwater {
            cfg.gravity as f32 / 10.0
        } else {
            cfg.gravity as f32
        };

        let yaw_rad = (-f64::from(input.y_rot)).to_radians() as f32;
        let strafe = yaw_rad.cos() * (input.pos[0] - input.prev_pos[0]) as f32
            - yaw_rad.sin() * (input.pos[2] - input.prev_pos[2]) as f32;

        let sneak_kick = input.crouching && !self.sneaking;
        let mov_x = (d * o + m * p + fall_drop + if sneak_kick { 3.0 } else { 0.0 }) as f32;
        let mov_y = ((input.pos[1] - input.prev_pos[1]) * f64::from(height_mul)
            + if sneak_kick { 1.0 } else { 0.0 }) as f32;
        let mov_z = -strafe * strafe_mul;
        self.sneaking = input.crouching;

        let mut mov = Vec3::new(mov_x, mov_y, mov_z);
        if !cfg.compute_gravity_vector {
            let mut grav = Vec3::new(0.0, -1.0, 0.0);
            if input.visually_swimming {
                let rot = input.x_rot + 90.0;
                grav = grav.rotate_xy_deg(rot);
                mov = mov.rotate_xy_deg(rot);
            }
            self.set_gravity_direction(grav);
        }

        self.apply_movement(mov);
        self.step();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_positions_match_original_modes() {
        let sim2d = CapeSimulation::new(SimKind::Stick2d);
        let sim3d = CapeSimulation::new(SimKind::Stick3d);
        let simd = CapeSimulation::new(SimKind::Dungeons);

        for i in 0..PART_COUNT {
            assert_eq!(sim2d.y[i], -(i as f32));
            assert_eq!(sim2d.x[i], 0.0);
            assert_eq!(sim3d.y[i], -(i as f32));
            assert_eq!(sim3d.x[i], -(i as f32));
            assert_eq!(simd.y[i], -(i as f32));
            assert_eq!(simd.x[i], 0.0);
        }
    }

    #[test]
    fn limit_length_preserves_unit_segment_distances() {
        let cfg = Config::default();
        let input = PlayerMotionInput {
            pos: [1.0, 64.0, 0.0],
            prev_pos: [0.7, 64.0, 0.2],
            cloak: [0.8, 64.0, 0.1],
            y_body_rot: 45.0,
            y_body_rot_o: 45.0,
            y_rot: 45.0,
            ..Default::default()
        };
        for kind in [SimKind::Stick2d, SimKind::Stick3d, SimKind::Dungeons] {
            let mut sim = CapeSimulation::new(kind);
            for _ in 0..10 {
                sim.simulate_player(&input, cfg);
            }
            for i in 0..PART_COUNT - 1 {
                let dx = sim.x[i] - sim.x[i + 1];
                let dy = sim.y[i] - sim.y[i + 1];
                let dz = sim.z[i] - sim.z[i + 1];
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                assert!(
                    (dist - 1.0).abs() < 1.0e-3,
                    "{kind:?} segment {i} distance = {dist}"
                );
            }
        }
    }

    #[test]
    fn prevent_clipping_clamps_x_and_z_envelope() {
        let mut sim = CapeSimulation::new(SimKind::Stick3d);
        let cfg = Config::default();
        let input = PlayerMotionInput {
            pos: [5.0, 64.0, 5.0],
            prev_pos: [0.0, 64.0, 0.0],
            cloak: [0.0, 64.0, 0.0],
            y_body_rot: 0.0,
            y_body_rot_o: 0.0,
            y_rot: 0.0,
            ..Default::default()
        };
        for _ in 0..5 {
            sim.simulate_player(&input, cfg);
        }
        for i in 1..PART_COUNT {
            assert!(sim.x[i] <= sim.x[0] + 1.0e-5, "x[{i}] clipped front");
            let frac = i as f32 / PART_COUNT as f32;
            let max_z = frac * frac * 5.0 + 1.0e-4;
            assert!(
                (sim.z[0] - sim.z[i]).abs() <= max_z + 1.0,
                "z[{i}] diverged after constraint pass: dz={}",
                sim.z[0] - sim.z[i]
            );
        }
    }

    #[test]
    fn stick2d_keeps_z_zero_while_stick3d_responds_to_strafe() {
        let cfg = Config::default();
        let input = PlayerMotionInput {
            pos: [2.0, 64.0, 0.0],
            prev_pos: [0.0, 64.0, 0.0],
            cloak: [1.0, 64.0, 0.0],
            y_body_rot: 0.0,
            y_body_rot_o: 0.0,
            y_rot: 0.0,
            ..Default::default()
        };
        let mut sim2d = CapeSimulation::new(SimKind::Stick2d);
        let mut sim3d = CapeSimulation::new(SimKind::Stick3d);
        for _ in 0..5 {
            sim2d.simulate_player(&input, cfg);
            sim3d.simulate_player(&input, cfg);
        }
        assert!(sim2d.z.iter().all(|&z| z == 0.0));
        assert!(sim3d.z[0] != 0.0);
    }

    #[test]
    fn underwater_reduces_gravity_and_doubles_height_multiplier() {
        let cfg = Config::default();
        let mut air = CapeSimulation::new(SimKind::Stick3d);
        let mut water = CapeSimulation::new(SimKind::Stick3d);
        let base = PlayerMotionInput {
            pos: [0.0, 65.0, 0.0],
            prev_pos: [0.0, 64.0, 0.0],
            cloak: [0.0, 65.0, 0.0],
            ..Default::default()
        };
        let mut water_in = base;
        water_in.underwater = true;

        air.simulate_player(&base, cfg);
        water.simulate_player(&water_in, cfg);
        assert!((air.gravity - cfg.gravity as f32).abs() < 1.0e-5);
        assert!((water.gravity - cfg.gravity as f32 / 10.0).abs() < 1.0e-5);
        assert!(water.y[0] > air.y[0]);
    }

    #[test]
    fn crouch_adds_one_shot_impulse_only_on_transition() {
        let cfg = Config::default();
        let mut sim = CapeSimulation::new(SimKind::Stick3d);
        let mut input = PlayerMotionInput {
            crouching: true,
            ..Default::default()
        };
        sim.simulate_player(&input, cfg);
        let x_after_first = sim.x[0];
        let y_after_first = sim.y[0];
        assert!(x_after_first > 2.5);
        assert!(y_after_first > 0.5);

        sim.simulate_player(&input, cfg);
        assert_eq!(sim.x[0], x_after_first);
        assert_eq!(sim.y[0], y_after_first);

        input.crouching = false;
        sim.simulate_player(&input, cfg);
        assert!(!sim.sneaking);
    }

    #[test]
    fn visually_swimming_rotates_gravity_when_auto_gravity_off() {
        let mut cfg = Config::default();
        cfg.compute_gravity_vector = false;
        let mut sim = CapeSimulation::new(SimKind::Stick3d);
        let input = PlayerMotionInput {
            visually_swimming: true,
            x_rot: 0.0,
            ..Default::default()
        };
        sim.simulate_player(&input, cfg);
        // Rotated by 90 degrees from (0, -1, 0) -> (+1, 0, 0).
        assert!((sim.gravity_dir.x - 1.0).abs() < 1.0e-5);
        assert!(sim.gravity_dir.y.abs() < 1.0e-5);
    }

    #[test]
    fn compute_gravity_vector_preserves_externally_set_gravity() {
        let mut cfg = Config::default();
        cfg.compute_gravity_vector = true;
        let mut sim = CapeSimulation::new(SimKind::Stick3d);
        let custom = Vec3::new(0.0, 0.0, -1.0);
        sim.set_gravity_direction(custom);
        sim.simulate_player(&PlayerMotionInput::default(), cfg);
        assert_eq!(sim.gravity_dir, custom);
    }
}
