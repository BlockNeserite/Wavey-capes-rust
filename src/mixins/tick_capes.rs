fn tick_capes(game: &mut Game<'_>, value: ()) -> () {
    if !::mod_waveycapes::is_enabled() {
        return value;
    }

    let local_underwater = game
        .player
        .as_ref()
        .is_some_and(|p| p.fluids.was_eye_in_water && p.fluids.was_touching_water);

    if let ::core::option::Option::Some(m) = game.player_model.as_ref() {
        let input = ::mod_waveycapes::simulation::PlayerMotionInput {
            pos: [m.position.x, m.position.y, m.position.z],
            prev_pos: [m.previous.x, m.previous.y, m.previous.z],
            cloak: m.extra.avatar.cloak,
            y_body_rot: m.body_yaw,
            y_body_rot_o: m.previous_body_yaw,
            y_rot: m.yaw,
            x_rot: m.head_pitch,
            crouching: m.extra.crouching,
            underwater: local_underwater,
            visually_swimming: m.extra.swim.visually,
        };
        ::mod_waveycapes::tick_cape(::mod_waveycapes::state::CapeKey::Local, &input);
    }

    let mut alive_remote: ::std::vec::Vec<u32> = ::std::vec::Vec::new();
    for m in &game.mobs {
        if ::horizon_client::mobs::render::avatar(m) {
            alive_remote.push(m.id);
            if m.cape.is_some() {
                let input = ::mod_waveycapes::simulation::PlayerMotionInput {
                    pos: [m.position.x, m.position.y, m.position.z],
                    prev_pos: [m.previous.x, m.previous.y, m.previous.z],
                    cloak: m.extra.avatar.cloak,
                    y_body_rot: m.body_yaw,
                    y_body_rot_o: m.previous_body_yaw,
                    y_rot: m.yaw,
                    x_rot: m.head_pitch,
                    crouching: m.extra.crouching,
                    underwater: m.was_eye_in_water && m.fluids.in_water,
                    visually_swimming: m.extra.swim.visually,
                };
                ::mod_waveycapes::tick_cape(::mod_waveycapes::state::CapeKey::Remote(m.id), &input);
            }
        }
    }
    ::mod_waveycapes::prune_remote_capes(&alive_remote);
    value
}
