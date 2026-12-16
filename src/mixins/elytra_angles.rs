fn elytra_angles(game: &Game<'_>, m: &Mob, alpha: f32, angles: &mut [f32; 3]) {
    if !::mod_waveycapes::is_elytra_tilt_enabled() {
        return;
    }

    let mut is_remote = false;
    for mob in &game.mobs {
        if ::core::ptr::eq(mob, m) {
            is_remote = true;
            break;
        }
    }
    let is_local_world = match game.player_model.as_ref() {
        ::core::option::Option::Some(pm) => ::core::ptr::eq(pm, m),
        ::core::option::Option::None => false,
    };
    if !is_remote && !is_local_world {
        return;
    }

    let a = f64::from(alpha);
    let at = [
        m.previous.x + (m.position.x - m.previous.x) * a,
        m.previous.y + (m.position.y - m.previous.y) * a,
        m.previous.z + (m.position.z - m.previous.z) * a,
    ];
    let body_yaw = ::horizon_client::mobs::anim::body_rot(m, alpha);
    let glide_ticks = if m.extra.fall_flying || m.extra.fall_fly_ticks > 0 {
        m.extra.fall_fly_ticks as f32 + alpha
    } else {
        0.0
    };
    let gliding = (glide_ticks * glide_ticks / 100.0).clamp(0.0, 1.0);
    let vanilla_cape = m.extra.avatar.cape(alpha, at, body_yaw, gliding);
    let swim_amount = m.extra.swim.amount(alpha);

    *angles = ::mod_waveycapes::adjust_elytra_angles(
        *angles,
        vanilla_cape,
        glide_ticks,
        swim_amount,
        m.extra.auto_spin_attack,
    );
}
