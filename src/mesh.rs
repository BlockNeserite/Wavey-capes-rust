//! Smooth and Blocky 16-segment cape geometry builder matching original `CustomCapeRenderer.java`.

use crate::config::{CapeMovement, CapeStyle, Config, WindMode};
use crate::math::{Mat4, Vec3, pack_normal};
use crate::simulation::{CapeSimulation, PART_COUNT};

const HALF_W: f32 = 0.3125; // 5 / 16
const SLICE_H: f32 = 0.0625; // 1 / 16
const DEPTH: f32 = -0.0625; // -1 / 16

const INV_W: f32 = 1.0 / 64.0;
const INV_H: f32 = 1.0 / 32.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapeVertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub normal: [i8; 4],
}

/// Computes per-slice wave swing in degrees (`CustomCapeRenderer.getNatrualWindSwing`).
#[inline]
pub fn natural_wind_swing(
    part: usize,
    underwater: bool,
    wind_mode: WindMode,
    time_ms: u64,
) -> f32 {
    if wind_mode != WindMode::Waves {
        return 0.0;
    }
    let divisor = if underwater { 9 } else { 3 };
    let t = ((time_ms / divisor) % 360) as f32;
    let frac = (part + 1) as f32 / PART_COUNT as f32;
    let angle = f64::from(frac * 360.0 - t).to_radians();
    (angle.sin() * 3.0) as f32
}

#[inline]
fn sim_rotation_deg(sim: &CapeSimulation, partial: f32, part: usize) -> f32 {
    let idx = if part >= PART_COUNT - 1 {
        PART_COUNT - 2
    } else {
        part
    };
    let p0 = sim.lerp_point(idx, partial);
    let p1 = sim.lerp_point(idx + 1, partial);
    let angle = f64::from(p1.x - p0.x)
        .atan2(f64::from(p1.y - p0.y))
        .to_degrees()
        + 180.0;
    angle as f32
}

/// Computes the world-space transform matrix for cape slice `part`.
pub fn part_matrix(
    body_mat: Mat4,
    part: usize,
    partial: f32,
    sim: Option<&CapeSimulation>,
    vanilla_angles: [f32; 3],
    wind: f32,
    movement: CapeMovement,
) -> Mat4 {
    if movement == CapeMovement::Vanilla {
        let [flap, lean, lean2] = vanilla_angles;
        return body_mat
            .mul(Mat4::from_translation(0.0, 0.0, 0.125))
            .mul(Mat4::from_rotation_x(
                (6.0 + lean / 2.0 + flap + wind).to_radians(),
            ))
            .mul(Mat4::from_rotation_z((lean2 / 2.0).to_radians()))
            .mul(Mat4::from_rotation_y((180.0 - lean2 / 2.0).to_radians()));
    }

    let Some(sim) = sim else {
        return body_mat;
    };

    let p0 = sim.lerp_point(0, partial);
    let pi = sim.lerp_point(part, partial);
    let x = (pi.x - p0.x).min(0.0);
    let y = p0.y - part as f32 - pi.y;
    let z = p0.z - pi.z;
    let rot = sim_rotation_deg(sim, partial, part);
    let part_y = part as f32 / 16.0;

    body_mat
        .mul(Mat4::from_translation(0.0, 0.0, 0.125))
        .mul(Mat4::from_rotation_x((6.0 + wind).to_radians()))
        .mul(Mat4::from_rotation_y(180.0_f32.to_radians()))
        .mul(Mat4::from_translation(-z / 16.0, y / 16.0, x / 16.0))
        .mul(Mat4::from_translation(0.0, 0.03, -0.03))
        .mul(Mat4::from_translation(0.0, part_y, 0.0))
        .mul(Mat4::from_rotation_x((-rot).to_radians()))
        .mul(Mat4::from_translation(0.0, -part_y, 0.0))
        .mul(Mat4::from_translation(0.0, -0.03, 0.03))
}

#[inline]
fn map_uv(atlas_uv: [f32; 4], u: f32, v: f32) -> [f32; 2] {
    [
        atlas_uv[0] + (atlas_uv[2] - atlas_uv[0]) * u,
        atlas_uv[1] + (atlas_uv[3] - atlas_uv[1]) * v,
    ]
}

#[inline]
fn quad_outward_normal(p: [Vec3; 4]) -> Vec3 {
    p[1].sub(p[0]).cross(p[2].sub(p[0])).normalize_or_zero()
}

fn push_flat_quad(
    out: &mut Vec<CapeVertex>,
    atlas_uv: [f32; 4],
    pos: [Vec3; 4],
    uvs: [(f32, f32); 4],
) {
    let normal = pack_normal(quad_outward_normal(pos));
    for i in 0..4 {
        out.push(CapeVertex {
            pos: pos[i].to_array(),
            uv: map_uv(atlas_uv, uvs[i].0, uvs[i].1),
            normal,
        });
    }
}

fn push_smooth_quad(
    out: &mut Vec<CapeVertex>,
    atlas_uv: [f32; 4],
    pos: [Vec3; 4],
    uvs: [(f32, f32); 4],
    normals: [Vec3; 4],
) {
    for i in 0..4 {
        out.push(CapeVertex {
            pos: pos[i].to_array(),
            uv: map_uv(atlas_uv, uvs[i].0, uvs[i].1),
            normal: pack_normal(normals[i]),
        });
    }
}

/// Builds Wavey Capes geometry for one player cape.
#[allow(clippy::too_many_arguments)]
pub fn build_cape_mesh(
    body_mat: Mat4,
    partial: f32,
    atlas_uv: [f32; 4],
    sim: Option<&CapeSimulation>,
    vanilla_angles: [f32; 3],
    underwater: bool,
    cfg: Config,
    time_ms: u64,
) -> Vec<CapeVertex> {
    let mut mats = [Mat4::IDENTITY; PART_COUNT];
    for (part, slot) in mats.iter_mut().enumerate() {
        let wind = natural_wind_swing(part, underwater, cfg.wind_mode, time_ms);
        *slot = part_matrix(
            body_mat,
            part,
            partial,
            sim,
            vanilla_angles,
            wind,
            cfg.cape_movement,
        );
    }

    match cfg.cape_style {
        CapeStyle::Smooth => build_smooth(&mats, atlas_uv),
        CapeStyle::Blocky => build_blocky(&mats, atlas_uv),
    }
}

fn build_smooth(mats: &[Mat4; PART_COUNT], atlas_uv: [f32; 4]) -> Vec<CapeVertex> {
    let mut front_normals = [Vec3::ZERO; PART_COUNT];
    let mut back_normals = [Vec3::ZERO; PART_COUNT];

    for part in 0..PART_COUNT {
        let prev_m = mats[part.saturating_sub(1)];
        let cur_m = mats[part];
        let y0 = part as f32 * SLICE_H;
        let y1 = (part + 1) as f32 * SLICE_H;

        let fp0 = prev_m.transform_point3(Vec3::new(HALF_W, y0, DEPTH));
        let fp1 = prev_m.transform_point3(Vec3::new(-HALF_W, y0, DEPTH));
        let fp2 = cur_m.transform_point3(Vec3::new(HALF_W, y1, DEPTH));
        front_normals[part] = fp1.sub(fp0).cross(fp2.sub(fp0)).normalize_or_zero();

        let bp0 = prev_m.transform_point3(Vec3::new(-HALF_W, y0, 0.0));
        let bp1 = prev_m.transform_point3(Vec3::new(HALF_W, y0, 0.0));
        let bp2 = cur_m.transform_point3(Vec3::new(-HALF_W, y1, 0.0));
        back_normals[part] = bp1.sub(bp0).cross(bp2.sub(bp0)).normalize_or_zero();
    }

    let mut out = Vec::with_capacity(264);

    // Top cap
    {
        let m0 = mats[0];
        let u1 = 1.0 * INV_W;
        let u11 = 11.0 * INV_W;
        let v0 = 0.0;
        let v1 = 1.0 * INV_H;
        push_flat_quad(
            &mut out,
            atlas_uv,
            [
                m0.transform_point3(Vec3::new(HALF_W, 0.0, 0.0)),
                m0.transform_point3(Vec3::new(-HALF_W, 0.0, 0.0)),
                m0.transform_point3(Vec3::new(-HALF_W, 0.0, DEPTH)),
                m0.transform_point3(Vec3::new(HALF_W, 0.0, DEPTH)),
            ],
            [(u11, v1), (u1, v1), (u1, v0), (u11, v0)],
        );
    }

    for part in 0..PART_COUNT {
        let prev_m = mats[part.saturating_sub(1)];
        let cur_m = mats[part];
        let y0 = part as f32 * SLICE_H;
        let y1 = (part + 1) as f32 * SLICE_H;

        let v_top = (part + 1) as f32 * INV_H;
        let v_bot = (part + 2) as f32 * INV_H;

        // Bottom cap on the last segment
        if part == PART_COUNT - 1 {
            let u11 = 11.0 * INV_W;
            let u21 = 21.0 * INV_W;
            let v0 = 0.0;
            let v1 = 1.0 * INV_H;
            push_flat_quad(
                &mut out,
                atlas_uv,
                [
                    cur_m.transform_point3(Vec3::new(HALF_W, 1.0, DEPTH)),
                    cur_m.transform_point3(Vec3::new(-HALF_W, 1.0, DEPTH)),
                    cur_m.transform_point3(Vec3::new(-HALF_W, 1.0, 0.0)),
                    cur_m.transform_point3(Vec3::new(HALF_W, 1.0, 0.0)),
                ],
                [(u21, v0), (u11, v0), (u11, v1), (u21, v1)],
            );
        }

        // Left edge (-HALF_W)
        {
            let u0 = 0.0;
            let u1 = 1.0 * INV_W;
            push_flat_quad(
                &mut out,
                atlas_uv,
                [
                    cur_m.transform_point3(Vec3::new(-HALF_W, y1, 0.0)),
                    cur_m.transform_point3(Vec3::new(-HALF_W, y1, DEPTH)),
                    prev_m.transform_point3(Vec3::new(-HALF_W, y0, DEPTH)),
                    prev_m.transform_point3(Vec3::new(-HALF_W, y0, 0.0)),
                ],
                [(u0, v_bot), (u1, v_bot), (u1, v_top), (u0, v_top)],
            );
        }

        // Right edge (+HALF_W)
        {
            let u11 = 11.0 * INV_W;
            let u12 = 12.0 * INV_W;
            push_flat_quad(
                &mut out,
                atlas_uv,
                [
                    cur_m.transform_point3(Vec3::new(HALF_W, y1, DEPTH)),
                    cur_m.transform_point3(Vec3::new(HALF_W, y1, 0.0)),
                    prev_m.transform_point3(Vec3::new(HALF_W, y0, 0.0)),
                    prev_m.transform_point3(Vec3::new(HALF_W, y0, DEPTH)),
                ],
                [(u11, v_bot), (u12, v_bot), (u12, v_top), (u11, v_top)],
            );
        }

        // Front face (z = DEPTH, smooth averaged normals)
        {
            let u1 = 1.0 * INV_W;
            let u11 = 11.0 * INV_W;
            let n_top = front_normals[part]
                .add(front_normals[part.saturating_sub(1)])
                .scale(0.5)
                .normalize_or_zero();
            let n_bot = front_normals[part]
                .add(front_normals[(part + 1).min(PART_COUNT - 1)])
                .scale(0.5)
                .normalize_or_zero();
            push_smooth_quad(
                &mut out,
                atlas_uv,
                [
                    prev_m.transform_point3(Vec3::new(HALF_W, y0, DEPTH)),
                    prev_m.transform_point3(Vec3::new(-HALF_W, y0, DEPTH)),
                    cur_m.transform_point3(Vec3::new(-HALF_W, y1, DEPTH)),
                    cur_m.transform_point3(Vec3::new(HALF_W, y1, DEPTH)),
                ],
                [(u11, v_top), (u1, v_top), (u1, v_bot), (u11, v_bot)],
                [n_top, n_top, n_bot, n_bot],
            );
        }

        // Back face (z = 0.0, smooth averaged normals, outward winding)
        {
            let u12 = 12.0 * INV_W;
            let u22 = 22.0 * INV_W;
            let n_top = back_normals[part]
                .add(back_normals[part.saturating_sub(1)])
                .scale(0.5)
                .normalize_or_zero();
            let n_bot = back_normals[part]
                .add(back_normals[(part + 1).min(PART_COUNT - 1)])
                .scale(0.5)
                .normalize_or_zero();
            push_smooth_quad(
                &mut out,
                atlas_uv,
                [
                    prev_m.transform_point3(Vec3::new(-HALF_W, y0, 0.0)),
                    prev_m.transform_point3(Vec3::new(HALF_W, y0, 0.0)),
                    cur_m.transform_point3(Vec3::new(HALF_W, y1, 0.0)),
                    cur_m.transform_point3(Vec3::new(-HALF_W, y1, 0.0)),
                ],
                [(u22, v_top), (u12, v_top), (u12, v_bot), (u22, v_bot)],
                [n_top, n_top, n_bot, n_bot],
            );
        }
    }

    out
}

fn build_blocky(mats: &[Mat4; PART_COUNT], atlas_uv: [f32; 4]) -> Vec<CapeVertex> {
    let mut out = Vec::with_capacity(384);

    for (part, m) in mats.iter().enumerate() {
        let y0 = part as f32 * SLICE_H;
        let y1 = (part + 1) as f32 * SLICE_H;

        let u0 = 0.0;
        let u1 = 1.0 * INV_W;
        let u11 = 11.0 * INV_W;
        let u12 = 12.0 * INV_W;
        let u21 = 21.0 * INV_W;
        let u22 = 22.0 * INV_W;

        let v_cap0 = part as f32 * INV_H;
        let v_cap1 = (part + 1) as f32 * INV_H;
        let v_side0 = (part + 1) as f32 * INV_H;
        let v_side1 = (part + 2) as f32 * INV_H;

        // Top
        push_flat_quad(
            &mut out,
            atlas_uv,
            [
                m.transform_point3(Vec3::new(HALF_W, y0, 0.0)),
                m.transform_point3(Vec3::new(-HALF_W, y0, 0.0)),
                m.transform_point3(Vec3::new(-HALF_W, y0, DEPTH)),
                m.transform_point3(Vec3::new(HALF_W, y0, DEPTH)),
            ],
            [(u11, v_cap1), (u1, v_cap1), (u1, v_cap0), (u11, v_cap0)],
        );

        // Bottom
        push_flat_quad(
            &mut out,
            atlas_uv,
            [
                m.transform_point3(Vec3::new(HALF_W, y1, DEPTH)),
                m.transform_point3(Vec3::new(-HALF_W, y1, DEPTH)),
                m.transform_point3(Vec3::new(-HALF_W, y1, 0.0)),
                m.transform_point3(Vec3::new(HALF_W, y1, 0.0)),
            ],
            [(u21, v_cap0), (u11, v_cap0), (u11, v_cap1), (u21, v_cap1)],
        );

        // Left
        push_flat_quad(
            &mut out,
            atlas_uv,
            [
                m.transform_point3(Vec3::new(-HALF_W, y1, 0.0)),
                m.transform_point3(Vec3::new(-HALF_W, y1, DEPTH)),
                m.transform_point3(Vec3::new(-HALF_W, y0, DEPTH)),
                m.transform_point3(Vec3::new(-HALF_W, y0, 0.0)),
            ],
            [(u0, v_side1), (u1, v_side1), (u1, v_side0), (u0, v_side0)],
        );

        // Right
        push_flat_quad(
            &mut out,
            atlas_uv,
            [
                m.transform_point3(Vec3::new(HALF_W, y1, DEPTH)),
                m.transform_point3(Vec3::new(HALF_W, y1, 0.0)),
                m.transform_point3(Vec3::new(HALF_W, y0, 0.0)),
                m.transform_point3(Vec3::new(HALF_W, y0, DEPTH)),
            ],
            [
                (u11, v_side1),
                (u12, v_side1),
                (u12, v_side0),
                (u11, v_side0),
            ],
        );

        // Front
        push_flat_quad(
            &mut out,
            atlas_uv,
            [
                m.transform_point3(Vec3::new(HALF_W, y0, DEPTH)),
                m.transform_point3(Vec3::new(-HALF_W, y0, DEPTH)),
                m.transform_point3(Vec3::new(-HALF_W, y1, DEPTH)),
                m.transform_point3(Vec3::new(HALF_W, y1, DEPTH)),
            ],
            [
                (u11, v_side0),
                (u1, v_side0),
                (u1, v_side1),
                (u11, v_side1),
            ],
        );

        // Back
        push_flat_quad(
            &mut out,
            atlas_uv,
            [
                m.transform_point3(Vec3::new(-HALF_W, y0, 0.0)),
                m.transform_point3(Vec3::new(HALF_W, y0, 0.0)),
                m.transform_point3(Vec3::new(HALF_W, y1, 0.0)),
                m.transform_point3(Vec3::new(-HALF_W, y1, 0.0)),
            ],
            [
                (u22, v_side0),
                (u12, v_side0),
                (u12, v_side1),
                (u22, v_side1),
            ],
        );
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::{PlayerMotionInput, SimKind};

    fn check_mesh_invariants(verts: &[CapeVertex], atlas: [f32; 4], expected_len: usize) {
        assert_eq!(verts.len(), expected_len);
        assert_eq!(verts.len() % 4, 0);
        for v in verts {
            assert!(v.pos.iter().all(|x| x.is_finite()));
            assert!(v.uv.iter().all(|x| x.is_finite()));
            assert!(
                v.uv[0] >= atlas[0] - 1.0e-6 && v.uv[0] <= atlas[2] + 1.0e-6,
                "u out of bounds: {}",
                v.uv[0]
            );
            assert!(
                v.uv[1] >= atlas[1] - 1.0e-6 && v.uv[1] <= atlas[3] + 1.0e-6,
                "v out of bounds: {}",
                v.uv[1]
            );
            assert_eq!(v.normal[3], -127);
        }
        // Every quad must match its own packed normal in winding direction.
        for q in verts.chunks_exact(4) {
            let p0 = Vec3::new(q[0].pos[0], q[0].pos[1], q[0].pos[2]);
            let p1 = Vec3::new(q[1].pos[0], q[1].pos[1], q[1].pos[2]);
            let p2 = Vec3::new(q[2].pos[0], q[2].pos[1], q[2].pos[2]);
            let geom = p1.sub(p0).cross(p2.sub(p0)).normalize_or_zero();
            let packed = Vec3::new(
                q[0].normal[0] as f32 / 127.0,
                q[0].normal[1] as f32 / 127.0,
                q[0].normal[2] as f32 / 127.0,
            );
            assert!(
                geom.dot(packed) > 0.5,
                "quad winding disagrees with normal: geom={geom:?}, packed={packed:?}"
            );
        }
    }

    #[test]
    fn smooth_and_blocky_emit_expected_vertex_counts_and_outward_winding() {
        let atlas = [0.1, 0.2, 0.5, 0.8];
        let mut cfg = Config::default();
        cfg.cape_movement = CapeMovement::Vanilla;

        cfg.cape_style = CapeStyle::Smooth;
        let smooth = build_cape_mesh(
            Mat4::IDENTITY,
            1.0,
            atlas,
            None,
            [0.0, 0.0, 0.0],
            false,
            cfg,
            0,
        );
        check_mesh_invariants(&smooth, atlas, 264);

        cfg.cape_style = CapeStyle::Blocky;
        let blocky = build_cape_mesh(
            Mat4::IDENTITY,
            1.0,
            atlas,
            None,
            [0.0, 0.0, 0.0],
            false,
            cfg,
            0,
        );
        check_mesh_invariants(&blocky, atlas, 384);
    }

    #[test]
    fn all_four_movement_modes_produce_valid_geometry() {
        let atlas = [0.0, 0.0, 1.0, 1.0];
        let mut cfg = Config::default();
        cfg.wind_mode = WindMode::Waves;

        let input = PlayerMotionInput {
            pos: [1.0, 64.0, 0.5],
            prev_pos: [0.6, 64.0, 0.2],
            cloak: [0.8, 64.0, 0.4],
            y_body_rot: 30.0,
            y_body_rot_o: 25.0,
            y_rot: 30.0,
            ..Default::default()
        };

        for movement in [
            CapeMovement::Vanilla,
            CapeMovement::BasicSimulation,
            CapeMovement::BasicSimulation3d,
            CapeMovement::Dungeons,
        ] {
            cfg.cape_movement = movement;
            let sim = SimKind::from_movement(movement).map(|kind| {
                let mut s = CapeSimulation::new(kind);
                for _ in 0..8 {
                    s.simulate_player(&input, cfg);
                }
                s
            });
            for style in [CapeStyle::Smooth, CapeStyle::Blocky] {
                cfg.cape_style = style;
                let expected = if style == CapeStyle::Smooth { 264 } else { 384 };
                let verts = build_cape_mesh(
                    Mat4::from_scale(-1.0, -1.0, 1.0),
                    0.5,
                    atlas,
                    sim.as_ref(),
                    [2.0, 10.0, -4.0],
                    false,
                    cfg,
                    1234,
                );
                check_mesh_invariants(&verts, atlas, expected);
            }
        }
    }

    #[test]
    fn wind_swing_none_is_zero_and_waves_oscillate_slower_underwater() {
        assert_eq!(natural_wind_swing(0, false, WindMode::None, 1000), 0.0);
        let air = natural_wind_swing(7, false, WindMode::Waves, 150);
        let water = natural_wind_swing(7, true, WindMode::Waves, 150);
        assert!(air.abs() > 0.01);
        assert_ne!(air, water);
        assert_eq!(
            natural_wind_swing(7, true, WindMode::Waves, 900),
            natural_wind_swing(7, false, WindMode::Waves, 300)
        );
    }

    #[test]
    fn smooth_normals_average_between_bent_slices() {
        let mut sim = CapeSimulation::new(SimKind::Stick3d);
        let cfg = Config::default();
        let input = PlayerMotionInput {
            pos: [2.0, 64.0, 0.0],
            prev_pos: [0.0, 64.0, 0.0],
            cloak: [0.0, 64.0, 0.0],
            ..Default::default()
        };
        for _ in 0..6 {
            sim.simulate_player(&input, cfg);
        }
        let verts = build_cape_mesh(
            Mat4::IDENTITY,
            1.0,
            [0.0, 0.0, 1.0, 1.0],
            Some(&sim),
            [0.0; 3],
            false,
            cfg,
            0,
        );
        // Bottom vertices of slice 4 front quad share the same averaged normal as top vertices of slice 5 front quad.
        // Layout per slice (after 1 top cap at part==0):
        // Slice 0: top(4) + bottom(none) + left(4) + right(4) + front(4) + back(4) = 20 verts (front starts at 12, back at 16).
        // Slices 1..14: left(4) + right(4) + front(4) + back(4) = 16 verts each (front starts at +8).
        let s4_front_start = 20 + 3 * 16 + 8;
        let s5_front_start = 20 + 4 * 16 + 8;
        assert_eq!(verts[s4_front_start + 2].normal, verts[s5_front_start].normal);
        assert_eq!(
            verts[s4_front_start + 3].normal,
            verts[s5_front_start + 1].normal
        );
    }
}
