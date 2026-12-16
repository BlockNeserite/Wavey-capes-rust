//! Rigid-plank backward elytra tilt calculation based on vanilla cape movement.

use crate::config::{
    Config, ELYTRA_MAX_ANGLE_MAX, ELYTRA_MAX_ANGLE_MIN, ELYTRA_SPREAD_MAX, ELYTRA_STRENGTH_MAX,
};
use std::f32::consts::FRAC_PI_2;

const MAX_TOTAL_PITCH_DEG: f32 = 85.0;
const GLIDE_FADE_TICKS: f32 = 4.0;

/// Computes adjusted `(pitch_x, yaw_y, roll_z)` elytra angles in radians so the wings
/// tilt back rigidly like a vanilla cape when walking/running without affecting gliding.
pub fn compute_elytra_angles(
    base_angles: [f32; 3],
    vanilla_cape_angles: [f32; 3],
    glide_ticks: f32,
    swim_amount: f32,
    auto_spin_attack: bool,
    cfg: Config,
) -> [f32; 3] {
    if !cfg.enabled || !cfg.elytra_tilt_enabled || auto_spin_attack {
        return base_angles;
    }
    if !glide_ticks.is_finite()
        || !swim_amount.is_finite()
        || !base_angles.iter().all(|v| v.is_finite())
        || !vanilla_cape_angles.iter().all(|v| v.is_finite())
    {
        return base_angles;
    }

    let strength = cfg.elytra_tilt_strength.clamp(0, ELYTRA_STRENGTH_MAX) as f32 / 100.0;
    if !(strength > 0.0) {
        return base_angles;
    }

    let glide_scale = if glide_ticks > 0.0 {
        (1.0 - glide_ticks / GLIDE_FADE_TICKS).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let swim_scale = 1.0 - swim_amount.clamp(0.0, 1.0);
    let pose_scale = glide_scale * swim_scale;
    if !(pose_scale > 0.0) {
        return base_angles;
    }

    let [flap, lean, _lean2] = vanilla_cape_angles;
    let lean_pos = lean.max(0.0);
    let raw_cape_deg = if cfg.elytra_fall_tilt {
        (lean_pos * 0.5 + flap).max(0.0)
    } else {
        lean_pos * 0.5
    };

    let max_extra_deg = cfg
        .elytra_max_angle
        .clamp(ELYTRA_MAX_ANGLE_MIN, ELYTRA_MAX_ANGLE_MAX) as f32;
    let extra_deg = (raw_cape_deg * strength * pose_scale).clamp(0.0, max_extra_deg);
    if !(extra_deg > 0.0) {
        return base_angles;
    }

    let headroom_rad = (MAX_TOTAL_PITCH_DEG.to_radians() - base_angles[0]).max(0.0);
    let applied_pitch_rad = extra_deg.to_radians().min(headroom_rad);

    let spread = cfg.elytra_spread.clamp(0, ELYTRA_SPREAD_MAX) as f32 / 100.0;
    let spread_headroom = (base_angles[2] + FRAC_PI_2).max(0.0);
    let applied_spread_rad = (applied_pitch_rad * spread).min(spread_headroom);

    [
        base_angles[0] + applied_pitch_rad,
        base_angles[1],
        base_angles[2] - applied_spread_rad,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const RESTING: [f32; 3] = [PI / 12.0, 0.0, -PI / 12.0];
    const CROUCHING: [f32; 3] = [PI * 2.0 / 9.0, 0.08726646, -PI / 4.0];

    #[test]
    fn disabled_or_zero_strength_returns_base_unchanged() {
        let moving = [10.0, 80.0, 0.0];

        let off_mod = Config {
            enabled: false,
            ..Config::default()
        };
        assert_eq!(
            compute_elytra_angles(RESTING, moving, 0.0, 0.0, false, off_mod),
            RESTING
        );

        let off_elytra = Config {
            elytra_tilt_enabled: false,
            ..Config::default()
        };
        assert_eq!(
            compute_elytra_angles(RESTING, moving, 0.0, 0.0, false, off_elytra),
            RESTING
        );

        let zero_strength = Config {
            elytra_tilt_strength: 0,
            ..Config::default()
        };
        assert_eq!(
            compute_elytra_angles(RESTING, moving, 0.0, 0.0, false, zero_strength),
            RESTING
        );
    }

    #[test]
    fn idle_and_backward_walk_do_not_tilt() {
        let cfg = Config::default();
        assert_eq!(
            compute_elytra_angles(RESTING, [0.0, 0.0, 0.0], 0.0, 0.0, false, cfg),
            RESTING
        );
        assert_eq!(
            compute_elytra_angles(RESTING, [0.0, -40.0, 0.0], 0.0, 0.0, false, cfg),
            RESTING
        );
    }

    #[test]
    fn walking_tilts_slightly_and_sprinting_tilts_more_with_zero_spread() {
        let cfg = Config::default();
        let walk = compute_elytra_angles(RESTING, [0.0, 75.0, 0.0], 0.0, 0.0, false, cfg);
        let sprint = compute_elytra_angles(RESTING, [0.0, 98.0, 0.0], 0.0, 0.0, false, cfg);

        assert!(walk[0] > RESTING[0]);
        assert!(sprint[0] > walk[0]);
        assert_eq!(walk[1], RESTING[1]);
        assert_eq!(walk[2], RESTING[2]);
        assert_eq!(sprint[1], RESTING[1]);
        assert_eq!(sprint[2], RESTING[2]);
    }

    #[test]
    fn fall_tilt_toggle_controls_flap_reaction_without_negative_tuck() {
        let with_fall = Config {
            elytra_fall_tilt: true,
            ..Config::default()
        };
        let without_fall = Config {
            elytra_fall_tilt: false,
            ..Config::default()
        };

        let falling = compute_elytra_angles(RESTING, [20.0, 40.0, 0.0], 0.0, 0.0, false, with_fall);
        let horizontal_only =
            compute_elytra_angles(RESTING, [20.0, 40.0, 0.0], 0.0, 0.0, false, without_fall);
        assert!(falling[0] > horizontal_only[0]);

        let jump_up =
            compute_elytra_angles(RESTING, [-6.0, 0.0, 0.0], 0.0, 0.0, false, with_fall);
        assert_eq!(jump_up, RESTING);
    }

    #[test]
    fn max_angle_and_total_pitch_ceiling_cap_tilt() {
        let capped = Config {
            elytra_tilt_strength: 200,
            elytra_max_angle: 15,
            ..Config::default()
        };
        let out = compute_elytra_angles(RESTING, [30.0, 150.0, 0.0], 0.0, 0.0, false, capped);
        assert!((out[0] - (RESTING[0] + 15.0_f32.to_radians())).abs() < 1e-5);

        let high = Config {
            elytra_tilt_strength: 200,
            elytra_max_angle: 70,
            ..Config::default()
        };
        let crouched =
            compute_elytra_angles(CROUCHING, [30.0, 150.0, 0.0], 0.0, 0.0, false, high);
        assert!((crouched[0] - MAX_TOTAL_PITCH_DEG.to_radians()).abs() < 1e-5);
    }

    #[test]
    fn gliding_swimming_and_riptide_suppress_extra_tilt() {
        let cfg = Config::default();
        let motion = [0.0, 90.0, 0.0];

        let no_glide = compute_elytra_angles(RESTING, motion, 0.0, 0.0, false, cfg);
        let half_glide = compute_elytra_angles(RESTING, motion, 2.0, 0.0, false, cfg);
        let full_glide = compute_elytra_angles(RESTING, motion, 4.0, 0.0, false, cfg);
        let deep_glide = compute_elytra_angles(RESTING, motion, 20.0, 0.0, false, cfg);

        assert!((half_glide[0] - RESTING[0] - 0.5 * (no_glide[0] - RESTING[0])).abs() < 1e-5);
        assert_eq!(full_glide, RESTING);
        assert_eq!(deep_glide, RESTING);

        let half_swim = compute_elytra_angles(RESTING, motion, 0.0, 0.5, false, cfg);
        let full_swim = compute_elytra_angles(RESTING, motion, 0.0, 1.0, false, cfg);
        assert!((half_swim[0] - RESTING[0] - 0.5 * (no_glide[0] - RESTING[0])).abs() < 1e-5);
        assert_eq!(full_swim, RESTING);

        let riptide = compute_elytra_angles(RESTING, motion, 0.0, 0.0, true, cfg);
        assert_eq!(riptide, RESTING);
    }

    #[test]
    fn spread_opens_wings_proportionally_and_clamps_to_half_pi() {
        let half_spread = Config {
            elytra_spread: 50,
            ..Config::default()
        };
        let out = compute_elytra_angles(RESTING, [0.0, 80.0, 0.0], 0.0, 0.0, false, half_spread);
        let delta_pitch = out[0] - RESTING[0];
        let delta_spread = RESTING[2] - out[2];
        assert!(delta_pitch > 0.0);
        assert!((delta_spread - 0.5 * delta_pitch).abs() < 1e-5);

        let wide_spread = Config {
            elytra_tilt_strength: 200,
            elytra_max_angle: 70,
            elytra_spread: 100,
            ..Config::default()
        };
        let crouched =
            compute_elytra_angles(CROUCHING, [30.0, 150.0, 0.0], 0.0, 0.0, false, wide_spread);
        assert!(crouched[2] >= -FRAC_PI_2 - 1e-6);
    }

    #[test]
    fn nan_inputs_return_base_without_panicking() {
        let cfg = Config::default();
        assert_eq!(
            compute_elytra_angles(RESTING, [f32::NAN, 80.0, 0.0], 0.0, 0.0, false, cfg),
            RESTING
        );
        assert_eq!(
            compute_elytra_angles(RESTING, [0.0, 80.0, 0.0], f32::NAN, 0.0, false, cfg),
            RESTING
        );
        assert_eq!(
            compute_elytra_angles(RESTING, [0.0, 80.0, 0.0], 0.0, f32::NAN, false, cfg),
            RESTING
        );
    }
}
