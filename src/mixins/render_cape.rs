fn render_cape(
    game: &Game<'_>,
    m: &Mob,
    alpha: f32,
    base: &::glam::Mat4,
    light: u32,
    out: &mut ::std::vec::Vec<::horizon_client_render::render_geometry::Vertex>,
) -> ::core::ops::ControlFlow<()> {
    if !::mod_waveycapes::is_enabled() {
        return ::core::ops::ControlFlow::Continue(());
    }

    let ::core::option::Option::Some(cape_name) = m.cape.as_deref() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let ::core::option::Option::Some(rect) = game.gui.atlas.sprites.get(cape_name) else {
        return ::core::ops::ControlFlow::Continue(());
    };

    let ::core::option::Option::Some(model) = m.kind.layer("player#cape") else {
        return ::core::ops::ControlFlow::Continue(());
    };

    let data = game.res.mob_data();
    let uv = [rect.u0, rect.v0, rect.u1, rect.v1];

    let s = ::horizon_client::mobs::anim::state(m, alpha);
    let mut poses = ::horizon_client::mobs::anim::Poses::pooled();
    poses.reset(model);
    ::horizon_client::mobs::anim::setup(m, &s, &mut poses, &data.animations);

    let root_pose = poses.pose(model);
    let body_pose = poses
        .pose_of("body")
        .unwrap_or([0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);

    let a = f64::from(alpha);
    let at = [
        m.previous.x + (m.position.x - m.previous.x) * a,
        m.previous.y + (m.position.y - m.previous.y) * a,
        m.previous.z + (m.position.z - m.previous.z) * a,
    ];
    let body_yaw = ::horizon_client::mobs::anim::body_rot(m, alpha);
    let ticks = m.extra.fall_fly_ticks as f32 + alpha;
    let gliding = (ticks * ticks / 100.0).clamp(0.0, 1.0);
    let vanilla_angles = m.extra.avatar.cape(alpha, at, body_yaw, gliding);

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
    let key = if is_remote {
        ::mod_waveycapes::state::CapeKey::Remote(m.id)
    } else {
        ::mod_waveycapes::state::CapeKey::Local
    };
    let is_preview = !is_remote && !is_local_world;
    let underwater = if is_remote {
        m.was_eye_in_water && m.fluids.in_water
    } else {
        match game.player.as_ref() {
            ::core::option::Option::Some(p) => {
                p.fluids.was_eye_in_water && p.fluids.was_touching_water
            }
            ::core::option::Option::None => m.was_eye_in_water && m.fluids.in_water,
        }
    };

    let fallback_input = ::mod_waveycapes::simulation::PlayerMotionInput {
        pos: [m.position.x, m.position.y, m.position.z],
        prev_pos: [m.previous.x, m.previous.y, m.previous.z],
        cloak: m.extra.avatar.cloak,
        y_body_rot: m.body_yaw,
        y_body_rot_o: m.previous_body_yaw,
        y_rot: m.yaw,
        x_rot: m.head_pitch,
        crouching: m.extra.crouching,
        underwater,
        visually_swimming: m.extra.swim.visually,
    };

    let ::core::option::Option::Some(verts) = ::mod_waveycapes::build_cape_vertices(
        key,
        is_preview,
        base.to_cols_array(),
        root_pose,
        body_pose,
        body_yaw,
        alpha,
        uv,
        vanilla_angles,
        &fallback_input,
    ) else {
        return ::core::ops::ControlFlow::Continue(());
    };

    let core = uv[0] < uv[2] && uv[1] < uv[3];
    let glint_uv = if core { [uv[0], -uv[1]] } else { [0.0, 0.0] };
    for v in verts {
        out.push(::horizon_client_render::render_geometry::Vertex {
            pos: v.pos,
            uv: v.uv,
            layer: 0,
            color: 0xFFFF_FFFF,
            light,
            normal: v.normal,
            glint_uv,
        });
    }
    ::core::ops::ControlFlow::Break(())
}
