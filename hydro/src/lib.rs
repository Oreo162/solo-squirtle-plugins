use smash::app::{lua_bind::*, sv_battle_object, sv_kinetic_energy, Fighter, GroundCorrectKind, HitStatus, SituationKind};
use smash::lib::{lua_const::*, L2CValue};
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::{Hash40, Vector2f, Vector3f};
use smash_script::{lua_args, macros};
use smashline::*;

mod cutin;

// Timeline in frames at 60 fps.
const REVEAL: i32 = 40;
// How long he holds the crystal up before tucking in.
const HOLD: i32 = 26;
const TUCK: i32 = REVEAL + HOLD;
// The tuck is one baked motion, 35 frames from the held grin to the first frame of the spin.
// The tuck motion runs from frame 0 to TUCK_END; it plays over TUCK_TIME frames.
const TUCK_END: i32 = 34;
const TUCK_TIME: i32 = 27;
const SPIN: i32 = TUCK + TUCK_TIME;
const DROP: i32 = SPIN + 300;
const CRASH: i32 = DROP + 24;
const RECOVER: i32 = CRASH + 50;
const DONE: i32 = RECOVER + 64;
// The storm takes this long to build from the first turn of the shell to full strength.
const BUILD: i32 = 80;
// The two signals the game's own Squirtle Final Smash status sends: its main routine opens
// with the first, which uses the Final Smash up, and its end routine is only the second,
// which clears the meter and flags.
const FINAL_BEGUN: u64 = 0x201bc9217c;
// How fast the shell turns as it starts, at full strength, and winding into the finisher.
const SPIN_START: f32 = 0.2;
const SPIN_FULL: f32 = 1.2;
const SPIN_WIND: f32 = 1.8;
// The reveal is his up taunt: a flip that lands in a wide open grin on animation frame 44.
// Starting it here puts that pose on REVEAL.
const REVEAL_START: f32 = 4.;
// Playback speed of the flip, so it unfolds over the whole run up to REVEAL.
const FLIP_RATE: f32 = (44. - REVEAL_START) / REVEAL as f32;
// How far the pose creeps on while he holds it. The tuck motions are baked to start from
// where this leaves him (animation frame 44 + HOLD_CREEP).
const HOLD_CREEP: f32 = 56. * 0.15;
const HOLD_RATE: f32 = HOLD_CREEP / HOLD as f32;
// Extra turn that points that pose at the camera, measured from facing right.
const CAMERA_YAW: f32 = -35.;
// The same pose turned to face left, side-on like the right-facing one: 2 x 55 - 180.
const LEFT_YAW: f32 = -70.;
// He starts the flip the way he was already facing, then turns to the camera between these
// frames, and turns back out of it over the first frames of the tuck.
const TURN_FROM: i32 = REVEAL - 22;
const TURN_TO: i32 = REVEAL - 2;
const UNTURN: i32 = 16;
// The way out of the shell is his down taunt, picked up where he is already tucked in.
const EXIT_START: f32 = 10.;

// How the storm drifts: top speed, how fast it gets there and stops, and how fast it sinks.
const DRIFT_SPEED: f32 = 0.45;
const DRIFT_ACCEL: f32 = 0.012;
const DRIFT_BRAKE: f32 = 0.02;
const SINK: f32 = -0.12;
// Mashing B in the air: upward push per press, how fast it wears off, and the fastest climb.
const RISE_PRESS: f32 = 0.3;
const RISE_DECAY: f32 = 0.012;
const CLIMB: f32 = 0.4;

// The pull: frames an opponent takes to be drawn toward the middle, how often it re-grips,
// and the fixed knockback that holds them between grips.
// v29: 45 -> 120, so once caught they spiral in gradually instead of snapping to the middle
// (each 8-frame grip now moves them about 7% of the way in, not 18%).
const PULL_FRAMES: u32 = 120;
const PULL_REHIT: i32 = 8;
const PULL_DAMAGE: f32 = 0.8;
const PULL_HOLD: i32 = 20;
// Radius of the pull as the shell starts to spin.
const PULL_START: f32 = 12.;
// The weak drag on anyone outside the grip: how far it reaches and its top speed per frame.
const DRAG_RANGE: f32 = 140.;
const DRAG_SPEED: f32 = 1.0;
// How far to the side someone can be and still be lifted off the ground from below him.
const DRAG_LIFT_WIDTH: f32 = 30.;
// How fast they rise: faster than anyone can fall, so the lift isn't canceled by gravity.
const DRAG_LIFT_SPEED: f32 = 2.0;
// Frames the pull takes to widen to full, keeping pace with the water as it grows.
const PULL_GROW: f32 = 68.;

const CRYSTAL_SIZE: f32 = 1.45;
const HELD_YAW: f32 = 16.;

// The storm surges once every PULSE frames.
const PULSE: i32 = 60;
// Radius of the storm's pull.
const REACH: f32 = 48.;
// The finisher: the blast as the storm crashes, then the wave, which starts at one radius
// and widens by this much a frame.
const BLAST: f32 = 44.;
const WAVE_START: f32 = 36.;
const WAVE_GROW: f32 = 1.0;

// The water funnel (the game's own, with its foot flared wide in the effect file), stood
// upright around Squirtle: (width, height, opacity, frame it appears, frames it takes to
// grow). The tall one is the vortex everyone is being dragged into; the low wide one is
// water the spin flings outward across the ground.
const FUNNELS: [(f32, f32, f32, f32, f32); 2] = [
    (3.0, 3.0, 0.8, 0., 60.),
    (5.2, 1.4, 0.85, 26., 53.),
];
// In the air the tall funnel becomes two wide cones, one upward and its mirror image
// downward, and the flung ground water fades away.
const AIR_WIDTH: f32 = 4.0;
const AIR_HEIGHT: f32 = 2.4;
// The turn that stands the funnel up, narrow end down, and the one that hangs it below.
const UPRIGHT: f32 = 90.;
const HANGING: f32 = -90.;
// Height of the middle of the shell, and how far the two air cones overlap there.
const WAIST: f32 = 10.;
const OVERLAP: f32 = 3.;
// Frames the water takes to change between its ground and air shapes.
const SHIFT: f32 = 20.;
// The small swirl he floats on while posing in midair: width and height.
const HOVER_WIDTH: f32 = 0.95;
const HOVER_HEIGHT: f32 = 0.75;
// How far the dense water of a funnel reaches past its center toward the wide end.
const LIP: f32 = 3.;
// The midair finisher: spirals that bloom out of the middle, toward the camera.
const BURSTS: usize = 2;

// The whirlpool it churns into the ground: widths at full strength, and how often each of the
// game's two ground water effects is laid down again. The splash crown stays lower than wide.
const POOL_SIZE: f32 = 5.1;
const POOL_EVERY: i32 = 15;
const SPLASH_WIDTH: f32 = 3.6;
const SPLASH_HEIGHT: f32 = 1.0;
const SPLASH_EVERY: i32 = 45;
// The splash is kept see-through so the funnels read through it.
const SPLASH_ALPHA: f32 = 0.55;
// How far a standing funnel reaches below its center, per unit of height.
const FOOT: f32 = 11.;
// On the ground the water and its hitboxes are drawn in to this much of the midair size.
const GROUND_SIZE: f32 = 0.8;

// The two upright funnels and the cone that hangs below in midair.
static mut SPINS: [[u32; 3]; 8] = [[0; 3]; 8];
static mut HOVER: [u32; 8] = [0; 8];
static mut BURST: [[u32; BURSTS]; 8] = [[0; BURSTS]; 8];
// How far the water has changed to its air shape: 0 on the ground, 1 in the air.
static mut AIRNESS: [f32; 8] = [0.; 8];
static mut AIR_FINISH: [bool; 8] = [false; 8];
static mut DRIFT: [f32; 8] = [0.; 8];
static mut RISE: [f32; 8] = [0.; 8];
static mut CRYSTAL: [u32; 8] = [0; 8];
static mut GROUNDED: [i32; 8] = [-1; 8];

// The direction each fighter faced before the move (0 = restored).
static mut FACING: [f32; 8] = [0.; 8];

unsafe fn solo(f: &L2CFighterCommon) -> bool {
    !LinkModule::is_link(f.module_accessor, *FIGHTER_POKEMON_LINK_NO_PTRAINER)
}

unsafe fn entry(f: &L2CFighterCommon) -> usize {
    (WorkModule::get_int(f.module_accessor, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize) % 8
}

// The size factor for how far the water has changed to its air shape.
fn reach_scale(air: f32) -> f32 {
    GROUND_SIZE + (1. - GROUND_SIZE) * air
}

unsafe fn airborne(f: &L2CFighterCommon) -> bool {
    StatusModule::situation_kind(f.module_accessor) == *SITUATION_KIND_AIR
}

unsafe fn motion(f: &L2CFighterCommon, name: &str, rate: f32) {
    motion_from(f, name, 0., rate);
}

unsafe fn motion_from(f: &L2CFighterCommon, name: &str, frame: f32, rate: f32) {
    MotionModule::change_motion(f.module_accessor, Hash40::new(name), frame, rate, false, 0., false, false);
}

// Turns his model to the camera for the reveal. He is set to face right for the whole move,
// so someone who was facing left starts turned half way round and comes through the front.
unsafe fn face_camera(f: &L2CFighterCommon, t: i32) {
    // He stays side-on, the way he was facing, for the reveal. His pose is turned 55 degrees
    // toward the camera when facing right, so facing left needs the mirror of that turn. Someone
    // who was facing left starts turned right round, comes through the front into that, and
    // comes back through the front as he tucks in.
    let (from, to): (f32, f32) = if FACING[entry(f)] < 0. { (-180., LEFT_YAW) } else { (0., 0.) };
    let yaw = if t < TUCK {
        let turn = ease((t - TURN_FROM) as f32 / (TURN_TO - TURN_FROM) as f32);
        from + (to - from) * turn
    } else {
        to * (1. - ease((t - TUCK) as f32 / UNTURN as f32))
    };
    ModelModule::set_joint_rotate(
        f.module_accessor,
        Hash40::new("rot"),
        &Vector3f { x: 0., y: yaw, z: 0. },
        smash::app::MotionNodeRotateCompose { _address: *MOTION_NODE_ROTATE_COMPOSE_AFTER as u8 },
        smash::app::MotionNodeRotateOrder { _address: *MOTION_NODE_ROTATE_ORDER_XYZ as u8 },
    );
}

unsafe fn restore_facing(f: &L2CFighterCommon) {
    let e = entry(f);
    if FACING[e] != 0. {
        PostureModule::set_lr(f.module_accessor, FACING[e]);
        PostureModule::update_rot_y_lr(f.module_accessor);
        FACING[e] = 0.;
    }
}

// One instance of a game effect, left to play out its whole animation.
unsafe fn water(f: &mut L2CFighterCommon, name: &str, y: f32, z: f32, rot: (f32, f32, f32), size: f32) {
    macros::EFFECT_FOLLOW(f, Hash40::new(name), Hash40::new("top"), 0., y, z, rot.0, rot.1, rot.2, size, true);
}

// A game water effect lying on the ground at his feet, wider or taller as asked.
unsafe fn ground_water(f: &L2CFighterCommon, name: &str, width: f32, height: f32, alpha: f32) {
    if StatusModule::situation_kind(f.module_accessor) == *SITUATION_KIND_AIR {
        return;
    }
    let handle = EffectModule::req_follow(
        f.module_accessor, Hash40::new(name), Hash40::new("top"), &Vector3f { x: 0., y: 0.5, z: 0. },
        &Vector3f { x: 0., y: 0., z: 0. }, 1., true, 0, 0, 0, 0, 0, false, false,
    ) as u32;
    if handle != 0 {
        let (width, height) = (width * GROUND_SIZE, height * GROUND_SIZE);
        EffectModule::set_scale(f.module_accessor, handle, &Vector3f { x: width, y: height, z: width });
        EffectModule::set_alpha(f.module_accessor, handle, alpha);
    }
}

unsafe fn stop_storm(f: &L2CFighterCommon) {
    EffectModule::kill_kind(f.module_accessor, Hash40::new("pzenigame_hv_spin"), false, true);
    SPINS[entry(f)] = [0; 3];
    HOVER[entry(f)] = 0;
}

// Gentle start and finish: 0 to 1.
fn ease(x: f32) -> f32 {
    let x = x.max(0.).min(1.);
    x * x * (3. - 2. * x)
}

unsafe fn scale_effect(f: &L2CFighterCommon, handle: u32, size: f32) {
    EffectModule::set_scale(f.module_accessor, handle, &Vector3f { x: size, y: size, z: size });
}

// The hurricane: a tall funnel in a ring of flung water. It builds out of the shell, then surges on a
// steady beat with a splash and a white flash, winds in tight, then bursts out as the wave.
unsafe fn hurricane(f: &mut L2CFighterCommon, t: i32) {
    let m = f.module_accessor;
    let e = entry(f);
    let age = t - SPIN;
    let mut size = 1.;
    let mut fade = 1.;
    if (BUILD..DROP - SPIN).contains(&age) {
        let beat = ((age - BUILD) % PULSE) as f32;
        size *= 1. + 0.14 * (1. - beat / 18.).max(0.);
    }
    if (DROP..CRASH).contains(&t) {
        let wind = (t - DROP) as f32 / (CRASH - DROP) as f32;
        size *= 1. - 0.7 * wind * wind;
    }
    if t >= CRASH {
        let k = (t - CRASH) as f32;
        // Matches the finisher's hitboxes: out to the blast sphere, then with the wave.
        let radius = (16. + 3.8 * k.min(7.)).max(WAVE_START + WAVE_GROW * (k - 8.));
        size = radius / REACH;
        fade = ((44. - k) / 14.).max(0.).min(1.);
    }
    if t >= CRASH && AIR_FINISH[e] {
        // The midair finisher moves the water itself.
        return;
    }
    let (px, py, pz) = (PostureModule::pos_x(m), PostureModule::pos_y(m), PostureModule::pos_z(m));
    // Landing or leaving the ground reshapes the water over a few frames.
    let target: f32 = if airborne(f) { 1. } else { 0. };
    AIRNESS[e] += (target - AIRNESS[e]).max(-1. / SHIFT).min(1. / SHIFT);
    let air = ease(AIRNESS[e]);
    let reach = reach_scale(air);
    for (i, &(width, height, alpha, delay, length)) in FUNNELS.iter().enumerate() {
        let since = age - delay as i32;
        if since < 0 {
            continue;
        }
        let grown = if t < CRASH { 0.1 + 0.9 * ease(since as f32 / length) } else { 1. };
        // The blast widens the water without making it taller.
        let rise = size.min(1.);
        // Only the tall funnel takes the air shape.
        let (air_width, air_height, keep) =
            if i == 0 { (AIR_WIDTH, AIR_HEIGHT, 1.) } else { (width, height, 1. - air) };
        let wide = (width + (air_width - width) * air) * size * grown * reach;
        let tall = (height + (air_height - height) * air) * rise * grown * reach;
        let opacity = alpha * fade * ease(since as f32 / 23.);
        // On the ground the foot of the funnel stays at his feet; in the air it meets its
        // mirror image at the middle of the shell.
        let foot = py - 1. + (WAIST + 1. - OVERLAP) * air;
        let up = Vector3f { x: px, y: foot + FOOT * tall, z: pz };
        place_funnel(f, i, &up, UPRIGHT, wide, tall, opacity * keep);
        // The cone below grows out of the middle as he leaves the ground.
        if i == 0 && (air > 0. || SPINS[e][2] != 0) {
            let grow = 0.35 + 0.65 * air;
            let below = tall * grow;
            let down = Vector3f { x: px, y: py + WAIST + OVERLAP - FOOT * below, z: pz };
            place_funnel(f, 2, &down, HANGING, wide * grow, below, opacity * air);
        }
    }
    if t < CRASH && age >= 2 {
        let strength = (0.2 + 0.8 * ease(age as f32 / PULL_GROW)) * size.min(1.);
        if (age - 2) % POOL_EVERY == 0 {
            ground_water(f, "pzenigame_water_ripple", POOL_SIZE * strength, POOL_SIZE * strength, 0.9);
        }
        if (age - 2) % SPLASH_EVERY == 0 {
            let (wide, tall) = (SPLASH_WIDTH * strength, SPLASH_HEIGHT * strength);
            ground_water(f, "pzenigame_takinobori_start", wide, tall, SPLASH_ALPHA);
        }
    }
    if t < DROP && age >= BUILD && (age - BUILD) % PULSE == 0 {
        // The surge: a white burst from the heart of the storm.
        water(f, "pzenigame_takinobori_end", 10., 0., (0., 0., 0.), 1.9 * reach);
        ControlModule::set_rumble(m, Hash40::new("rbkind_waterjetl"), 0, false, 0x50000000);
    }
}

// One funnel of the storm, placed in the world and moved each frame, so it stands the same
// whichever way he is turned. Spawned small and sized with set_scale from then on.
unsafe fn place_funnel(f: &L2CFighterCommon, slot: usize, at: &Vector3f, tilt: f32, wide: f32, tall: f32, alpha: f32) {
    let m = f.module_accessor;
    let e = entry(f);
    let rot = Vector3f { x: tilt, y: 0., z: 0. };
    if SPINS[e][slot] == 0 {
        SPINS[e][slot] = EffectModule::req(
            m, Hash40::new("pzenigame_hv_spin"), at, &rot, 1., 0, -1, false, 0,
        ) as u32;
    }
    let handle = SPINS[e][slot];
    if handle == 0 {
        return;
    }
    EffectModule::set_pos(m, handle, at);
    EffectModule::set_rot(m, handle, &rot);
    // The funnel's own axis is z, which stands upright after the turn.
    EffectModule::set_scale(m, handle, &Vector3f { x: wide, y: wide, z: tall });
    EffectModule::set_alpha(m, handle, alpha);
}

// The swirl under his feet while he floats through a midair pose.
unsafe fn hover(f: &L2CFighterCommon, strength: f32) {
    let m = f.module_accessor;
    let e = entry(f);
    let tall = HOVER_HEIGHT;
    let at = Vector3f {
        x: PostureModule::pos_x(m),
        y: PostureModule::pos_y(m) + 1.5 - LIP * tall,
        z: PostureModule::pos_z(m),
    };
    // Wide end up at his feet, tapering away below.
    let rot = Vector3f { x: UPRIGHT, y: 0., z: 0. };
    if HOVER[e] == 0 {
        HOVER[e] = EffectModule::req(
            m, Hash40::new("pzenigame_hv_spin"), &at, &rot, 0.4, 0, -1, false, 0,
        ) as u32;
    }
    let handle = HOVER[e];
    if handle == 0 {
        return;
    }
    EffectModule::set_pos(m, handle, &at);
    EffectModule::set_rot(m, handle, &rot);
    let wide = HOVER_WIDTH * (0.4 + 0.6 * strength);
    EffectModule::set_scale(m, handle, &Vector3f { x: wide, y: wide, z: tall });
    EffectModule::set_alpha(m, handle, 0.85 * strength);
}

// The midair finisher: the two cones fly apart, up and down, while the storm's water blooms
// outward from the middle as a great spiral facing the camera.
unsafe fn burst(f: &L2CFighterCommon, age: i32) {
    let m = f.module_accessor;
    let e = entry(f);
    let k = age as f32;
    let (px, py, pz) = (PostureModule::pos_x(m), PostureModule::pos_y(m), PostureModule::pos_z(m));
    // The cones leave from the tight shape the storm wound into.
    let grow = 0.33 + 0.67 * ease(k / 8.);
    let wide = (AIR_WIDTH + 1.0 * ease(k / 12.)) * grow;
    let tall = (AIR_HEIGHT + 0.8 * ease(k / 12.)) * grow;
    let away = 22. * ease(k / 14.) + 0.66 * (k - 14.).max(0.);
    let alpha = 0.75 * ((26. - k) / 14.).max(0.).min(1.);
    let up = Vector3f { x: px, y: py + WAIST - OVERLAP + away + FOOT * tall, z: pz };
    place_funnel(f, 0, &up, UPRIGHT, wide, tall, alpha);
    let down = Vector3f { x: px, y: py + WAIST + OVERLAP - away - FOOT * tall, z: pz };
    place_funnel(f, 2, &down, HANGING, wide, tall, alpha);
    if SPINS[e][1] != 0 {
        EffectModule::set_alpha(m, SPINS[e][1], 0.);
    }
    // (frame it appears, starting size, first growth, frames of it, growth after, roll, opacity)
    const SPIRALS: [(f32, f32, f32, f32, f32, f32, f32); BURSTS] =
        [(0., 1.65, 3.6, 10., 0.12, 0., 0.9), (5., 1.0, 2.65, 12., 0.08, 150., 0.85)];
    let fade = ((42. - k) / 14.).max(0.).min(1.);
    for (i, &(delay, start, first, frames, after, roll, opacity)) in SPIRALS.iter().enumerate() {
        let since = k - delay;
        if since < 0. {
            continue;
        }
        let size = start + first * ease(since / frames) + after * (since - frames).max(0.);
        let at = Vector3f { x: px, y: py + WAIST, z: pz };
        // Left unturned, the funnel's axis points at the camera, so it reads as a spiral.
        let rot = Vector3f { x: 0., y: 0., z: roll };
        if BURST[e][i] == 0 {
            BURST[e][i] = EffectModule::req(
                m, Hash40::new("pzenigame_hv_spin"), &at, &rot, 1., 0, -1, false, 0,
            ) as u32;
        }
        let handle = BURST[e][i];
        if handle == 0 {
            continue;
        }
        EffectModule::set_pos(m, handle, &at);
        EffectModule::set_rot(m, handle, &rot);
        // Kept shallow so it doesn't reach into the camera.
        EffectModule::set_scale(m, handle, &Vector3f { x: size, y: size, z: size * 0.35 });
        EffectModule::set_alpha(m, handle, opacity * fade);
    }
}

// Starting and steering the drift. The stick moves the storm slowly with a gradual start and
// stop; in the air it only sinks a little.
unsafe fn start_drift(f: &mut L2CFighterCommon) {
    let e = entry(f);
    DRIFT[e] = 0.;
    RISE[e] = 0.;
    GROUNDED[e] = -1;
    f.clear_lua_stack();
    lua_args!(f, *FIGHTER_KINETIC_ENERGY_ID_STOP, *ENERGY_STOP_RESET_TYPE_AIR, 0f32, 0f32, 0f32, 0f32, 0f32);
    sv_kinetic_energy::reset_energy(f.lua_state_agent);
    f.clear_lua_stack();
    lua_args!(f, *FIGHTER_KINETIC_ENERGY_ID_STOP, 1f32, 1f32);
    sv_kinetic_energy::set_limit_speed(f.lua_state_agent);
    KineticModule::enable_energy(f.module_accessor, *FIGHTER_KINETIC_ENERGY_ID_STOP);
}

unsafe fn drift(f: &mut L2CFighterCommon, target: f32, step: f32) {
    let m = f.module_accessor;
    let e = entry(f);
    DRIFT[e] += (target - DRIFT[e]).max(-step).min(step);
    let air = StatusModule::situation_kind(m) == *SITUATION_KIND_AIR;
    if GROUNDED[e] != !air as i32 {
        GROUNDED[e] = !air as i32;
        // On the ground it stops at ledges instead of sliding off.
        let kind = if air { *GROUND_CORRECT_KIND_AIR } else { *GROUND_CORRECT_KIND_GROUND_CLIFF_STOP };
        GroundModule::correct(m, GroundCorrectKind(kind));
    }
    if !air {
        RISE[e] = 0.;
    }
    let fall: f32 = if air { (SINK + RISE[e]).min(CLIMB) } else { 0. };
    f.clear_lua_stack();
    lua_args!(f, *FIGHTER_KINETIC_ENERGY_ID_STOP, DRIFT[e], fall);
    sv_kinetic_energy::set_speed(f.lua_state_agent);
}

unsafe fn stop_drift(f: &mut L2CFighterCommon) {
    DRIFT[entry(f)] = 0.;
    KineticModule::unable_energy(f.module_accessor, *FIGHTER_KINETIC_ENERGY_ID_STOP);
    KineticModule::clear_speed_all(f.module_accessor);
}

// A water hitbox stretched from (height, distance) `a` to `b`; positive distance is ahead.
unsafe fn hit(
    f: &mut L2CFighterCommon,
    id: u64,
    radius: f32,
    a: (f32, f32),
    b: (f32, f32),
    damage: f32,
    angle: u64,
    growth: i32,
    base: i32,
    repeat: i32,
    hold: i32,
) {
    macros::ATTACK(
        f,
        id,
        0,
        Hash40::new("top"),
        damage,
        angle,
        growth,
        hold,
        base,
        radius,
        0.,
        a.0,
        a.1,
        Some(0.),
        Some(b.0),
        Some(b.1),
        // Short freeze on the repeating grips, so they don't stretch out the storm.
        if repeat > 0 { 0.25 } else { 0.4 },
        0.,
        *ATTACK_SETOFF_KIND_OFF,
        *ATTACK_LR_CHECK_POS,
        false,
        0,
        0.,
        repeat,
        false,
        false,
        false,
        false,
        false,
        *COLLISION_SITUATION_MASK_GA,
        *COLLISION_CATEGORY_MASK_ALL,
        *COLLISION_PART_MASK_ALL,
        false,
        Hash40::new("collision_attr_water"),
        *ATTACK_SOUND_LEVEL_L,
        *COLLISION_SOUND_ATTR_WATER,
        *ATTACK_REGION_WATER,
    );
    // Like every Final Smash, it can't be blocked.
    AttackModule::set_ignore_ground_shield(f.module_accessor, id as i32, true);
    AttackModule::set_ignore_just_shield(f.module_accessor, true);
}

// A weak pull on everyone outside the grip, drawing them in toward the storm.
unsafe fn drag(f: &mut L2CFighterCommon, t: i32) {
    let m = f.module_accessor;
    let me = TeamModule::team_no(m);
    let ramp = ease((t - SPIN) as f32 / PULL_GROW);
    let (x, y) = (PostureModule::pos_x(m), PostureModule::pos_y(m));
    for i in 0..Fighter::get_fighter_entry_count() {
        let id = Fighter::get_id_from_entry_id(i);
        if !sv_battle_object::is_active(id) {
            continue;
        }
        let o = sv_battle_object::module_accessor(id);
        if o.is_null() || o == m || TeamModule::team_no(o) == me {
            continue;
        }
        if StatusModule::status_kind(o) == *FIGHTER_STATUS_KIND_DEAD {
            continue;
        }
        let (dx, dy) = (x - PostureModule::pos_x(o), y + 10. - PostureModule::pos_y(o));
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 2. || dist > DRAG_RANGE {
            continue;
        }
        // Gentle at the edge, noticeably stronger the closer they are, never past the middle.
        let near = 1. - dist / DRAG_RANGE;
        let speed = (DRAG_SPEED * ramp * near * (1. + near)).min(dist);
        // Straight below him, even someone standing is lifted off the ground into the pull.
        let below_him = y - PostureModule::pos_y(o) > 4. && dx.abs() < DRAG_LIFT_WIDTH;
        if below_him && StatusModule::situation_kind(o) == *SITUATION_KIND_GROUND {
            StatusModule::set_situation_kind(o, SituationKind(*SITUATION_KIND_AIR), false);
            GroundModule::correct(o, GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
        }
        let up = if below_him {
            // Strong enough to beat their fall, and never past the height of his middle.
            (DRAG_LIFT_SPEED * ramp).min(dy.max(0.))
        } else if StatusModule::situation_kind(o) == *SITUATION_KIND_AIR {
            dy / dist * speed
        } else {
            0.
        };
        PostureModule::add_pos_2d(o, &Vector2f { x: dx / dist * speed, y: up });
    }
}

// Where the crystal sits: just in front of his raised hand, toward the camera.
unsafe fn in_hand(f: &L2CFighterCommon) -> Vector3f {
    let mut hand = Vector3f { x: 0., y: 0., z: 0. };
    ModelModule::joint_global_position(f.module_accessor, Hash40::new("handr"), &mut hand, true);
    Vector3f { x: hand.x - 1., y: hand.y + 1.0, z: hand.z + 2.5 }
}

// The finisher keeps the size of wherever it started, ground or air.
unsafe fn finish_scale(f: &L2CFighterCommon) -> f32 {
    if AIR_FINISH[entry(f)] { 1. } else { GROUND_SIZE }
}

// The stage stays in view but darkened, with the values Mewtwo's Final Smash uses.
unsafe fn dim_stage(f: &mut L2CFighterCommon) {
    macros::FILL_SCREEN_MODEL_COLOR(
        f, 1, 0, 0.15, 0.15, 0.15, 0, 0, 0, 1, 1.2,
        *smash::lib::lua_const::EffectScreenLayer::GROUND, *EFFECT_SCREEN_PRIO_FINAL,
    );
}

unsafe fn tell_game(f: &mut L2CFighterCommon, signal: u64) {
    f.clear_lua_stack();
    lua_args!(f, Hash40::new_raw(signal));
    sv_battle_object::notify_event_msc_cmd(f.lua_state_agent);
    f.pop_lua_stack(1);
}

unsafe extern "C" fn start(f: &mut L2CFighterCommon) -> L2CValue {
    if !solo(f) {
        return original_status(Main, f, *FIGHTER_STATUS_KIND_FINAL)(f);
    }
    tell_game(f, FINAL_BEGUN);
    let m = f.module_accessor;
    // The game's end routine looks for this flag, and clears it, as it finishes.
    WorkModule::on_flag(m, *FIGHTER_INSTANCE_WORK_ID_FLAG_FINAL_STATUS);
    let e = entry(f);
    SPINS[e] = [0; 3];
    HOVER[e] = 0;
    BURST[e] = [0; BURSTS];
    AIR_FINISH[e] = false;
    DRIFT[e] = 0.;
    // The move plays facing right; his own facing comes back afterwards.
    FACING[e] = PostureModule::lr(m);
    PostureModule::set_lr(m, 1.);
    PostureModule::update_rot_y_lr(m);
    KineticModule::clear_speed_all(m);
    KineticModule::change_kinetic(m, *FIGHTER_KINETIC_TYPE_RESET);
    HitModule::set_whole(m, HitStatus(*HIT_STATUS_XLU), 0);
    // Same opening calls the game's own Final Smashes use: opponents crawl, cut-in, zoom.
    // Opponents stay slowed through the reveal and the tuck, until the shell starts to spin.
    macros::SLOW_OPPONENT(f, 100., (SPIN + 2) as f32);
    EffectModule::req_screen(m, Hash40::new("bg_ptrainer_final"), false, false, false);
    // Flip into the reveal, starting the way he was facing, while the camera moves in. In
    // midair the flip ends floating, with no crouch or landing.
    let flip = if airborne(f) { "codex_hydro_air_reveal" } else { "appeal_hi_r" };
    motion_from(f, flip, REVEAL_START, FLIP_RATE);
    face_camera(f, 0);
    macros::PLAY_SE(f, Hash40::new("se_common_smash_start"));
    f.sub_shift_status_main(L2CValue::Ptr(update as *const () as _))
}

unsafe extern "C" fn update(f: &mut L2CFighterCommon) -> L2CValue {
    let m = f.module_accessor;
    let t = f.global_table[0xe].get_f32() as i32;
    if t < TUCK + UNTURN {
        face_camera(f, t);
    }
    // The midair poses float on a swirl, which fades once the storm has taken over.
    if airborne(f) && (t < SPIN + 30 || t >= RECOVER) {
        let rise = ease(t as f32 / 20.);
        let strength = if t < SPIN {
            rise
        } else if t < RECOVER {
            1. - ease((t - SPIN) as f32 / 30.)
        } else {
            ease((t - RECOVER) as f32 / 12.) * (1. - ease((t - DONE + 12) as f32 / 12.))
        };
        hover(f, strength);
    } else if HOVER[entry(f)] != 0 {
        EffectModule::set_alpha(m, HOVER[entry(f)], 0.);
    }
    if t == 8 {
        let scale = PostureModule::scale(m);
        macros::CAM_ZOOM_IN_arg5(f, 4., 0., scale * 2.1, 0., 0.);
        cutin::starting(entry(f));
        macros::FT_START_CUTIN(f);
    }
    if t == TUCK {
        cutin::started(entry(f));
    }
    if t == REVEAL {
        MotionModule::set_rate(m, HOLD_RATE);
        // His Final Smash cry with the end held (added to the solo sound bank).
        macros::PLAY_SE(f, Hash40::new("se_pzenigame_hydro_scream"));
        // The sound mod fills this slot with the Z-move shimmer from Incineroar's Final Smash.
        macros::PLAY_SE(f, Hash40::new("se_pzenigame_hydro_z_chime"));
        let flat = Vector3f { x: 0., y: HELD_YAW, z: 0. };
        let at = in_hand(f);
        let crystal = EffectModule::req(
            m, Hash40::new("pzenigame_waterium"), &at, &flat, CRYSTAL_SIZE, 0, -1, false, 0,
        ) as u32;
        CRYSTAL[entry(f)] = crystal;
        let behind = Vector3f { x: at.x, y: at.y, z: at.z - 1.5 };
        EffectModule::req(m, Hash40::new("pzenigame_zsparkle"), &behind, &flat, 0.45, 0, -1, false, 0);
        ControlModule::set_rumble(m, Hash40::new("rbkind_explosionm"), 8, false, 0x50000000);
    }
    if (REVEAL..TUCK).contains(&t) && CRYSTAL[entry(f)] != 0 {
        // He is holding it: it pops in and then stays in his hand, turned just enough
        // to read as a solid crystal.
        let at = in_hand(f);
        EffectModule::set_pos(m, CRYSTAL[entry(f)], &at);
        EffectModule::set_rot(m, CRYSTAL[entry(f)], &Vector3f { x: 0., y: HELD_YAW, z: 0. });
        let pop = ((t - REVEAL) as f32 / 10.).min(1.);
        scale_effect(f, CRYSTAL[entry(f)], CRYSTAL_SIZE * (0.3 + 0.7 * pop + 0.18 * (pop * 3.1416).sin()));
    }
    // The taunt's own cry would talk over the Final Smash cry.
    if (8..TUCK).contains(&t) {
        macros::STOP_SE(f, Hash40::new("vc_pzenigame_appeal02"));
    }
    if t == REVEAL + HOLD / 2 {
        macros::EFFECT_FOLLOW(f, Hash40::new("sys_flash"), Hash40::new("handr"),
            0, 0, 0, 0, 0, 0, 0.2, true);
        macros::LAST_EFFECT_SET_COLOR(f, 0.15, 0.35, 1.0);
    }
    if t == TUCK {
        CRYSTAL[entry(f)] = 0;
        EffectModule::kill_kind(m, Hash40::new("pzenigame_waterium"), false, true);
        EffectModule::kill_kind(m, Hash40::new("pzenigame_zsparkle"), false, true);
        // The dark backdrop is only for the close-up; the stage returns for the storm.
        EffectModule::remove_screen(m, Hash40::new("bg_ptrainer_final"), 20);
        dim_stage(f);
        macros::CAM_ZOOM_OUT(f);
        // A hop that carries the grin up and closes into the shell, with no cut between.
        let tuck = if airborne(f) { "codex_hydro_air_tuck" } else { "codex_hydro_tuck" };
        motion(f, tuck, TUCK_END as f32 / TUCK_TIME as f32);
        macros::PLAY_SE(f, Hash40::new("se_pzenigame_special_s01"));
    }
    // The shell closes partway through the hop.
    if t == TUCK + 17 {
        macros::PLAY_SE(f, Hash40::new("se_pzenigame_hide_shell"));
    }
    if t == SPIN {
        // The water starts in whichever shape suits where he is.
        AIRNESS[entry(f)] = if airborne(f) { 1. } else { 0. };
        // The game's own Withdraw shell spin; its script supplies the shell effects and sound.
        motion(f, "special_s", SPIN_START);
    }
    if t == SPIN + 2 {
        // Replace Withdraw's own body hitbox with the vortex.
        AttackModule::clear_all(m);
        macros::PLAY_SE(f, Hash40::new("se_pzenigame_final_lp"));
        // One sphere the size of the spiral. Autolink with fixed knockback, as the game's own
        // multi-hit moves that gather opponents do.
        // It starts close in and widens with the water.
        let start = PULL_START * reach_scale(ease(AIRNESS[entry(f)]));
        hit(f, 0, start, (10., 0.), (10., 0.), PULL_DAMAGE, 368, 100, 0, PULL_REHIT, PULL_HOLD);
        start_drift(f);
    }
    if t == CRASH {
        AIR_FINISH[entry(f)] = airborne(f);
    }
    if (SPIN..CRASH + 44).contains(&t) {
        hurricane(f, t);
    }
    if AIR_FINISH[entry(f)] && (CRASH..CRASH + 44).contains(&t) {
        burst(f, t - CRASH);
    }
    if (SPIN + 2..CRASH).contains(&t) {
        drag(f, t);
    }
    if (SPIN..CRASH).contains(&t) {
        if t >= SPIN + 2 {
            AttackModule::set_vec_target_pos(m, 0, Hash40::new("top"), &Vector2f { x: 0., y: 11. }, PULL_FRAMES, false);
            let spread = ease((t - SPIN) as f32 / PULL_GROW);
            let size = reach_scale(ease(AIRNESS[entry(f)]));
            AttackModule::set_size(m, 0, (PULL_START + (REACH - PULL_START) * spread) * size);
        }
        let age = t - SPIN;
        let wind = ((t - DROP) as f32 / (CRASH - DROP) as f32).max(0.);
        let turning = SPIN_START + (SPIN_FULL - SPIN_START) * ease(age as f32 / BUILD as f32);
        MotionModule::set_rate(m, turning + (SPIN_WIND - SPIN_FULL) * wind);
        if t >= SPIN + 2 {
            let e = entry(f);
            RISE[e] = (RISE[e] - RISE_DECAY).max(0.);
            if t < DROP && ControlModule::check_button_trigger(m, *CONTROL_PAD_BUTTON_SPECIAL) {
                RISE[e] = (RISE[e] + RISE_PRESS).min(CLIMB - SINK);
            }
            if t < DROP {
                let stick = ControlModule::get_stick_x(m);
                drift(f, stick * DRIFT_SPEED, DRIFT_ACCEL);
            } else {
                RISE[e] = 0.;
                drift(f, 0., DRIFT_BRAKE);
            }
        }
        if t < DROP && age % 36 == 18 {
            let name = if (age / 36) % 2 == 0 { "se_common_swim_high_01" } else { "se_common_swim_high_02" };
            macros::PLAY_SE(f, Hash40::new(name));
        }
    }
    if t == DROP {
        macros::PLAY_SE(f, Hash40::new("se_pzenigame_swing_l"));
    }
    if t == CRASH {
        AttackModule::clear_all(m);
        stop_drift(f);
        let blast = BLAST * finish_scale(f);
        hit(f, 0, blast, (10., 0.), (10., 0.), 20., 45, 85, 65, 0, 0);
        AttackModule::set_final_finish_cut_in(m, 0, true, true, -1.0, false);
        macros::STOP_SE(f, Hash40::new("se_pzenigame_hydro_scream"));
        macros::STOP_SE(f, Hash40::new("se_pzenigame_final_lp"));
        macros::STOP_SE(f, Hash40::new("se_pzenigame_special_s02"));
        macros::PLAY_SE(f, Hash40::new("se_pzenigame_special_h01"));
        macros::PLAY_SE(f, Hash40::new("se_common_c_water_m"));
        macros::QUAKE(f, *CAMERA_QUAKE_KIND_L);
        ControlModule::set_rumble(m, Hash40::new("rbkind_explosionm"), 20, false, 0x50000000);
    }
    if t == CRASH {
        ground_water(f, "pzenigame_takinobori_start", 5.8, 2.8, 1.);
        ground_water(f, "pzenigame_water_ripple", 6.8, 6.8, 1.);
        let size = finish_scale(f);
        water(f, "pzenigame_takinobori_end", 10., 0., (0., 0., 0.), 4.0 * size);
        macros::EFFECT_FOLLOW(f, Hash40::new("sys_flash"), Hash40::new("top"),
            0, 10, 0, 0, 0, 0, 0.45, true);
        macros::LAST_EFFECT_SET_COLOR(f, 0.35, 0.65, 1.0);
    }
    if (CRASH + 8..CRASH + 44).contains(&t) {
        // The wave: one expanding sphere, shown by the spiral bursting outward.
        let age = t - CRASH - 8;
        let size = finish_scale(f);
        let radius = (WAVE_START + age as f32 * WAVE_GROW) * size;
        if age == 0 {
            // Attack 0 stays alive (tiny) so anyone the crash hit is not hit again by the wave:
            // both share hit group 0.
            AttackModule::set_size(m, 0, 0.1);
            hit(f, 1, radius, (10., 0.), (10., 0.), 14., 42, 66, 48, 0, 0);
            macros::PLAY_SE(f, Hash40::new("se_pzenigame_special_h02"));
        }
        AttackModule::set_size(m, 1, radius);
        if age == 6 {
            water(f, "pzenigame_takinobori_end", 10., 0., (0., 0., 0.), 5.4 * size);
        }
        if age == 14 {
            macros::PLAY_SE(f, Hash40::new("se_common_swim_high_01"));
        }
    }
    if t == CRASH + 44 {
        stop_storm(f);
        AttackModule::clear_all(m);
    }
    if t == RECOVER {
        macros::CANCEL_FILL_SCREEN(f, 1, 10);
        restore_facing(f);
        AttackModule::clear_all(m);
        EffectModule::kill_kind(m, Hash40::new("pzenigame_karanikomoru"), false, true);
        EffectModule::kill_kind(m, Hash40::new("pzenigame_karanikomoru_line"), false, true);
        let exit = if airborne(f) {
            "codex_hydro_air_exit"
        } else if PostureModule::lr(m) > 0. {
            "appeal_lw_r"
        } else {
            "appeal_lw_l"
        };
        motion_from(f, exit, EXIT_START, 1.);
        JostleModule::set_status(m, true);
    }
    // The midair exit has no taunt script of its own, so it gets the taunt's second sound here.
    if t == RECOVER + 34 && MotionModule::motion_kind(m) == Hash40::new("codex_hydro_air_exit").hash {
        macros::PLAY_SE(f, Hash40::new("se_pzenigame_appeal_l02"));
    }
    if t >= DONE {
        let next = if StatusModule::situation_kind(m) == *SITUATION_KIND_AIR {
            *FIGHTER_STATUS_KIND_FALL
        } else {
            *FIGHTER_STATUS_KIND_WAIT
        };
        f.change_status(next.into(), false.into());
        return 1.into();
    }
    0.into()
}

unsafe extern "C" fn end(f: &mut L2CFighterCommon) -> L2CValue {
    if !solo(f) {
        return original_status(End, f, *FIGHTER_STATUS_KIND_FINAL)(f);
    }
    cutin::started(entry(f));
    stop_storm(f);
    KineticModule::unable_energy(f.module_accessor, *FIGHTER_KINETIC_ENERGY_ID_STOP);
    restore_facing(f);
    for name in [
        "pzenigame_waterium", "pzenigame_zsparkle", "pzenigame_water_ripple",
        "pzenigame_takinobori_start",
        "pzenigame_karanikomoru", "pzenigame_karanikomoru_line",
    ] {
        EffectModule::kill_kind(f.module_accessor, Hash40::new(name), false, true);
    }
    EffectModule::remove_screen(f.module_accessor, Hash40::new("bg_ptrainer_final"), 0);
    macros::CANCEL_FILL_SCREEN(f, 1, 10);
    CRYSTAL[entry(f)] = 0;
    RISE[entry(f)] = 0.;
    macros::STOP_SE(f, Hash40::new("se_pzenigame_hydro_scream"));
    macros::STOP_SE(f, Hash40::new("se_pzenigame_final_lp"));
    macros::STOP_SE(f, Hash40::new("se_pzenigame_special_s02"));
    JostleModule::set_status(f.module_accessor, true);
    AttackModule::clear_all(f.module_accessor);
    HitModule::set_whole(f.module_accessor, HitStatus(*HIT_STATUS_NORMAL), 0);
    macros::CAM_ZOOM_OUT(f);
    // The game's own end routine, which tells it the Final Smash is over.
    original_status(End, f, *FIGHTER_STATUS_KIND_FINAL)(f)
}

// The "final" motions carry the game's Hydro Pump script. Only a solo Squirtle ever plays
// them, so they are emptied and the status above drives everything.
unsafe extern "C" fn nothing(_: &mut smash::lua2cpp::L2CAgentBase) {}

// Remembers each player's Squirtle color for the results screen's stock icons.
extern "C" fn track_color(f: &mut L2CFighterCommon) {
    unsafe {
    if smash::app::stage::get_stage_id() == 0x136 {
        cutin::on_results();
        return;
    }
    let m = f.module_accessor;
    cutin::track(
        entry(f),
        WorkModule::get_int(m, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR),
        !solo(f),
        StatusModule::status_kind(m) == *FIGHTER_STATUS_KIND_ENTRY,
    );
    }
}

const SQUIRTLE_COSTUMES: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

#[skyline::main(name = "hydro_vortex")]
pub fn main() {
    cutin::install();
    // Ultimate S (and any mod that does the same) installs its Squirtle scripts for costumes 0-7
    // only. Smashline then ignores every script that was installed without a costume list for
    // those costumes. So ours carry the same list, which Smashline shares between the two.
    let agent = &mut Agent::new("pzenigame");
    agent.set_costume(SQUIRTLE_COSTUMES.to_vec());
    for script in [
        "game_final", "effect_final", "sound_final", "expression_final",
        "game_finalair", "effect_finalair", "sound_finalair", "expression_finalair",
        "game_codex_hydro_air_reveal", "effect_codex_hydro_air_reveal",
        "sound_codex_hydro_air_reveal", "expression_codex_hydro_air_reveal",
        "game_codex_hydro_air_exit", "effect_codex_hydro_air_exit",
        "sound_codex_hydro_air_exit", "expression_codex_hydro_air_exit",
        "game_codex_hydro_tuck", "effect_codex_hydro_tuck",
        "sound_codex_hydro_tuck", "expression_codex_hydro_tuck",
        "game_codex_hydro_air_tuck", "effect_codex_hydro_air_tuck",
        "sound_codex_hydro_air_tuck", "expression_codex_hydro_air_tuck",
    ] {
        agent.acmd(script, nothing, Priority::Default);
    }
    agent
        .on_line(Main, track_color)
        .status(Main, *FIGHTER_STATUS_KIND_FINAL, start)
        .status(End, *FIGHTER_STATUS_KIND_FINAL, end)
        .install();
}
