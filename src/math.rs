//! Zero-dependency 3D vector and column-major 4x4 matrix math matching `glam` and JOML layouts.

/// A 3D floating-point vector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const Y: Self = Self::new(0.0, 1.0, 0.0);

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }

    #[inline]
    pub fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }

    #[inline]
    pub fn scale(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }

    #[inline]
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    #[inline]
    pub fn cross(self, rhs: Self) -> Self {
        Self::new(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Normalizes the vector, returning zero if its length is below `1e-4`.
    #[inline]
    pub fn normalize_or_zero(self) -> Self {
        let len = self.length();
        if len < 1.0e-4 || !len.is_finite() {
            Self::ZERO
        } else {
            self.scale(1.0 / len)
        }
    }

    /// Rotates X and Y around the Z axis by `deg` degrees (matches Wavey Capes `Vector3.rotateDegrees`).
    #[inline]
    pub fn rotate_xy_deg(self, deg: f32) -> Self {
        let rad = (deg as f64).to_radians() as f32;
        let (s, c) = rad.sin_cos();
        Self::new(c * self.x - s * self.y, s * self.x + c * self.y, self.z)
    }

    #[inline]
    pub const fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
}

/// Column-major 4x4 matrix matching `glam::Mat4::to_cols_array()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub cols: [f32; 16],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Self = Self {
        cols: [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ],
    };

    #[inline]
    pub const fn from_cols_array(cols: [f32; 16]) -> Self {
        Self { cols }
    }

    #[inline]
    pub const fn to_cols_array(self) -> [f32; 16] {
        self.cols
    }

    #[inline]
    pub fn from_translation(x: f32, y: f32, z: f32) -> Self {
        Self {
            cols: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                x,   y,   z,   1.0,
            ],
        }
    }

    #[inline]
    pub fn from_scale(x: f32, y: f32, z: f32) -> Self {
        Self {
            cols: [
                x,   0.0, 0.0, 0.0,
                0.0, y,   0.0, 0.0,
                0.0, 0.0, z,   0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    #[inline]
    pub fn from_rotation_x(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self {
            cols: [
                1.0, 0.0, 0.0, 0.0,
                0.0, c,   s,   0.0,
                0.0, -s,  c,   0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    #[inline]
    pub fn from_rotation_y(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self {
            cols: [
                c,   0.0, -s,  0.0,
                0.0, 1.0, 0.0, 0.0,
                s,   0.0, c,   0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    #[inline]
    pub fn from_rotation_z(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self {
            cols: [
                c,   s,   0.0, 0.0,
                -s,  c,   0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
        }
    }

    /// Euler ZYX rotation (`Rz(z) * Ry(y) * Rx(x)`), matching `glam::Quat::from_euler(EulerRot::ZYX, z, y, x)`.
    #[inline]
    pub fn from_euler_zyx(z: f32, y: f32, x: f32) -> Self {
        Self::from_rotation_z(z)
            .mul(Self::from_rotation_y(y))
            .mul(Self::from_rotation_x(x))
    }

    /// Standard column-major matrix product `self * rhs`.
    #[inline]
    pub fn mul(self, rhs: Self) -> Self {
        let a = &self.cols;
        let b = &rhs.cols;
        let mut out = [0.0_f32; 16];
        for c in 0..4 {
            let bc = c * 4;
            let b0 = b[bc];
            let b1 = b[bc + 1];
            let b2 = b[bc + 2];
            let b3 = b[bc + 3];
            for r in 0..4 {
                out[bc + r] =
                    a[r] * b0 + a[4 + r] * b1 + a[8 + r] * b2 + a[12 + r] * b3;
            }
        }
        Self { cols: out }
    }

    /// Applies Horizon `ModelPart.translateAndRotate` and scale (`pose = [x, y, z, xRot, yRot, zRot, sx, sy, sz]`).
    #[inline]
    pub fn posed(base: Self, pose: [f32; 9]) -> Self {
        base.mul(Self::from_translation(
            pose[0] / 16.0,
            pose[1] / 16.0,
            pose[2] / 16.0,
        ))
        .mul(Self::from_euler_zyx(pose[5], pose[4], pose[3]))
        .mul(Self::from_scale(pose[6], pose[7], pose[8]))
    }

    /// Transforms a 3D point using the affine 4x4 matrix (with `w = 1`).
    #[inline]
    pub fn transform_point3(self, p: Vec3) -> Vec3 {
        let c = &self.cols;
        Vec3::new(
            c[0] * p.x + c[4] * p.y + c[8] * p.z + c[12],
            c[1] * p.x + c[5] * p.y + c[9] * p.z + c[13],
            c[2] * p.x + c[6] * p.y + c[10] * p.z + c[14],
        )
    }
}

/// Packs a unit normal vector into Horizon's `[i8; 4]` entity vertex normal format (`w = -127` for two-sided entity lighting).
#[inline]
pub fn pack_normal(n: Vec3) -> [i8; 4] {
    let pack = |v: f32| (v.clamp(-1.0, 1.0) * 127.0) as i8;
    [pack(n.x), pack(n.y), pack(n.z), -127]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1.0e-5
    }

    #[test]
    fn mat4_translation_and_rotation_transform_point() {
        let m = Mat4::from_translation(1.0, 2.0, 3.0).mul(Mat4::from_rotation_y(FRAC_PI_2));
        let p = m.transform_point3(Vec3::new(1.0, 0.0, 0.0));
        // Ry(+pi/2) maps (1, 0, 0) -> (0, 0, -1) in right-handed coordinates.
        assert!(approx(p.x, 1.0));
        assert!(approx(p.y, 2.0));
        assert!(approx(p.z, 2.0));
    }

    #[test]
    fn mat4_euler_zyx_matches_axis_order() {
        let m = Mat4::from_euler_zyx(0.3, -0.5, 0.7);
        let p = Vec3::new(0.4, -0.8, 1.2);
        let r1 = m.transform_point3(p);
        let r2 = Mat4::from_rotation_z(0.3)
            .mul(Mat4::from_rotation_y(-0.5))
            .mul(Mat4::from_rotation_x(0.7))
            .transform_point3(p);
        assert!(approx(r1.x, r2.x));
        assert!(approx(r1.y, r2.y));
        assert!(approx(r1.z, r2.z));
    }

    #[test]
    fn mat4_posed_applies_texel_offset_rotation_and_scale() {
        let pose = [16.0, -8.0, 4.0, 0.0, PI, 0.0, 2.0, 2.0, 2.0];
        let m = Mat4::posed(Mat4::IDENTITY, pose);
        let p = m.transform_point3(Vec3::new(1.0, 0.5, 0.0));
        assert!(approx(p.x, 1.0 - 2.0));
        assert!(approx(p.y, -0.5 + 1.0));
        assert!(approx(p.z, 0.25));
    }

    #[test]
    fn vec3_rotate_xy_deg_matches_2d_rotation() {
        let v = Vec3::new(0.0, -1.0, 0.5).rotate_xy_deg(90.0);
        assert!(approx(v.x, 1.0));
        assert!(approx(v.y, 0.0));
        assert!(approx(v.z, 0.5));
    }

    #[test]
    fn pack_normal_sets_two_sided_lighting_flag() {
        let n = pack_normal(Vec3::new(0.0, 1.0, -1.0));
        assert_eq!(n, [0, 127, -127, -127]);
    }
}
