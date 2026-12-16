//! Per-player cape simulation state management, idle cleanup, warmup, and gravity vector calculation.

use crate::config::{CapeMovement, Config};
use crate::math::{Mat4, Vec3};
use crate::simulation::{CAPE_IDLE_TICKS, CapeSimulation, PlayerMotionInput, SimKind};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CapeKey {
    Local,
    Remote(u32),
}

#[derive(Clone, Debug)]
pub struct CapeHolderState {
    pub sim: Option<CapeSimulation>,
    pub dirty: bool,
    pub can_update_gravity_vector: bool,
    pub cape_idle_ticks: u32,
    pub underwater: bool,
}

impl Default for CapeHolderState {
    fn default() -> Self {
        Self {
            sim: None,
            dirty: false,
            can_update_gravity_vector: false,
            cape_idle_ticks: CAPE_IDLE_TICKS,
            underwater: false,
        }
    }
}

#[derive(Default)]
pub struct StateStore {
    holders: HashMap<CapeKey, CapeHolderState>,
}

static STATE: OnceLock<Mutex<StateStore>> = OnceLock::new();

fn with_store<R>(f: impl FnOnce(&mut StateStore) -> R) -> R {
    let lock = STATE.get_or_init(|| Mutex::new(StateStore::default()));
    let mut guard = match lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

impl StateStore {
    fn ensure_simulation(holder: &mut CapeHolderState, movement: CapeMovement) {
        let Some(kind) = SimKind::from_movement(movement) else {
            holder.sim = None;
            return;
        };
        let needs_create = holder.sim.as_ref().is_none_or(|sim| sim.kind != kind);
        if needs_create {
            holder.sim = Some(CapeSimulation::new(kind));
            holder.dirty = true;
        }
    }

    fn run_simulate(holder: &mut CapeHolderState, input: &PlayerMotionInput, cfg: Config) {
        Self::ensure_simulation(holder, cfg.cape_movement);
        if holder.sim.is_none() {
            return;
        }
        holder.can_update_gravity_vector = true;
        if holder.dirty {
            holder.dirty = false;
            if let Some(sim) = holder.sim.as_mut() {
                sim.apply_movement(Vec3::new(1.0, 1.0, 0.0));
                for _ in 0..5 {
                    sim.simulate_player(input, cfg);
                }
            }
        }
        if let Some(sim) = holder.sim.as_mut() {
            sim.simulate_player(input, cfg);
        }
    }

    pub fn tick(&mut self, key: CapeKey, input: &PlayerMotionInput, cfg: Config) {
        let holder = self.holders.entry(key).or_default();
        holder.underwater = input.underwater;
        if holder.cape_idle_ticks >= CAPE_IDLE_TICKS {
            holder.sim = None;
            return;
        }
        holder.cape_idle_ticks += 1;
        Self::run_simulate(holder, input, cfg);
    }

    pub fn mark_rendered_and_snapshot(
        &mut self,
        key: CapeKey,
        fallback_input: &PlayerMotionInput,
        cfg: Config,
        allow_gravity_update: bool,
        body_pose_mat: Mat4,
        body_yaw: f32,
    ) -> (Option<CapeSimulation>, bool) {
        let holder = self.holders.entry(key).or_default();
        holder.cape_idle_ticks = 0;

        if cfg.cape_movement == CapeMovement::Vanilla {
            holder.sim = None;
            return (None, holder.underwater || fallback_input.underwater);
        }

        let target_kind = SimKind::from_movement(cfg.cape_movement);
        if holder.sim.as_ref().map(|s| s.kind) != target_kind {
            Self::run_simulate(holder, fallback_input, cfg);
        }

        if cfg.compute_gravity_vector
            && allow_gravity_update
            && holder.can_update_gravity_vector
            && let Some(sim) = holder.sim.as_mut()
        {
            let grav = compute_gravity_vector(body_pose_mat, body_yaw);
            sim.set_gravity_direction(grav);
            holder.can_update_gravity_vector = false;
        }

        (
            holder.sim.clone(),
            holder.underwater || fallback_input.underwater,
        )
    }

    pub fn prune_remote(&mut self, alive_ids: &[u32]) {
        self.holders.retain(|key, _| match key {
            CapeKey::Local => true,
            CapeKey::Remote(id) => alive_ids.contains(id),
        });
    }

    pub fn clear(&mut self) {
        self.holders.clear();
    }
}

/// Computes cape-local gravity direction from the posed body matrix and `yBodyRot`
/// (`CustomCapeRenderLayer` computeGravityVector).
pub fn compute_gravity_vector(body_pose_mat: Mat4, body_yaw: f32) -> Vec3 {
    let p0 = body_pose_mat.transform_point3(Vec3::ZERO);
    let p1 = body_pose_mat.transform_point3(Vec3::Y);
    let dir = p1.sub(p0).normalize_or_zero();
    let angle = body_yaw - 90.0;
    let rad = (-angle) * 0.017_453_292_f32;
    let (s, c) = rad.sin_cos();
    Vec3::new(dir.x * c - dir.z * s, dir.y, dir.x * s + dir.z * c)
}

pub fn tick(key: CapeKey, input: &PlayerMotionInput, cfg: Config) {
    with_store(|s| s.tick(key, input, cfg));
}

pub fn mark_rendered_and_snapshot(
    key: CapeKey,
    fallback_input: &PlayerMotionInput,
    cfg: Config,
    allow_gravity_update: bool,
    body_pose_mat: Mat4,
    body_yaw: f32,
) -> (Option<CapeSimulation>, bool) {
    with_store(|s| {
        s.mark_rendered_and_snapshot(
            key,
            fallback_input,
            cfg,
            allow_gravity_update,
            body_pose_mat,
            body_yaw,
        )
    })
}

pub fn prune_remote(alive_ids: &[u32]) {
    with_store(|s| s.prune_remote(alive_ids));
}

pub fn clear_all() {
    with_store(StateStore::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_timeout_drops_simulation_and_recreates_on_render() {
        let mut store = StateStore::default();
        let cfg = Config::default();
        let input = PlayerMotionInput::default();

        // First render creates and warms up the simulation.
        let (sim, _) = store.mark_rendered_and_snapshot(
            CapeKey::Local,
            &input,
            cfg,
            true,
            Mat4::IDENTITY,
            0.0,
        );
        assert!(sim.is_some());

        // Tick for 100 ticks: simulation remains active while counting up.
        for _ in 0..CAPE_IDLE_TICKS {
            store.tick(CapeKey::Local, &input, cfg);
        }
        assert!(store.holders.get(&CapeKey::Local).unwrap().sim.is_some());

        // Tick 101 drops the idle simulation.
        store.tick(CapeKey::Local, &input, cfg);
        assert!(store.holders.get(&CapeKey::Local).unwrap().sim.is_none());

        // Rendering again recreates it immediately.
        let (sim_again, _) = store.mark_rendered_and_snapshot(
            CapeKey::Local,
            &input,
            cfg,
            true,
            Mat4::IDENTITY,
            0.0,
        );
        assert!(sim_again.is_some());
    }

    #[test]
    fn compute_gravity_vector_points_down_for_upright_player() {
        // Horizon's base_transform includes scale(-1, -1, 1), so model +Y maps to world -Y.
        let upright = Mat4::from_scale(-1.0, -1.0, 1.0);
        let g = compute_gravity_vector(upright, 0.0);
        assert!(g.x.abs() < 1.0e-5);
        assert!((g.y + 1.0).abs() < 1.0e-5);
        assert!(g.z.abs() < 1.0e-5);
    }

    #[test]
    fn prune_remote_keeps_local_and_removes_absent_remote_ids() {
        let mut store = StateStore::default();
        let cfg = Config::default();
        let input = PlayerMotionInput::default();

        store.mark_rendered_and_snapshot(
            CapeKey::Local,
            &input,
            cfg,
            false,
            Mat4::IDENTITY,
            0.0,
        );
        store.mark_rendered_and_snapshot(
            CapeKey::Remote(10),
            &input,
            cfg,
            false,
            Mat4::IDENTITY,
            0.0,
        );
        store.mark_rendered_and_snapshot(
            CapeKey::Remote(20),
            &input,
            cfg,
            false,
            Mat4::IDENTITY,
            0.0,
        );

        store.prune_remote(&[20]);
        assert!(store.holders.contains_key(&CapeKey::Local));
        assert!(!store.holders.contains_key(&CapeKey::Remote(10)));
        assert!(store.holders.contains_key(&CapeKey::Remote(20)));
    }
}
