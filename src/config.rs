//! Wavey Capes configuration, Horizon settings registration, and lock-free runtime cache.

use mod_api::{ClientHost, Registrar, SettingError, SettingSpec, SettingValue};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, Ordering};

pub const MOD_ID: &str = "waveycapes";

pub const KEY_WIND_MODE: &str = "wind_mode";
pub const KEY_CAPE_STYLE: &str = "cape_style";
pub const KEY_CAPE_MOVEMENT: &str = "cape_movement";
pub const KEY_GRAVITY: &str = "gravity";
pub const KEY_HEIGHT_MULTIPLIER: &str = "height_multiplier";
pub const KEY_COMPUTE_GRAVITY_VECTOR: &str = "compute_gravity_vector";
pub const KEY_ELYTRA_TILT_ENABLED: &str = "elytra_tilt_enabled";
pub const KEY_ELYTRA_TILT_STRENGTH: &str = "elytra_tilt_strength";
pub const KEY_ELYTRA_MAX_ANGLE: &str = "elytra_max_angle";
pub const KEY_ELYTRA_FALL_TILT: &str = "elytra_fall_tilt";
pub const KEY_ELYTRA_SPREAD: &str = "elytra_spread";

pub const GRAVITY_MIN: i32 = 5;
pub const GRAVITY_MAX: i32 = 32;
pub const GRAVITY_DEFAULT: i32 = 25;

pub const HEIGHT_MUL_MIN: i32 = 4;
pub const HEIGHT_MUL_MAX: i32 = 16;
pub const HEIGHT_MUL_DEFAULT: i32 = 6;

pub const STRAFE_MUL_DEFAULT: i32 = 2;

pub const ELYTRA_STRENGTH_MIN: i32 = 0;
pub const ELYTRA_STRENGTH_MAX: i32 = 200;
pub const ELYTRA_STRENGTH_DEFAULT: i32 = 35;

pub const ELYTRA_MAX_ANGLE_MIN: i32 = 5;
pub const ELYTRA_MAX_ANGLE_MAX: i32 = 70;
pub const ELYTRA_MAX_ANGLE_DEFAULT: i32 = 25;

pub const ELYTRA_SPREAD_MIN: i32 = 0;
pub const ELYTRA_SPREAD_MAX: i32 = 100;
pub const ELYTRA_SPREAD_DEFAULT: i32 = 0;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindMode {
    #[default]
    None = 0,
    Waves = 1,
}

impl WindMode {
    #[inline]
    pub const fn from_choice(choice: u32) -> Self {
        match choice {
            1 => Self::Waves,
            _ => Self::None,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CapeStyle {
    Blocky = 0,
    #[default]
    Smooth = 1,
}

impl CapeStyle {
    #[inline]
    pub const fn from_choice(choice: u32) -> Self {
        match choice {
            0 => Self::Blocky,
            _ => Self::Smooth,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CapeMovement {
    Vanilla = 0,
    BasicSimulation = 1,
    #[default]
    BasicSimulation3d = 2,
    Dungeons = 3,
}

impl CapeMovement {
    #[inline]
    pub const fn from_choice(choice: u32) -> Self {
        match choice {
            0 => Self::Vanilla,
            1 => Self::BasicSimulation,
            3 => Self::Dungeons,
            _ => Self::BasicSimulation3d,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    pub wind_mode: WindMode,
    pub cape_style: CapeStyle,
    pub cape_movement: CapeMovement,
    pub gravity: i32,
    pub height_multiplier: i32,
    pub strafe_multiplier: i32,
    pub compute_gravity_vector: bool,
    pub elytra_tilt_enabled: bool,
    pub elytra_tilt_strength: i32,
    pub elytra_max_angle: i32,
    pub elytra_fall_tilt: bool,
    pub elytra_spread: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            wind_mode: WindMode::None,
            cape_style: CapeStyle::Smooth,
            cape_movement: CapeMovement::BasicSimulation3d,
            gravity: GRAVITY_DEFAULT,
            height_multiplier: HEIGHT_MUL_DEFAULT,
            strafe_multiplier: STRAFE_MUL_DEFAULT,
            compute_gravity_vector: false,
            elytra_tilt_enabled: true,
            elytra_tilt_strength: ELYTRA_STRENGTH_DEFAULT,
            elytra_max_angle: ELYTRA_MAX_ANGLE_DEFAULT,
            elytra_fall_tilt: true,
            elytra_spread: ELYTRA_SPREAD_DEFAULT,
        }
    }
}

struct AtomicConfig {
    enabled: AtomicBool,
    wind_mode: AtomicU8,
    cape_style: AtomicU8,
    cape_movement: AtomicU8,
    gravity: AtomicI32,
    height_multiplier: AtomicI32,
    compute_gravity_vector: AtomicBool,
    elytra_tilt_enabled: AtomicBool,
    elytra_tilt_strength: AtomicI32,
    elytra_max_angle: AtomicI32,
    elytra_fall_tilt: AtomicBool,
    elytra_spread: AtomicI32,
}

static CONFIG: AtomicConfig = AtomicConfig {
    enabled: AtomicBool::new(true),
    wind_mode: AtomicU8::new(WindMode::None as u8),
    cape_style: AtomicU8::new(CapeStyle::Smooth as u8),
    cape_movement: AtomicU8::new(CapeMovement::BasicSimulation3d as u8),
    gravity: AtomicI32::new(GRAVITY_DEFAULT),
    height_multiplier: AtomicI32::new(HEIGHT_MUL_DEFAULT),
    compute_gravity_vector: AtomicBool::new(false),
    elytra_tilt_enabled: AtomicBool::new(true),
    elytra_tilt_strength: AtomicI32::new(ELYTRA_STRENGTH_DEFAULT),
    elytra_max_angle: AtomicI32::new(ELYTRA_MAX_ANGLE_DEFAULT),
    elytra_fall_tilt: AtomicBool::new(true),
    elytra_spread: AtomicI32::new(ELYTRA_SPREAD_DEFAULT),
};

/// Returns all Wavey Capes setting specs matching original `Config.java` and `WaveyCapesConfigScreen`,
/// plus rigid elytra movement tilt options.
pub fn setting_specs() -> [SettingSpec; 11] {
    [
        SettingSpec::choice(
            KEY_WIND_MODE,
            "text.wc.setting.windmode",
            ["text.wc.setting.windmode.NONE", "text.wc.setting.windmode.WAVES"],
            0,
        )
        .tooltip("text.wc.setting.windmode.tooltip"),
        SettingSpec::choice(
            KEY_CAPE_STYLE,
            "text.wc.setting.capestyle",
            [
                "text.wc.setting.capestyle.BLOCKY",
                "text.wc.setting.capestyle.SMOOTH",
            ],
            1,
        )
        .tooltip("text.wc.setting.capestyle.tooltip"),
        SettingSpec::choice(
            KEY_CAPE_MOVEMENT,
            "text.wc.setting.capemovement",
            [
                "text.wc.setting.capemovement.VANILLA",
                "text.wc.setting.capemovement.BASIC_SIMULATION",
                "text.wc.setting.capemovement.BASIC_SIMULATION_3D",
                "text.wc.setting.capemovement.DUNGEONS",
            ],
            2,
        )
        .tooltip("text.wc.setting.capemovement.tooltip"),
        SettingSpec::range(
            KEY_GRAVITY,
            "text.wc.setting.gravity",
            GRAVITY_MIN as f64,
            GRAVITY_MAX as f64,
            1.0,
            GRAVITY_DEFAULT as f64,
        )
        .tooltip("text.wc.setting.gravity.tooltip"),
        SettingSpec::range(
            KEY_HEIGHT_MULTIPLIER,
            "text.wc.setting.heightMultiplier",
            HEIGHT_MUL_MIN as f64,
            HEIGHT_MUL_MAX as f64,
            1.0,
            HEIGHT_MUL_DEFAULT as f64,
        )
        .tooltip("text.wc.setting.heightMultiplier.tooltip"),
        SettingSpec::toggle(
            KEY_COMPUTE_GRAVITY_VECTOR,
            "text.wc.setting.computeGravityVector",
            false,
        )
        .tooltip("text.wc.setting.computeGravityVector.tooltip"),
        SettingSpec::toggle(
            KEY_ELYTRA_TILT_ENABLED,
            "text.wc.setting.elytraTiltEnabled",
            true,
        )
        .tooltip("text.wc.setting.elytraTiltEnabled.tooltip"),
        SettingSpec::range(
            KEY_ELYTRA_TILT_STRENGTH,
            "text.wc.setting.elytraTiltStrength",
            ELYTRA_STRENGTH_MIN as f64,
            ELYTRA_STRENGTH_MAX as f64,
            5.0,
            ELYTRA_STRENGTH_DEFAULT as f64,
        )
        .tooltip("text.wc.setting.elytraTiltStrength.tooltip"),
        SettingSpec::range(
            KEY_ELYTRA_MAX_ANGLE,
            "text.wc.setting.elytraMaxAngle",
            ELYTRA_MAX_ANGLE_MIN as f64,
            ELYTRA_MAX_ANGLE_MAX as f64,
            1.0,
            ELYTRA_MAX_ANGLE_DEFAULT as f64,
        )
        .tooltip("text.wc.setting.elytraMaxAngle.tooltip"),
        SettingSpec::toggle(
            KEY_ELYTRA_FALL_TILT,
            "text.wc.setting.elytraFallTilt",
            true,
        )
        .tooltip("text.wc.setting.elytraFallTilt.tooltip"),
        SettingSpec::range(
            KEY_ELYTRA_SPREAD,
            "text.wc.setting.elytraSpread",
            ELYTRA_SPREAD_MIN as f64,
            ELYTRA_SPREAD_MAX as f64,
            5.0,
            ELYTRA_SPREAD_DEFAULT as f64,
        )
        .tooltip("text.wc.setting.elytraSpread.tooltip"),
    ]
}

/// Registers all mod settings into Horizon's Options > Mods screen.
pub fn register_settings(r: &mut dyn Registrar) -> Result<(), SettingError> {
    for spec in setting_specs() {
        r.register_setting(spec)?;
    }
    Ok(())
}

/// Reads the current config values from the Horizon client host into the lock-free cache.
/// Uses `host.setting(MOD_ID, &spec.key)` + `spec.read(...)` rather than `setting_*` typed readers
/// because `setting_*` carry `#[access(WorldOnly)]` and panic during `ModPhase::Setup` (`client_setup`).
pub fn reload_from_host(host: &dyn ClientHost) {
    let mut cfg = Config {
        enabled: host.on(MOD_ID),
        ..Config::default()
    };
    for spec in setting_specs() {
        let raw = host.setting(MOD_ID, &spec.key);
        let value = spec.read(raw.as_deref());
        match (spec.key.as_str(), value) {
            (KEY_WIND_MODE, SettingValue::Choice(idx)) => {
                cfg.wind_mode = WindMode::from_choice(idx as u32);
            }
            (KEY_CAPE_STYLE, SettingValue::Choice(idx)) => {
                cfg.cape_style = CapeStyle::from_choice(idx as u32);
            }
            (KEY_CAPE_MOVEMENT, SettingValue::Choice(idx)) => {
                cfg.cape_movement = CapeMovement::from_choice(idx as u32);
            }
            (KEY_GRAVITY, SettingValue::Range(v)) => {
                cfg.gravity = (v.round() as i32).clamp(GRAVITY_MIN, GRAVITY_MAX);
            }
            (KEY_HEIGHT_MULTIPLIER, SettingValue::Range(v)) => {
                cfg.height_multiplier = (v.round() as i32).clamp(HEIGHT_MUL_MIN, HEIGHT_MUL_MAX);
            }
            (KEY_COMPUTE_GRAVITY_VECTOR, SettingValue::Toggle(on)) => {
                cfg.compute_gravity_vector = on;
            }
            (KEY_ELYTRA_TILT_ENABLED, SettingValue::Toggle(on)) => {
                cfg.elytra_tilt_enabled = on;
            }
            (KEY_ELYTRA_TILT_STRENGTH, SettingValue::Range(v)) => {
                cfg.elytra_tilt_strength =
                    (v.round() as i32).clamp(ELYTRA_STRENGTH_MIN, ELYTRA_STRENGTH_MAX);
            }
            (KEY_ELYTRA_MAX_ANGLE, SettingValue::Range(v)) => {
                cfg.elytra_max_angle =
                    (v.round() as i32).clamp(ELYTRA_MAX_ANGLE_MIN, ELYTRA_MAX_ANGLE_MAX);
            }
            (KEY_ELYTRA_FALL_TILT, SettingValue::Toggle(on)) => {
                cfg.elytra_fall_tilt = on;
            }
            (KEY_ELYTRA_SPREAD, SettingValue::Range(v)) => {
                cfg.elytra_spread =
                    (v.round() as i32).clamp(ELYTRA_SPREAD_MIN, ELYTRA_SPREAD_MAX);
            }
            _ => {}
        }
    }
    store(cfg);
}

/// Updates the lock-free cached config directly (used by host reload and unit tests).
pub fn store(cfg: Config) {
    CONFIG.enabled.store(cfg.enabled, Ordering::Relaxed);
    CONFIG.wind_mode.store(cfg.wind_mode as u8, Ordering::Relaxed);
    CONFIG.cape_style.store(cfg.cape_style as u8, Ordering::Relaxed);
    CONFIG
        .cape_movement
        .store(cfg.cape_movement as u8, Ordering::Relaxed);
    CONFIG
        .gravity
        .store(cfg.gravity.clamp(GRAVITY_MIN, GRAVITY_MAX), Ordering::Relaxed);
    CONFIG.height_multiplier.store(
        cfg.height_multiplier.clamp(HEIGHT_MUL_MIN, HEIGHT_MUL_MAX),
        Ordering::Relaxed,
    );
    CONFIG
        .compute_gravity_vector
        .store(cfg.compute_gravity_vector, Ordering::Relaxed);
    CONFIG
        .elytra_tilt_enabled
        .store(cfg.elytra_tilt_enabled, Ordering::Relaxed);
    CONFIG.elytra_tilt_strength.store(
        cfg.elytra_tilt_strength
            .clamp(ELYTRA_STRENGTH_MIN, ELYTRA_STRENGTH_MAX),
        Ordering::Relaxed,
    );
    CONFIG.elytra_max_angle.store(
        cfg.elytra_max_angle
            .clamp(ELYTRA_MAX_ANGLE_MIN, ELYTRA_MAX_ANGLE_MAX),
        Ordering::Relaxed,
    );
    CONFIG
        .elytra_fall_tilt
        .store(cfg.elytra_fall_tilt, Ordering::Relaxed);
    CONFIG.elytra_spread.store(
        cfg.elytra_spread
            .clamp(ELYTRA_SPREAD_MIN, ELYTRA_SPREAD_MAX),
        Ordering::Relaxed,
    );
}

/// Returns the active Wavey Capes configuration snapshot.
#[inline]
pub fn current() -> Config {
    Config {
        enabled: CONFIG.enabled.load(Ordering::Relaxed),
        wind_mode: WindMode::from_choice(u32::from(CONFIG.wind_mode.load(Ordering::Relaxed))),
        cape_style: CapeStyle::from_choice(u32::from(CONFIG.cape_style.load(Ordering::Relaxed))),
        cape_movement: CapeMovement::from_choice(u32::from(
            CONFIG.cape_movement.load(Ordering::Relaxed),
        )),
        gravity: CONFIG
            .gravity
            .load(Ordering::Relaxed)
            .clamp(GRAVITY_MIN, GRAVITY_MAX),
        height_multiplier: CONFIG
            .height_multiplier
            .load(Ordering::Relaxed)
            .clamp(HEIGHT_MUL_MIN, HEIGHT_MUL_MAX),
        strafe_multiplier: STRAFE_MUL_DEFAULT,
        compute_gravity_vector: CONFIG.compute_gravity_vector.load(Ordering::Relaxed),
        elytra_tilt_enabled: CONFIG.elytra_tilt_enabled.load(Ordering::Relaxed),
        elytra_tilt_strength: CONFIG
            .elytra_tilt_strength
            .load(Ordering::Relaxed)
            .clamp(ELYTRA_STRENGTH_MIN, ELYTRA_STRENGTH_MAX),
        elytra_max_angle: CONFIG
            .elytra_max_angle
            .load(Ordering::Relaxed)
            .clamp(ELYTRA_MAX_ANGLE_MIN, ELYTRA_MAX_ANGLE_MAX),
        elytra_fall_tilt: CONFIG.elytra_fall_tilt.load(Ordering::Relaxed),
        elytra_spread: CONFIG
            .elytra_spread
            .load(Ordering::Relaxed)
            .clamp(ELYTRA_SPREAD_MIN, ELYTRA_SPREAD_MAX),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_specs_all_pass_validation() {
        for spec in setting_specs() {
            assert_eq!(spec.check(), Ok(()), "setting `{}` invalid", spec.key);
        }
    }

    #[test]
    fn choice_and_range_clamping_work() {
        assert_eq!(WindMode::from_choice(0), WindMode::None);
        assert_eq!(WindMode::from_choice(1), WindMode::Waves);
        assert_eq!(WindMode::from_choice(99), WindMode::None);

        assert_eq!(CapeStyle::from_choice(0), CapeStyle::Blocky);
        assert_eq!(CapeStyle::from_choice(1), CapeStyle::Smooth);
        assert_eq!(CapeStyle::from_choice(42), CapeStyle::Smooth);

        assert_eq!(CapeMovement::from_choice(0), CapeMovement::Vanilla);
        assert_eq!(CapeMovement::from_choice(1), CapeMovement::BasicSimulation);
        assert_eq!(CapeMovement::from_choice(2), CapeMovement::BasicSimulation3d);
        assert_eq!(CapeMovement::from_choice(3), CapeMovement::Dungeons);
        assert_eq!(CapeMovement::from_choice(99), CapeMovement::BasicSimulation3d);

        let default_cfg = Config::default();
        store(Config {
            enabled: false,
            wind_mode: WindMode::Waves,
            cape_style: CapeStyle::Blocky,
            cape_movement: CapeMovement::Dungeons,
            gravity: 999,
            height_multiplier: -5,
            strafe_multiplier: STRAFE_MUL_DEFAULT,
            compute_gravity_vector: true,
            elytra_tilt_enabled: false,
            elytra_tilt_strength: 999,
            elytra_max_angle: -10,
            elytra_fall_tilt: false,
            elytra_spread: 999,
        });
        let read = current();
        assert!(!read.enabled);
        assert_eq!(read.wind_mode, WindMode::Waves);
        assert_eq!(read.cape_style, CapeStyle::Blocky);
        assert_eq!(read.cape_movement, CapeMovement::Dungeons);
        assert_eq!(read.gravity, GRAVITY_MAX);
        assert_eq!(read.height_multiplier, HEIGHT_MUL_MIN);
        assert!(read.compute_gravity_vector);
        assert!(!read.elytra_tilt_enabled);
        assert_eq!(read.elytra_tilt_strength, ELYTRA_STRENGTH_MAX);
        assert_eq!(read.elytra_max_angle, ELYTRA_MAX_ANGLE_MIN);
        assert!(!read.elytra_fall_tilt);
        assert_eq!(read.elytra_spread, ELYTRA_SPREAD_MAX);

        store(default_cfg);
        assert_eq!(current(), default_cfg);
    }

    #[test]
    fn raw_setting_spec_read_parses_valid_and_falls_back_on_invalid() {
        let specs = setting_specs();
        assert_eq!(specs[0].read(Some("1")), SettingValue::Choice(1));
        assert_eq!(specs[0].read(Some("99")), SettingValue::Choice(0));
        assert_eq!(specs[0].read(None), SettingValue::Choice(0));

        assert_eq!(specs[1].read(Some("0")), SettingValue::Choice(0));
        assert_eq!(specs[1].read(Some("bad")), SettingValue::Choice(1));

        assert_eq!(specs[2].read(Some("3")), SettingValue::Choice(3));
        assert_eq!(specs[2].read(Some("-1")), SettingValue::Choice(2));

        assert_eq!(specs[3].read(Some("12")), SettingValue::Range(12.0));
        assert_eq!(
            specs[3].read(Some("999")),
            SettingValue::Range(GRAVITY_DEFAULT as f64)
        );

        assert_eq!(specs[4].read(Some("10")), SettingValue::Range(10.0));
        assert_eq!(
            specs[4].read(Some("0")),
            SettingValue::Range(HEIGHT_MUL_DEFAULT as f64)
        );

        assert_eq!(specs[5].read(Some("true")), SettingValue::Toggle(true));
        assert_eq!(specs[5].read(Some("not_bool")), SettingValue::Toggle(false));

        assert_eq!(specs[6].read(Some("false")), SettingValue::Toggle(false));
        assert_eq!(specs[6].read(Some("invalid")), SettingValue::Toggle(true));

        assert_eq!(specs[7].read(Some("80")), SettingValue::Range(80.0));
        assert_eq!(
            specs[7].read(Some("999")),
            SettingValue::Range(ELYTRA_STRENGTH_DEFAULT as f64)
        );

        assert_eq!(specs[8].read(Some("45")), SettingValue::Range(45.0));
        assert_eq!(
            specs[8].read(Some("1")),
            SettingValue::Range(ELYTRA_MAX_ANGLE_DEFAULT as f64)
        );

        assert_eq!(specs[9].read(Some("false")), SettingValue::Toggle(false));
        assert_eq!(specs[9].read(None), SettingValue::Toggle(true));

        assert_eq!(specs[10].read(Some("25")), SettingValue::Range(25.0));
        assert_eq!(
            specs[10].read(Some("-5")),
            SettingValue::Range(ELYTRA_SPREAD_DEFAULT as f64)
        );
    }
}
