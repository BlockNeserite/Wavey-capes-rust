//! Wavey Capes port for Horizon (Minecraft 26.3).
//! Original mod by tr7zw (v1.11.3).

pub mod config;
pub mod elytra;
pub mod math;
pub mod mesh;
pub mod simulation;
pub mod state;

use math::Mat4;
use mesh::CapeVertex;
use mod_api::{
    self, ClientHost, ClientLevelLoadEvent, ClientLevelUnloadEvent,
    ClientPlayerLoggingOutEvent, ClientSetupEvent, Hooks, Registrar, RegistrationContext,
    SettingChangedEvent,
};
use simulation::PlayerMotionInput;
use state::CapeKey;
use std::sync::OnceLock;
use std::time::Instant;

static START_INSTANT: OnceLock<Instant> = OnceLock::new();

#[inline]
fn monotonic_millis() -> u64 {
    let start = START_INSTANT.get_or_init(Instant::now);
    start.elapsed().as_millis() as u64
}

#[derive(Default)]
struct WaveyCapesMod;

#[mod_api::horizon_mod]
impl Hooks for WaveyCapesMod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = config::register_settings(r);
    }

    fn client_setup(&self, host: &mut dyn ClientHost, _: &mut ClientSetupEvent) {
        config::reload_from_host(host);
    }

    fn client_level_load(&self, host: &mut dyn ClientHost, _: &mut ClientLevelLoadEvent<'_>) {
        config::reload_from_host(host);
    }

    fn setting_changed(&self, host: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        config::reload_from_host(host);
    }

    fn client_level_unload(&self, _: &mut dyn ClientHost, _: &mut ClientLevelUnloadEvent<'_>) {
        state::clear_all();
    }

    fn client_player_logging_out(
        &self,
        _: &mut dyn ClientHost,
        _: &mut ClientPlayerLoggingOutEvent,
    ) {
        state::clear_all();
    }
}

/// Returns whether the mod is enabled and not toggled off in Options > Mods.
#[inline]
pub fn is_enabled() -> bool {
    config::current().enabled
}

/// Returns whether both the mod and rigid elytra movement tilt are enabled.
#[inline]
pub fn is_elytra_tilt_enabled() -> bool {
    let cfg = config::current();
    cfg.enabled && cfg.elytra_tilt_enabled
}

/// Adjusts vanilla interpolated elytra angles (radians) for rigid backward tilt on movement.
pub fn adjust_elytra_angles(
    base_angles: [f32; 3],
    vanilla_cape_angles: [f32; 3],
    glide_ticks: f32,
    swim_amount: f32,
    auto_spin_attack: bool,
) -> [f32; 3] {
    elytra::compute_elytra_angles(
        base_angles,
        vanilla_cape_angles,
        glide_ticks,
        swim_amount,
        auto_spin_attack,
        config::current(),
    )
}

/// Advances cape physics for one player for the current game tick.
pub fn tick_cape(key: CapeKey, input: &PlayerMotionInput) {
    let cfg = config::current();
    if !cfg.enabled {
        return;
    }
    state::tick(key, input, cfg);
}

/// Drops cached cape state for remote entities that are no longer present in the client world.
pub fn prune_remote_capes(alive_ids: &[u32]) {
    state::prune_remote(alive_ids);
}

/// Builds Wavey Capes vertices for one cape draw call, or returns `None` when disabled so
/// the mixin falls back cleanly to vanilla Horizon rendering.
#[allow(clippy::too_many_arguments)]
pub fn build_cape_vertices(
    key: CapeKey,
    is_preview: bool,
    base_cols: [f32; 16],
    root_pose: [f32; 9],
    body_pose: [f32; 9],
    body_yaw: f32,
    partial: f32,
    atlas_uv: [f32; 4],
    vanilla_angles: [f32; 3],
    fallback_input: &PlayerMotionInput,
) -> Option<Vec<CapeVertex>> {
    let cfg = config::current();
    if !cfg.enabled {
        return None;
    }

    let root_mat = Mat4::posed(Mat4::from_cols_array(base_cols), root_pose);
    let body_mat = Mat4::posed(root_mat, body_pose);

    let (sim, underwater) = state::mark_rendered_and_snapshot(
        key,
        fallback_input,
        cfg,
        !is_preview,
        body_mat,
        body_yaw,
    );

    Some(mesh::build_cape_mesh(
        body_mat,
        partial,
        atlas_uv,
        sim.as_ref(),
        vanilla_angles,
        underwater,
        cfg,
        monotonic_millis(),
    ))
}
