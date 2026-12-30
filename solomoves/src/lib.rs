static mut SQ_AIR_USED: [bool; 8] = [false; 8];
static mut SQ_AIR_ACTIVE: [bool; 8] = [false; 8];
static mut SQ_AIR_RELEASED: [bool; 8] = [false; 8];
const SQ_STALL_FRAMES: i32 = 12;
const SQ_COUNTER_HITLAG: i32 = 21;
const SQ_INFLATE: i32 = 2;
// v92: fragments run at SQ_FRAG_SLOW x the old speed. Gravity scales by the square and lifetime by 1/SQ_FRAG_SLOW, so the flight path is exactly the old one, just slower and longer-lived.
const SQ_FRAG_SLOW: f32 = 0.8;
// v95: combo tool. Extra hitstun frames on every fragment (the game's own hitstun modifier).
const SQ_FRAG_HITSTUN: f32 = 12.0;
// v95: a blast that is not a counter uses weight-based set knockback, so it keeps a victim close at any percent.
const SQ_COMBO_KBG: i32 = 100;
const SQ_COMBO_FKB: i32 = 30;
const SQ_COMBO_BKB: i32 = 10;
// v95: the follow-up fragment flies at this speed toward the blast victim for up to this many frames, and pops them upward.
const SQ_SEEK_SPEED: f32 = 3.0;
const SQ_SEEK_FRAMES: i32 = 20;
const SQ_SEEK_ANGLE: u64 = 80;
static mut SQ_COMBO_BURST: [bool; 8] = [false; 8];
// Burst hitbox matches the peak shell swell (2.7x of an estimated ~5u shell radius).
const SQ_SHELL_PEAK: f32 = 1.9;
const SQ_BURST_RADIUS: f32 = 12.0; // bigger than the shell: covers the sparkle/fragment spread
const SQ_BURST_RADIUS_END: f32 = 8.0;
const SQ_LAND_CANCEL_K: i32 = 14; // landing may cancel only after the burst hitbox (k<=5) and shell deflate (k<=13) are done
// Counter damage multiplier chosen by the user: 0.8x of the countered hit, no cap.
const SQ_COUNTER_MULT: f32 = 0.8;
const SQ_BIG_SCALE: f32 = 0.45;
const SQ_SPARKLE_FX: [&str; 2] = ["sys_smash_flash_s", "sys_smash_flash"];
const SQ_RELEASE_SPEED: f32 = 1.35;

use smash_script::{shield, lua_args};
use smash::app::lua_bind::*;
use smash::app::{GroundCliffCheckKind, SituationKind};
use smash::lib::lua_const::*;
use smash::lib::L2CValue;
use smash::lua2cpp::L2CFighterCommon;
use smash::phx::Hash40;
use smash_script::macros;
use smashline::*;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};


static mut SQ_SHARD_HANDLES: [[u32; 8]; 8] = [[0; 8]; 8];

static mut SQ_BIG: [[u32; 7]; 8] = [[0; 7]; 8];
const SQ_BIG_DIRS: [(f32, f32); 7] = [(-1.0, 1.1), (1.0, 1.1), (0.0, 1.5), (-1.5, 0.4), (1.5, 0.4), (-0.9, -0.1), (0.9, -0.1)];

// Visual-only layered break: large shell chunks fly off the shell. Effects only, no hitboxes.
unsafe fn sq_big_frags(m: *mut smash::app::BattleObjectModuleAccessor, k: i32) {
    let e = entry(m);
    let lr = PostureModule::lr(m);
    let t = k as f32;
    if k >= 0 && k < 10 && k % 2 == 0 {
        // white sparkles around the shell; try stock names in order, log which one returns a handle
        let a = k as f32 * 1.7;
        for j in 0..3 {
            let ang = a + j as f32 * 2.09;
            let pos = smash::phx::Vector3f { x: PostureModule::pos_x(m) + ang.cos() * 8.0, y: PostureModule::pos_y(m) + 7.0 + ang.sin() * 7.0, z: PostureModule::pos_z(m) };
            let rot = smash::phx::Vector3f { x: 0.0, y: 0.0, z: 0.0 };
            for name in SQ_SPARKLE_FX.iter() {
                let h = EffectModule::req(m, Hash40::new(name), &pos, &rot, 1.7, 0, -1, false, 0);
                if k == 0 && j == 0 { log(&format!("v48 sparkle fx={name} handle={h}")); }
                if h != 0 { break; }
            }
        }
    }
    let mut made = 0;
    for i in 0..7 {
        let (dx, dy) = SQ_BIG_DIRS[i];
        let pos = smash::phx::Vector3f {
            x: PostureModule::pos_x(m) + dx * 0.9 * t * lr,
            y: PostureModule::pos_y(m) + 4.0 + dy * 0.9 * t - 0.035 * t * t,
            z: PostureModule::pos_z(m),
        };
        let rot = smash::phx::Vector3f { x: t * 7.0 + i as f32 * 50.0, y: t * 10.0, z: t * 5.0 + i as f32 * 30.0 };
        let mut h = SQ_BIG[e][i];
        if h == 0 || !EffectModule::is_exist_effect(m, h) {
            if h != 0 { continue; } // already finished
            if made >= 7 { continue; }
            made += 1;
            h = EffectModule::req(m, Hash40::new("pzenigame_shell_fragment"), &pos, &rot, SQ_BIG_SCALE, 0, -1, false, 0) as u32;
            tint_fragment(m, h);
            SQ_BIG[e][i] = h;
        }
        if h != 0 && EffectModule::is_exist_effect(m, h) {
            EffectModule::set_pos(m, h, &pos);
            EffectModule::set_rot(m, h, &rot);
        }
    }
}

unsafe fn sq_clear_shards(m: *mut smash::app::BattleObjectModuleAccessor) {
    let e = entry(m);
    for i in 0..7 {
        let h = SQ_BIG[e][i];
        if h != 0 {
            if EffectModule::is_exist_effect(m, h) { EffectModule::kill(m, h, false, true); }
            SQ_BIG[e][i] = 0;
        }
    }
    for i in 0..8 {
        let h = SQ_SHARD_HANDLES[e][i];
        if h != 0 {
            if EffectModule::is_exist_effect(m, h) {
                EffectModule::kill(m, h, false, true);
            }
            SQ_SHARD_HANDLES[e][i] = 0;
        }
    }
}

unsafe fn sq_update_shard(m: *mut smash::app::BattleObjectModuleAccessor, i: usize, k: i32, y: f32, z: f32) {
    let e = entry(m);
    let pos = smash::phx::Vector3f {
        x: PostureModule::pos_x(m) + z * PostureModule::lr(m),
        y: PostureModule::pos_y(m) + y,
        z: PostureModule::pos_z(m),
    };
    let rot = smash::phx::Vector3f {
        x: k as f32 * 4.0 + i as f32 * 45.0,
        y: k as f32 * 6.0,
        z: i as f32 * 45.0 + k as f32 * 3.0,
    };
    let mut h = SQ_SHARD_HANDLES[e][i];
    if h == 0 || !EffectModule::is_exist_effect(m, h) {
        h = EffectModule::req(m, Hash40::new("pzenigame_shell_fragment"), &pos, &rot, 1.0, 0, -1, false, 0) as u32;
        tint_fragment(m, h);
        SQ_SHARD_HANDLES[e][i] = h;
    }
    if h != 0 && EffectModule::is_exist_effect(m, h) {
        EffectModule::set_pos(m, h, &pos);
        EffectModule::set_rot(m, h, &rot);
    }
}

struct Prof(std::time::Instant, i32);
impl Drop for Prof { fn drop(&mut self) { let us = self.0.elapsed().as_micros(); if us > 6000 { log(&format!("v63 prof loop n={} took {}us", self.1, us)); } } }
fn lap(t: &mut std::time::Instant, label: &str) { let us = t.elapsed().as_micros(); if us > 2000 { log(&format!("v63 prof {} {}us", label, us)); } *t = std::time::Instant::now(); }

static SQ_CFG: AtomicUsize = AtomicUsize::new(0);
static SQ_MOVES: AtomicUsize = AtomicUsize::new(0);
fn cfg() -> usize { SQ_CFG.load(Ordering::Relaxed) }

static LOG_TX: std::sync::Mutex<Option<std::sync::mpsc::Sender<String>>> = std::sync::Mutex::new(None);

fn log_direct(line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("sd:/ultimate/solo_diag.log")
    {
        let _ = writeln!(f, "{}", line);
    }
}

// v62: log writes go to a background thread so SD file I/O never stalls the game loop.
static VERBOSE: AtomicBool = AtomicBool::new(false);
static LOG_MUTE: AtomicBool = AtomicBool::new(false);
static LOG_BUF: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
fn log_flush() {
    LOG_MUTE.store(false, Ordering::Relaxed);
    let v: Vec<String> = match LOG_BUF.lock() { Ok(mut b) => std::mem::take(&mut *b), Err(_) => return };
    for l in v { log_raw(&l); }
}
static LOG_T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
fn log(line: &str) {
    if !VERBOSE.load(Ordering::Relaxed) { return; }
    let ms = LOG_T0.get_or_init(std::time::Instant::now).elapsed().as_millis();
    let stamped = format!("[{}] {}", ms, line);
    if LOG_MUTE.load(Ordering::Relaxed) { if let Ok(mut b) = LOG_BUF.lock() { b.push(stamped); } return; }
    log_raw(&stamped);
}
fn log_raw(line: &str) {
    let mut g = match LOG_TX.lock() { Ok(g) => g, Err(_) => { log_direct(line); return; } };
    if g.is_none() {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let ok = std::thread::Builder::new().name("solo_log".into()).spawn(move || {
            while let Ok(first) = rx.recv() {
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("sd:/ultimate/solo_diag.log") {
                    let _ = writeln!(f, "{}", first);
                    while let Ok(more) = rx.try_recv() { let _ = writeln!(f, "{}", more); }
                }
            }
        }).is_ok();
        if ok { *g = Some(tx); } else { drop(g); log_direct(line); return; }
    }
    if let Some(tx) = g.as_ref() {
        if tx.send(line.to_string()).is_err() { drop(g); log_direct(line); }
    }
}

unsafe fn ma(fighter: &mut L2CFighterCommon) -> *mut smash::app::BattleObjectModuleAccessor {
    smash::app::sv_system::battle_object_module_accessor(fighter.lua_state_agent)
}

// Solo Pokemon are never linked to a Pokemon Trainer. The Trainer's own Pokemon are.
unsafe fn is_solo(m: *mut smash::app::BattleObjectModuleAccessor) -> bool {
    !LinkModule::is_link(m, *FIGHTER_POKEMON_LINK_NO_PTRAINER)
}

unsafe fn is_ground_attack_status(status: i32) -> bool {
    status == *FIGHTER_STATUS_KIND_ATTACK
        || status == *FIGHTER_STATUS_KIND_ATTACK_DASH
        || status == *FIGHTER_STATUS_KIND_ATTACK_S3
        || status == *FIGHTER_STATUS_KIND_ATTACK_HI3
        || status == *FIGHTER_STATUS_KIND_ATTACK_LW3
        || status == *FIGHTER_STATUS_KIND_ATTACK_S4_START
        || status == *FIGHTER_STATUS_KIND_ATTACK_S4
        || status == *FIGHTER_STATUS_KIND_ATTACK_HI4_START
        || status == *FIGHTER_STATUS_KIND_ATTACK_HI4
        || status == *FIGHTER_STATUS_KIND_ATTACK_LW4_START
        || status == *FIGHTER_STATUS_KIND_ATTACK_LW4
        || status == *FIGHTER_STATUS_KIND_ATTACK_100
        || status == *FIGHTER_STATUS_KIND_LANDING_ATTACK_AIR
        || status == *FIGHTER_STATUS_KIND_ATTACK_AIR
        || status == *FIGHTER_STATUS_KIND_LANDING
        || status == *FIGHTER_STATUS_KIND_LANDING_LIGHT
}

unsafe fn can_start(status: i32) -> bool {
    status == *FIGHTER_STATUS_KIND_WAIT
        || status == *FIGHTER_STATUS_KIND_WALK
        || status == *FIGHTER_STATUS_KIND_DASH
        || status == *FIGHTER_STATUS_KIND_RUN
        || status == *FIGHTER_STATUS_KIND_TURN
        || status == *FIGHTER_STATUS_KIND_SQUAT
        || status == *FIGHTER_STATUS_KIND_SQUAT_WAIT
        || status == *FIGHTER_STATUS_KIND_JUMP_SQUAT
        || status == *FIGHTER_STATUS_KIND_JUMP
        || status == *FIGHTER_STATUS_KIND_JUMP_AERIAL
        || status == *FIGHTER_STATUS_KIND_FALL
        || status == *FIGHTER_STATUS_KIND_FALL_AERIAL
        || status == *FIGHTER_STATUS_KIND_DAMAGE_FALL
        || status == *FIGHTER_STATUS_KIND_RUN_BRAKE
        || status == *FIGHTER_STATUS_KIND_TURN_DASH
        || status == *FIGHTER_STATUS_KIND_TURN_RUN
}

// 1.0.1: shell fragments take the color of each costume's shell. The fragment model in the
// effect file is gray (same shading, no color of its own) and drawn with a white layer color,
// so this tint is the whole color. Each value is that costume's back plate color, the average
// of the shell in its body texture, made 2.4 times brighter in linear light so the fragments
// read like the lit shell, then divided by the gray model's 0.766 average. EffectForge renders
// of all eight match the shell hues. Slots past 8 use costume 1's brown.
const SHELL_TINTS: [(f32, f32, f32); 8] = [
    (0.517, 0.161, 0.019), // 1 brown #714012
    (0.747, 0.1, 0.146), // 2 crimson #86323D
    (0.161, 0.416, 0.151), // 3 green #40663E
    (0.998, 0.32, 0.621), // 4 pink #995A7B
    (0.771, 0.676, 0.1), // 5 olive #888032
    (0.914, 0.914, 0.914), // 6 gray #939393
    (0.111, 0.214, 0.449), // 7 navy #2F425F, 1.25x brighter: the darkest shell read too dark on screen
    (0.209, 0.1, 0.258), // 8 purple #493251
];

unsafe fn tint_fragment(m: *mut smash::app::BattleObjectModuleAccessor, handle: u32) {
    if handle == 0 {
        return;
    }
    let color = WorkModule::get_int(m, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
    let (r, g, b) = usize::try_from(color).ok().and_then(|c| SHELL_TINTS.get(c)).copied().unwrap_or(SHELL_TINTS[0]);
    EffectModule::set_rgb(m, handle, r, g, b);
}

// Being sent flying by a hit, from the start of hitstun until tumble or landing.
unsafe fn is_launched(status: i32) -> bool {
    status == *FIGHTER_STATUS_KIND_DAMAGE_AIR
        || status == *FIGHTER_STATUS_KIND_DAMAGE_FLY
        || status == *FIGHTER_STATUS_KIND_DAMAGE_FLY_ROLL
        || status == *FIGHTER_STATUS_KIND_DAMAGE_FLY_METEOR
}

// ---- trigger: solos never enter SPECIAL_LW on their own, so push them into it on Down+B


// ---- shared status Pre
unsafe fn solo_pre(fighter: &mut L2CFighterCommon) -> L2CValue {
    let m = ma(fighter);
    StatusModule::init_settings(
        m,
        SituationKind(*SITUATION_KIND_NONE),
        *FIGHTER_KINETIC_TYPE_UNIQ,
        *GROUND_CORRECT_KIND_KEEP as u32,
        GroundCliffCheckKind(*GROUND_CLIFF_CHECK_KIND_NONE),
        true,
        *FIGHTER_STATUS_WORK_KEEP_FLAG_ALL_FLAG,
        *FIGHTER_STATUS_WORK_KEEP_FLAG_ALL_INT,
        *FIGHTER_STATUS_WORK_KEEP_FLAG_ALL_FLOAT,
        0,
    );
    FighterStatusModuleImpl::set_fighter_status_data(
        m,
        false,
        *FIGHTER_TREADED_KIND_NO_REAC,
        false,
        false,
        false,
        (*FIGHTER_LOG_MASK_FLAG_ATTACK_KIND_SPECIAL_LW
            | *FIGHTER_LOG_MASK_FLAG_ACTION_CATEGORY_ATTACK
            | *FIGHTER_LOG_MASK_FLAG_ACTION_TRIGGER_ON) as u64,
        0,
        *FIGHTER_POWER_UP_ATTACK_BIT_SPECIAL_LW as u32,
        0,
    );
    0.into()
}

// ---- Charizard: Rock Smash (borrowed animation for now: down tilt / down air)





// ---------- shared helpers for the frame-counter driven moves ----------
static mut CNT: [i32; 8] = [0; 8];
static mut SQ_VX: [f32; 8] = [0.0; 8];
static mut SQ_TO_SPAWN: [i32; 8] = [0; 8];
static mut SQ_REGEN: [bool; 8] = [false; 8];
static mut SQ_ATK_HOLD: [bool; 8] = [false; 8];
static mut SQ_GEN_NOW: [bool; 8] = [false; 8];
static WATER_OK: AtomicUsize = AtomicUsize::new(0);
const SQ_WATER_FX: [&str; 12] = ["pzenigame_withdraw","pzenigame_withdraw_water","pzenigame_withdraw_splash","pzenigame_withdraw_smoke","pzenigame_waterfall","pzenigame_waterfall_water","pzenigame_water_splash","pzenigame_watergun_splash","sys_water_splash","sys_splash","sys_water","sys_water_drop"];
static mut DMG0: [f32; 8] = [0.0; 8];
static mut BURST: [i32; 8] = [-1; 8];
static mut HIT_AT: [i32; 8] = [-1; 8];
static mut HIT_ATT: [[usize; 4]; 8] = [[0; 4]; 8];
static mut LAST_T: [Option<std::time::Instant>; 8] = [None; 8];
static mut BURST_AIR: [bool; 8] = [false; 8];
static mut HM: [i32; 8] = [-1; 8];
static mut DMGPREV: [f32; 8] = [0.0; 8];

static mut CDMG: f32 = 6.0;
static mut EXPL: [i32; 8] = [-1; 8];
static mut EXPL_Y: [f32; 8] = [0.0; 8];

unsafe fn entry(m: *mut smash::app::BattleObjectModuleAccessor) -> usize {
    (WorkModule::get_int(m, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize) & 7
}

unsafe fn begin_motion(fighter: &mut L2CFighterCommon, ground: &str, air: &str, rate: f32) -> bool {
    let m = ma(fighter);
    let a = StatusModule::situation_kind(m) == *SITUATION_KIND_AIR;
    if a {
        StatusModule::set_situation_kind(m, SituationKind(*SITUATION_KIND_AIR), true);
        KineticModule::change_kinetic(m, *FIGHTER_KINETIC_TYPE_AIR_STOP);
        GroundModule::correct(m, smash::app::GroundCorrectKind(*GROUND_CORRECT_KIND_AIR));
    } else {
        StatusModule::set_situation_kind(m, SituationKind(*SITUATION_KIND_GROUND), true);
        KineticModule::change_kinetic(m, *FIGHTER_KINETIC_TYPE_GROUND_STOP);
        GroundModule::correct(m, smash::app::GroundCorrectKind(*GROUND_CORRECT_KIND_GROUND_CLIFF_STOP));
    }
    MotionModule::change_motion(m, Hash40::new(if a { air } else { ground }), 0.0, rate, false, 0.0, false, false);
    let e = entry(m);
    CNT[e] = 0;
    BURST[e] = -1;
    HIT_AT[e] = -1;
    EXPL[e] = -1;
    DMG0[e] = DamageModule::damage(m, 0);
    a
}

unsafe fn finish(fighter: &mut L2CFighterCommon) {
    let m = ma(fighter);
    HitModule::set_status_all(m, smash::app::HitStatus(*HIT_STATUS_NORMAL), 0);
    DamageModule::reset_no_reaction_mode_status(m);
    AttackModule::clear_all(m);
    if StatusModule::situation_kind(m) == *SITUATION_KIND_AIR {
        fighter.change_status(FIGHTER_STATUS_KIND_FALL.into(), false.into());
    } else {
        fighter.change_status(FIGHTER_STATUS_KIND_WAIT.into(), false.into());
    }
}

macro_rules! hb {
    ($f:expr, $id:expr, $dmg:expr, $ang:expr, $kbg:expr, $bkb:expr, $size:expr, $y:expr, $z:expr, $rehit:expr) => {
        macros::ATTACK($f, $id, 0, Hash40::new("top"), $dmg, $ang, $kbg, 0, $bkb, $size, 0.0, $y, $z, None, None, None, 1.0, 1.0, *ATTACK_SETOFF_KIND_ON, *ATTACK_LR_CHECK_F, false, 0, 0.0, $rehit, false, false, false, false, true, *COLLISION_SITUATION_MASK_GA, *COLLISION_CATEGORY_MASK_ALL, *COLLISION_PART_MASK_ALL, false, Hash40::new("collision_attr_normal"), *ATTACK_SOUND_LEVEL_M, *COLLISION_SOUND_ATTR_PUNCH, *ATTACK_REGION_OBJECT)
    };
}

// ---------- Ivysaur: Seed Bomb (my own numbers; Snake-up-smash style but weaker) ----------

// Smash 13.0.5 registers a spherical shield by passing coincident
// endpoints. A native counter part uses collision kind 2 and group flag 1.
#[repr(C, align(16))]
struct CounterShieldPart {
    from: [f32; 4],
    to: [f32; 4],
    radius: f32,
    padding: u32,
    bone: u64,
    collision_kind: u16,
    reserved: [u8; 14],
}

#[repr(C)]
struct CounterShieldGroup {
    parts: *const CounterShieldPart,
    count: u64,
    flags: u32,
    padding: u32,
}

const _: [(); 0x40] = [(); std::mem::size_of::<CounterShieldPart>()];
const _: [(); 0x18] = [(); std::mem::size_of::<CounterShieldGroup>()];
const _: [(); 0x20] = [(); std::mem::offset_of!(CounterShieldPart, radius)];
const _: [(); 0x28] = [(); std::mem::offset_of!(CounterShieldPart, bone)];
const _: [(); 0x30] = [(); std::mem::offset_of!(CounterShieldPart, collision_kind)];
const _: [(); 0x10] = [(); std::mem::offset_of!(CounterShieldGroup, flags)];
const COUNTER_GROUP: i32 = 1;
const SHIELD_DIRECT_HIT: usize = 0x4c7080;
const SHIELD_INDIRECT_HIT: usize = 0x4c72d0;
static SHIELD_EVENTS_READY: AtomicBool = AtomicBool::new(false);
// Store the aligned ShieldModule pointer with bit 0 set after contact.
static COUNTER_SHIELDS: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];

unsafe fn shield_module(m: *mut smash::app::BattleObjectModuleAccessor) -> *mut u8 {
    *m.cast::<u8>().add(0x100).cast::<*mut u8>()
}

static SQ_COUNTER_POWER: [std::sync::atomic::AtomicU32; 8] =
    [const { std::sync::atomic::AtomicU32::new(0) }; 8];

fn record_sq_shield_hit(module: *mut u8, group: i32, power: f32) {
    if group != COUNTER_GROUP {
        return;
    }
    let address = module as usize;
    for (i, active) in COUNTER_SHIELDS.iter().enumerate() {
        if active.load(Ordering::Relaxed) == address {
            SQ_COUNTER_POWER[i].store(power.to_bits(), Ordering::Relaxed);
            let _ = active.compare_exchange(address, address | 1, Ordering::Relaxed, Ordering::Relaxed);
        }
    }
}

#[skyline::hook(offset = SHIELD_DIRECT_HIT)]
unsafe fn on_shield_direct_hit(
    module: *mut u8,
    attacker: *mut u8,
    collision: *mut u8,
    group: i32,
    power: f32,
    scaled_power: f32,
    life: f32,
    speed: f32,
) {
    original!()(module, attacker, collision, group, power, scaled_power, life, speed);
    record_sq_shield_hit(module, group, power);
}

#[skyline::hook(offset = SHIELD_INDIRECT_HIT)]
unsafe fn on_shield_indirect_hit(
    module: *mut u8,
    attacker: *mut u8,
    collision: *mut u8,
    group: i32,
) {
    original!()(module, attacker, collision, group);
    record_sq_shield_hit(module, group, 0.0);
}

fn install_counter_shield_events() {
    use skyline::hooks::{getRegionAddress, Region};

    let text = unsafe { getRegionAddress(Region::Text) }.cast::<u8>();
    if text.is_null() {
        return;
    }
    // These are the entry instructions in the checked 13.0.5 dump.
    let direct = unsafe { text.add(SHIELD_DIRECT_HIT).cast::<[u32; 4]>().read() };
    let indirect = unsafe { text.add(SHIELD_INDIRECT_HIT).cast::<[u32; 4]>().read() };
    if direct == [0xd10243ff, 0xfd0023e8, 0xf90027f9, 0xa9055ff8]
        && indirect == [0xd10183ff, 0xa90357f6, 0xa9044ff4, 0xa9057bfd]
    {
        skyline::install_hook!(on_shield_direct_hit);
        skyline::install_hook!(on_shield_indirect_hit);
        SHIELD_EVENTS_READY.store(true, Ordering::Relaxed);
    }
}

unsafe fn register_sq_counter(m: *mut smash::app::BattleObjectModuleAccessor) -> bool {
    use skyline::hooks::{getRegionAddress, Region};

    // 13.0.5 fighter setup supplies two adjacent slices: five 0x50-byte
    // live parts and five 0x2d0-byte collision groups. The native register
    // routine appends to the part slice without checking its capacity.
    let module = shield_module(m);
    if module.is_null() {
        return false;
    }
    let text = getRegionAddress(Region::Text) as usize;
    let vtable = *module.cast::<usize>();
    if vtable != text + 0x4f72a90 {
        return false;
    }
    let register_address = *((vtable + 0x58) as *const usize);
    if register_address != text + 0x4c5780
        || *((vtable + 0x200) as *const usize) != text + SHIELD_DIRECT_HIT
        || *((vtable + 0x208) as *const usize) != text + SHIELD_INDIRECT_HIT
        || ShieldModule::get_group_num(m) != 5
    {
        return false;
    }

    let groups = *module.add(0x18).cast::<usize>();
    let parts = *module.add(0x28).cast::<usize>();
    let collision_groups = *module.add(0x50).cast::<usize>();
    if parts == 0
        || collision_groups.checked_sub(parts) != Some(5 * 0x50)
        || groups.checked_sub(collision_groups) != Some(5 * 0x2d0)
    {
        return false;
    }
    let count = ShieldModule::get_part_size(m, COUNTER_GROUP) as i32;
    if count != 0 {
        return count == 1;
    }
    let used = *module.add(0x30).cast::<i32>();
    if !(0..5).contains(&used) {
        return false;
    }

    // v97: radius 10 like Marth's counter, raised so the sphere sits on the ground instead of reaching below it; it still covers his whole body.
    // 1.0.1: the sphere is made once per fighter and kept, so one size serves ground and air.
    // Center 8 and radius 9 cover him from 1 unit under his feet to 17 up (his model stands
    // about 16 tall), which catches attacks from below in the air without reaching past him.
    let (height, radius) = (8.0, 9.0);
    let center = [0.0, height, 0.0, 0.0];
    let part = CounterShieldPart {
        from: center,
        to: center,
        radius,
        padding: 0,
        bone: Hash40::new("top").hash,
        collision_kind: 2,
        reserved: [0; 14],
    };
    let group = CounterShieldGroup {
        parts: &part,
        count: 1,
        flags: 0x01000000,
        padding: 0,
    };
    let register: unsafe extern "C" fn(*mut u8, *const CounterShieldGroup, i32) =
        std::mem::transmute(register_address);
    register(module, &group, COUNTER_GROUP);
    let registered = ShieldModule::get_part_size(m, COUNTER_GROUP) == 1;
    log(&format!("sq native counter part registered={}", registered));
    registered
}

// ---------- Squirtle: Shell Smash ----------
static mut SQ_FAILED_PRESS: [bool; 8] = [false; 8];
static mut SQ_LOGGED_PRESS: [bool; 8] = [false; 8];

static SQ_ML_IDX: AtomicI32 = AtomicI32::new(-2);
static SQ_ML_LOGGED: AtomicBool = AtomicBool::new(false);
// The game stores vanilla Squirtle's chara-db index for the solo Squirtle's fighter entry, so the move list opens
// the Pokemon Trainer page. Point the entry at the solo Squirtle's own db index instead.
unsafe fn fix_move_list_id(e: usize) {
    use skyline::hooks::{getRegionAddress, Region};
    if e > 7 { return; }
    let text = getRegionAddress(Region::Text) as usize;
    let g: extern "C" fn(i32) -> u64 = std::mem::transmute(text + 0x138c9b0);
    let mut solo = SQ_ML_IDX.load(Ordering::Relaxed);
    if solo == -2 {
        solo = -1;
        for ix in 0..512i32 {
            if g(ix) & 0xff_ffff_ffff == 0x11_0548_8555 { solo = ix; break; }
        }
        SQ_ML_IDX.store(solo, Ordering::Relaxed);
        log(&format!("movelist fix loaded: solo squirtle db idx={}", solo));
    }
    if solo < 0 { return; }
    let p1 = *((text + 0x52b94f8) as *const usize);
    if p1 == 0 { return; }
    let mgr = *(p1 as *const usize);
    if mgr == 0 { return; }
    let en = *((mgr + e * 8 + 0x20) as *const usize);
    if en == 0 { return; }
    let k = *((en + 0x5918) as *const u8) as usize;
    if k > 2 { return; }
    let slot = (en + 0x18 + k * 4) as *mut i32;
    if g(*slot) & 0xff_ffff_ffff == 0x12_80f1_c82e {
        *slot = solo;
        if !SQ_ML_LOGGED.swap(true, Ordering::Relaxed) {
            log(&format!("movelist fix loaded: entry {} idx set to {}", e, solo));
        }
    }
}

static DIAG_N: AtomicUsize = AtomicUsize::new(0);
// Temporary diagnostic: the game's "chara id for the move list" per fighter entry, before and after the CSK plugin's hook.
unsafe fn diag_skill_ids() {
    use skyline::hooks::{getRegionAddress, Region};
    let n = DIAG_N.fetch_add(1, Ordering::Relaxed);
    if n != 120 && n != 900 { return; }
    let text = getRegionAddress(Region::Text) as usize;
    let f: extern "C" fn(i32) -> u64 = std::mem::transmute(text + 0x1436660);
    let g: extern "C" fn(i32) -> u64 = std::mem::transmute(text + 0x138c9b0);
    let p1 = *((text + 0x52b94f8) as *const usize);
    let mgr = if p1 != 0 { *(p1 as *const usize) } else { 0 };
    for id in 0..2usize {
        let csk = f(id as i32);
        let mut s = format!("movelist diag loaded: n={} entry {} csk=0x{:x}", n, id, csk);
        if mgr != 0 {
            let e = *((mgr + id * 8 + 0x20) as *const usize);
            if e != 0 {
                let k = *((e + 0x5918) as *const u8);
                s += &format!(" k={}", k);
                for j in 0..3usize {
                    let ix = *((e + 0x18 + j * 4) as *const i32);
                    let h = g(ix);
                    s += &format!(" [{}] idx={} hash=0x{:x}", j, ix, h);
                }
            }
        }
        log(&s);
    }
}

extern "C" fn sq_line(fighter: &mut L2CFighterCommon) {
    unsafe {
        let boma = fighter.module_accessor;
        let idx = entry(boma);
        if StatusModule::situation_kind(boma) == *SITUATION_KIND_GROUND {
            SQ_AIR_USED[idx] = false;
            SQ_AIR_ACTIVE[idx] = false;
        }
        // 1.0.1: being hit gives the air version back, like recovery moves in the base game.
        if is_launched(StatusModule::status_kind(boma)) {
            SQ_AIR_USED[idx] = false;
        }
    }

    unsafe {
        let m = ma(fighter);
        if !is_solo(m) {
            return;
        }
        perf::frame(entry(m), StatusModule::status_kind(m) == *FIGHTER_STATUS_KIND_SPECIAL_LW);
        fix_move_list_id(entry(m));
        let e = entry(m);
        if SQ_GEN_NOW[e] {
            SQ_GEN_NOW[e] = false;
            let my_id=(*m).battle_object_id;
            for _ in 0..8 { ArticleModule::generate_article(m,SQ_ARTICLE,false,-1); }
            let live=(0..128).filter(|&q| SQ_FRAGMENTS[q].object!=0 && SQ_FRAGMENTS[q].owner==my_id).count();
            log(&format!("v80 gen in line: status=0x{:x} live={} active={}", StatusModule::status_kind(m), live, ArticleModule::get_active_num(m,SQ_ARTICLE)));
        }
        let cmd_requested = ControlModule::get_command_flag_cat(m, 0)
            & *FIGHTER_PAD_CMD_CAT1_FLAG_SPECIAL_LW != 0;
        // v85: like side/up B, Down+B pressed during a ground attack and held comes out as soon as the attack's lag ends.
        let st = StatusModule::status_kind(m);
        let b_held = ControlModule::check_button_on(m, *CONTROL_PAD_BUTTON_SPECIAL);
        let sy = ControlModule::get_stick_y(m);
        if !b_held {
            SQ_ATK_HOLD[e] = false;
        } else if is_ground_attack_status(st) && (cmd_requested || (ControlModule::check_button_trigger(m, *CONTROL_PAD_BUTTON_SPECIAL) && sy < -0.5)) {
            SQ_ATK_HOLD[e] = true;
        }
        // v87: an aerial is interruptible (FAF) well before its animation/status ends; start then, like other specials.
        // 1.0.1: once hitstun ends he can act out of a launch, before the tumble animation starts.
        let startable = can_start(st)
            || (st == *FIGHTER_STATUS_KIND_ATTACK_AIR && CancelModule::is_enable_cancel(m))
            || (is_launched(st) && WorkModule::is_flag(m, *FIGHTER_STATUS_DAMAGE_FLAG_END_REACTION));
        let held_request = SQ_ATK_HOLD[e] && b_held && sy < -0.5 && startable;
        let requested = cmd_requested || held_request;
        if held_request { SQ_ATK_HOLD[e] = false; }
        if !requested {
            SQ_FAILED_PRESS[e] = false;
            SQ_LOGGED_PRESS[e] = false;
            return;
        }
        if !startable {
            if !SQ_LOGGED_PRESS[e] {
                SQ_LOGGED_PRESS[e] = true;
                log(&format!("v69 sq down-B press IGNORED: status=0x{:x} motion=0x{:x} frame={:.1} air={}", StatusModule::status_kind(m), MotionModule::motion_kind(m), MotionModule::frame(m), StatusModule::situation_kind(m) == *SITUATION_KIND_AIR));
            }
            return;
        }
        if SQ_FAILED_PRESS[e] {
            return;
        }
        if !SHIELD_EVENTS_READY.load(Ordering::Relaxed) || !register_sq_counter(m) {
            SQ_FAILED_PRESS[e] = true;
            log("v19 sq counter unavailable before status entry");
            return;
        }
        fighter.change_status(FIGHTER_STATUS_KIND_SPECIAL_LW.into(), false.into());
    }
}
extern "C" fn sq_pre(fighter: &mut L2CFighterCommon) -> L2CValue {
    unsafe {
        if !is_solo(ma(fighter)) {
            return original_status(Pre, fighter, *FIGHTER_STATUS_KIND_SPECIAL_LW)(fighter);
        }
        solo_pre(fighter)
    }
}
const SQ_TUCK_MOTION: &str = "codex_shell_tuck";
const SQ_RECOVERY_MOTION: &str = "codex_shell_recover";
const SQ_TUCK_FRAME: f32 = 5.0;
const SQ_RECOVERY_FRAME: f32 = 10.0;

unsafe fn shell_smash_audio(m: *mut smash::app::BattleObjectModuleAccessor, cue: &str, stock: &str) -> u64 {
    let handle = SoundModule::play_se(m, Hash40::new(cue), true, false, false, false, smash::app::enSEType(0));
    if handle == u32::MAX as u64 {
        let control = SoundModule::play_se(m, Hash40::new(stock), true, false, false, false, smash::app::enSEType(0));
        log(&format!("v35 sound cue={cue} handle={handle} stock={stock} stock_handle={control}"));
    }
    handle
}

unsafe fn play_sq_recovery(m: *mut smash::app::BattleObjectModuleAccessor) {
    let before = MotionModule::motion_kind(m);
    if before != Hash40::new(SQ_TUCK_MOTION).hash {
        log(&format!("v35 sq recovery skipped motion=0x{:x} frame={:.2}", before, MotionModule::frame(m)));
        return;
    }
    let air = StatusModule::situation_kind(m) == *SITUATION_KIND_AIR;
    let air_resource = MotionModule::is_anim_resource(m, Hash40::new("codex_shell_recover_air"));
    let selected = if air && air_resource { "codex_shell_recover_air" } else { SQ_RECOVERY_MOTION };
    MotionModule::change_motion(m, Hash40::new(selected), 0.0, 1.0, false, 0.0, false, false);
    log(&format!("v35 sq recovery started air={} air_resource={} selected={} kind=0x{:x} frame={:.2}", air, air_resource, selected, MotionModule::motion_kind(m), MotionModule::frame(m)));
}

unsafe fn log_sq_animation_resources(m: *mut smash::app::BattleObjectModuleAccessor) {
    let mut address = 0usize;
    let found = skyline::nn::ro::LookupSymbol(
        &mut address, b"arcrop_get_decompressed_size\0".as_ptr().cast(),
    ) == 0;
    if !found || address == 0 {
        log("v21 sq ARCropolis resource API unavailable");
        return;
    }
    let get_size: unsafe extern "C" fn(Hash40, &mut usize) -> bool = std::mem::transmute(address);
    let base = "fighter/pzenigame/motion/body/c00";
    for file in ["motion_list.bin", "codex_shell_tuck.nuanmb", "codex_shell_recover.nuanmb"] {
        let path = format!("{base}/{file}");
        let mut size = 0;
        let present = get_size(Hash40::new(&path), &mut size);
        log(&format!("v21 sq {file} registered={present} size={size}"));
    }
}

extern "C" fn sq_main(fighter: &mut L2CFighterCommon) -> L2CValue {
    unsafe {
        if !is_solo(ma(fighter)) {
            return original_status(Main, fighter, *FIGHTER_STATUS_KIND_SPECIAL_LW)(fighter);
        }
        if !SHIELD_EVENTS_READY.load(Ordering::Relaxed)
            || ShieldModule::get_part_size(ma(fighter), COUNTER_GROUP) != 1
        {
            return original_status(Main, fighter, *FIGHTER_STATUS_KIND_SPECIAL_LW)(fighter);
        }
        let m = ma(fighter);
        static AUDIO_PATHS_LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if VERBOSE.load(Ordering::Relaxed) && !AUDIO_PATHS_LOGGED.swap(true, Ordering::Relaxed) {
            for path in [
                "sound/param/soundlabelinfo.sli",
                "sound/bank/fighter/se_pzenigame.nus3bank",
                "sound/bank/fighter/se_pzenigame_c00.nus3bank",
                "sound/bank/fighter/se_pzenigame.nus3audio",
                "sound/bank/fighter/se_pzenigame_c00.nus3audio",
                "sound/bank/fighter/se_pzenigame.tonelabel",
                "sound/bank/fighter/se_pzenigame_c00.tonelabel",
            ] {
                match std::fs::read(format!("mods:/{path}")) {
                    Ok(bytes) => {
                        let fingerprint = bytes.iter().fold(0x811c9dc5u32, |hash, byte| (hash ^ *byte as u32).wrapping_mul(0x01000193));
                        log(&format!("v35 mods-view {path} size={} fnv={fingerprint:08x}", bytes.len()));
                    }
                    Err(err) => log(&format!("v35 mods-view {path} unavailable {err}")),
                }
            }
        }
        let tuck = MotionModule::is_anim_resource(m, Hash40::new(SQ_TUCK_MOTION));
        let recovery = MotionModule::is_anim_resource(m, Hash40::new(SQ_RECOVERY_MOTION));
        let air_recovery = MotionModule::is_anim_resource(m, Hash40::new("codex_shell_recover_air"));
        log(&format!("v35 sq resources color={} tuck={} ground_recovery={} air_recovery={}", WorkModule::get_int(m, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR), tuck, recovery, air_recovery));
        if tuck && recovery {
            begin_motion(fighter, SQ_TUCK_MOTION, SQ_TUCK_MOTION, 1.0);
            log("v21 sq tuck motion loaded");
        } else {
            begin_motion(fighter, "squat_wait", "fall", 1.0);
            let color = WorkModule::get_int(m, *FIGHTER_INSTANCE_WORK_ID_INT_COLOR);
            log(&format!("v21 sq custom motions unavailable color={color} tuck={tuck} recovery={recovery}"));
            log_sq_animation_resources(m);
        }
        fighter.sub_shift_status_main(L2CValue::Ptr(sq_loop as *const () as _))
    }
}
unsafe extern "C" fn sq_loop(fighter: &mut L2CFighterCommon) -> L2CValue {
    let m = ma(fighter);
    let e = entry(m);
    CNT[e] += 1;
    let n = CNT[e];
    let _prof = Prof(std::time::Instant::now(), n);
    let air = StatusModule::situation_kind(m) == *SITUATION_KIND_AIR;
    // v89: a move started in the air keeps reporting AIR after touching down (air-stop kinetics), so also treat ground contact as grounded for drift/water/smoke.
    let grounded = !air || GroundModule::is_touch(m, *GROUND_TOUCH_FLAG_DOWN as u32);
    {
        let now = std::time::Instant::now();
        if let Some(t) = LAST_T[e] {
            let ms = now.duration_since(t).as_millis();
            if ms > 40 { log(&format!("v39 sq loop gap {}ms at n={} (hitlag/pause)", ms, n)); }
        }
        LAST_T[e] = Some(now);
    }
    if n == 1 {
        // v84: status work left over from the previous status (e.g. run-brake flag 0x2100000E) stops fragment articles from starting; start clean like a standing Down+B.
        for id in 0..0x40i32 { WorkModule::off_flag(m, 0x21000000 + id); }
        for id in 0..0x22i32 { WorkModule::set_int(m, 0, 0x11000000 + id); }
    }
    if n == 1 {
        let c = SQ_MOVES.fetch_add(1, Ordering::Relaxed);
        SQ_CFG.store(0, Ordering::Relaxed);
        if VERBOSE.load(Ordering::Relaxed) { LOG_MUTE.store(true, Ordering::Relaxed); }
        LAST_T[e] = None;
        SQ_AIR_ACTIVE[e] = air && !SQ_AIR_USED[e];
        SQ_AIR_RELEASED[e] = false;
        let tuck_sound = shell_smash_audio(m, "se_pzenigame_codex_shell_tuck", "se_pzenigame_hide_shell");
        log(&format!("v35 sq tuck SFX handle={tuck_sound}"));
        if SQ_AIR_ACTIVE[e] {
            SQ_AIR_USED[e] = true;
            KineticModule::clear_speed_all(m);
        } else if air {
            KineticModule::change_kinetic(m, *FIGHTER_KINETIC_TYPE_FALL);
        }
    }
    if air && SQ_AIR_ACTIVE[e] && !SQ_AIR_RELEASED[e] && BURST[e] < 0 {
        if n < SQ_STALL_FRAMES {
            KineticModule::clear_speed_all(m);
            KineticModule::unable_energy(m, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
        } else if n == SQ_STALL_FRAMES {
            KineticModule::change_kinetic(m, *FIGHTER_KINETIC_TYPE_FALL);
            KineticModule::enable_energy(m, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
        }
    }

    // v9: hold B = stay countered, release = burst; tap = counter only (no projectile).
    if n == 1 {
        HM[e] = -1;
        SQ_SPAWNED[e] = false; SQ_TO_SPAWN[e] = 0;
        SQ_SHARED_STARTED[e] = false;
        SQ_COUNTER_POWER[e].store(0, Ordering::Relaxed);
    }
    let held = ControlModule::check_button_on(m, *CONTROL_PAD_BUTTON_SPECIAL);
    let shield_hit = COUNTER_SHIELDS[e].load(Ordering::Relaxed) & 1 != 0;
    if n == 8 {
        COUNTER_SHIELDS[e].store(shield_module(m) as usize, Ordering::Relaxed);
        shield_dump(m, "squirtle n2 BEFORE shield ON");
        shield!(fighter, *MA_MSC_CMD_SHIELD_ON, *COLLISION_KIND_SHIELD, 0, 1);
        shield_dump(m, "squirtle n2 AFTER shield ON");
    }
    // v38: vanilla-style counter highlight while the counter is armed.
    if BURST[e] < 0 && n >= 8 {
        if (n / 3) % 2 == 0 { macros::FLASH(fighter, 1.0, 1.0, 1.0, 0.6); }
        else { macros::FLASH(fighter, 0.5, 0.7, 1.0, 0.35); }
    }
    // v56: slow shell spin + slow ground drift while charging.
    // v98: once the counter has caught a hit, he stays frozen in place with the attacker: no drifting and no shell wobble.
    if BURST[e] < 0 && n >= 8 && HM[e] != 1 && HIT_AT[e] < 0 && !shield_hit {
        if n == 8 { SQ_VX[e] = 0.0; }
        if grounded {
            let sx = ControlModule::get_stick_x(m);
            let spd = { let v = WorkModule::get_param_float(m, Hash40::new("air_speed_x_stable").hash, 0); if v > 0.0 { v } else { 1.0 } };
            let amul = WorkModule::get_param_float(m, Hash40::new("air_accel_x_mul").hash, 0);
            let aadd = WorkModule::get_param_float(m, Hash40::new("air_accel_x_add").hash, 0);
            let brake = WorkModule::get_param_float(m, Hash40::new("air_brake_x").hash, 0);
            let (target, acc) = if sx.abs() > 0.2 {
                (sx * spd, (aadd + amul * sx.abs()).max(0.01))
            } else { (0.0, brake.max(0.005)) };
            if n == 8 { log(&format!("v59 ground drift spd={spd} accel_mul={amul} accel_add={aadd} brake={brake}")); }
            let v = SQ_VX[e];
            SQ_VX[e] = if (target - v).abs() <= acc { target } else { v + acc * (target - v).signum() };
            let dx = SQ_VX[e];
            // v90: when the move began in the air the game still moves Squirtle at air speed after landing, so only add our ground drift for true ground starts (otherwise it doubles).
            if !air && dx.abs() > 0.001 {
                let ox = PostureModule::pos_x(m) + dx.signum() * 6.0 + dx;
                let origin = smash::phx::Vector2f { x: ox, y: PostureModule::pos_y(m) + 3.0 };
                let delta = smash::phx::Vector2f { x: 0.0, y: -8.0 };
                if GroundModule::ray_check(m, &origin, &delta, true) != 0 {
                    PostureModule::add_pos(m, &Vector3f { x: dx, y: 0.0, z: 0.0 });
                } else { SQ_VX[e] = 0.0; }
            }
            // subtle water film under the shell while it slides (world-space, trailing behind)
            // v88: also count real kinetic speed so a charge started in the air still splashes after landing.
            let kin_x = KineticModule::get_sum_speed_x(m, *KINETIC_ENERGY_RESERVE_ATTRIBUTE_ALL);
            let fx_v = if SQ_VX[e].abs() >= kin_x.abs() { SQ_VX[e] } else { kin_x };
            if fx_v.abs() > 0.3 && n % 12 == 0 {
                let wp = smash::phx::Vector3f{ x: PostureModule::pos_x(m) - fx_v.signum() * 2.0, y: PostureModule::pos_y(m) + 0.5, z: PostureModule::pos_z(m) };
                let wh = EffectModule::req(m, Hash40::new("sys_splash"), &wp, &smash::phx::Vector3f{x:0.0,y:0.0,z:0.0}, 0.4, 0, -1, false, 0);
                if wh != 0 { EffectModule::set_rgb(m, wh as u32, 0.1, 0.45, 1.0); EffectModule::set_alpha(m, wh as u32, 0.8); }
                if n % 40 == 0 { log(&format!("v60 water splash handle={wh} vx={}", SQ_VX[e])); }
            }
        }
        if (n - 8) % 112 == 0 {
            let rh = SoundModule::play_se(m, Hash40::new("se_pzenigame_codex_shell_rumble"), true, false, false, false, smash::app::enSEType(0));
            if n == 8 { log(&format!("v57 rumble handle={rh}")); }
        }
    }
    if MotionModule::motion_kind(m) == Hash40::new(SQ_TUCK_MOTION).hash
        && MotionModule::frame(m) >= 121.0
    {
        MotionModule::set_frame(m, 9.0, true);
        MotionModule::set_rate(m, 1.0);
    }
    if n == 6 { shield_dump(m, "squirtle n6"); }
    if BURST[e] < 0 && HM[e] != 1 {
        // Long-Stem Strike uses a broad launch puff; layer that with denser,
        // faster steam as Squirtle holds the shell charge.
        if n == 2 && !air {
            EffectModule::req_follow(
                m, Hash40::new("sys_v_smoke_b"), Hash40::new("top"),
                &smash::phx::Vector3f{x:0.0,y:0.0,z:0.0},
                &smash::phx::Vector3f{x:0.0,y:0.0,z:0.0},
                1.0,false,0,0,0,0,0,false,false
            );
        }
        if n >= 14 && held && n % 6 == 2 {
            let intensity = (0.85+(n.min(100) as f32)*0.005).min(1.35);
            EffectModule::req_follow(
                m, Hash40::new("sys_steam"), Hash40::new("top"),
                &smash::phx::Vector3f{x:0.0,y:2.7,z:0.0},
                &smash::phx::Vector3f{x:0.0,y:0.0,z:0.0},
                intensity,true,0,0,0,0,0,false,false
            );
        }
        if n >= 14 && held && grounded && n % 16 == 6 {
            EffectModule::req_follow(
                m, Hash40::new("sys_v_smoke_b"), Hash40::new("top"),
                &smash::phx::Vector3f{x:0.0,y:0.1,z:0.0},
                &smash::phx::Vector3f{x:0.0,y:0.0,z:0.0},
                0.72+(n.min(100) as f32)*0.004,false,0,0,0,0,0,false,false
            );
        }
        if n == 4 || (n >= 24 && n % 20 == 4) {
            ControlModule::set_rumble(m, Hash40::new("rbkind_smashhold1"), 0, true, *BATTLE_OBJECT_ID_INVALID as u32);
        }
    }

    // v36: visible charge build-up. Shell joint pulses and shakes, growing with hold time; extra swell on release.
    if BURST[e] < 0 && held && n >= 8 && HIT_AT[e] < 0 && !shield_hit {
        let t = (n as f32 - 8.0).min(90.0) / 90.0;
        let rate = 0.35 + 0.55 * t;
        let ph = (n as f32) * rate;
        let amp = 0.05 + 0.25 * t;
        let sc = 1.0 + amp * (0.5 + 0.5 * ph.sin());
        let wob = 1.0 + 0.03 * t * (ph * 3.1).sin();
        ModelModule::set_joint_scale(m, Hash40::new("Shell"), &smash::phx::Vector3f::new(sc * wob, sc, sc * wob));
    } else if BURST[e] < 0 && n >= 8 && (HIT_AT[e] >= 0 || shield_hit) {
        // v98: frozen by the counter: the shell stays exactly as it was.
    } else if BURST[e] >= 0 && (n - BURST[e]) < SQ_INFLATE + 3 + 8 {
        // v44: no inflate. Full size at the burst, hold through the hitbox frames, then deflate.
        let k = (n - BURST[e]) as f32;
        let hold = (SQ_INFLATE + 3) as f32;
        let sc = if k <= hold { SQ_SHELL_PEAK } else {
            let t = ((k - hold) / 8.0).min(1.0);
            1.0 + (SQ_SHELL_PEAK - 1.0) * (1.0 - t)
        };
        ModelModule::set_joint_scale(m, Hash40::new("Shell"), &smash::phx::Vector3f::new(sc, sc, sc));
    } else {
        ModelModule::set_joint_scale(m, Hash40::new("Shell"), &smash::phx::Vector3f::new(1.0, 1.0, 1.0));
    }
    if BURST[e] < 0 && (n == 9 || n == 40 || n == 80) { shield_dump(m, &format!("v50 n={}", n)); }
    if BURST[e] < 0 && air && !shield_hit && n >= 3 {
        WorkModule::enable_transition_term_group(m, *FIGHTER_STATUS_TRANSITION_GROUP_CHK_AIR_ATTACK);
        if fighter.sub_transition_group_check_air_attack().get_bool() {
            COUNTER_SHIELDS[e].store(0, Ordering::Relaxed);
            shield!(fighter, *MA_MSC_CMD_SHIELD_OFF, *COLLISION_KIND_SHIELD, 0, 1);
            EffectModule::kill_kind(m, Hash40::new("sys_steam"), false, false);
            KineticModule::enable_energy(m, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
            return 0.into();
        }
    }
    if BURST[e] < 0 {
        if HIT_AT[e] >= 0 || (shield_hit && n >= 8) {
            if HIT_AT[e] < 0 {
                HIT_AT[e] = n;
                // v42: counter-triggered signifier, same stock effect and body flash Chrom's counter uses.
                macros::EFFECT(fighter, Hash40::new("sys_counter_flash"), Hash40::new("top"), 0.0, 7.0, -1.0, 0.0, 0.0, 0.0, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, false);
                macros::EFFECT_OFF_KIND(fighter, Hash40::new("sys_guard_mark"), true, true);
                shell_smash_audio(m, "se_pzenigame_codex_counter_hit", "se_common_justshield");
                // v42: the engine freezes the attacker (confirmed: real_frame=20, is_stop=true) but ignores the
                // same call on the countering fighter, so Squirtle's own side of the freeze is held below.
                let mut frozen = 0;
                HIT_ATT[e] = [0; 4];
                let num = smash::app::Fighter::get_fighter_entry_count();
                for i in 0..num {
                    let opp = smash::app::sv_battle_object::module_accessor(smash::app::Fighter::get_id_from_entry_id(i));
                    if opp.is_null() || opp == m { continue; }
                    if AttackModule::is_infliction_status(opp, *COLLISION_KIND_MASK_SHIELD as i32)
                        || AttackModule::is_infliction(opp, *COLLISION_KIND_MASK_SHIELD as i32) {
                        StopModule::set_hit_stop_frame_fix(opp, SQ_COUNTER_HITLAG);
                        if frozen < 4 { HIT_ATT[e][frozen] = opp as usize; }
                        frozen += 1;
                    }
                }
                log(&format!("v42 counter hit n={} froze {} attacker(s) for {}f, holding self", n, frozen, SQ_COUNTER_HITLAG));
            }
            if n - HIT_AT[e] < SQ_COUNTER_HITLAG {
                // v48: keep the attacker frozen for the whole counter hitlag; re-apply if the engine dropped it
                let rem = SQ_COUNTER_HITLAG - (n - HIT_AT[e]);
                for a in 0..4 {
                    let p = HIT_ATT[e][a] as *mut smash::app::BattleObjectModuleAccessor;
                    if p.is_null() { continue; }
                    let stopped = StopModule::is_stop(p);
                    if n - HIT_AT[e] <= 5 { log(&format!("v48 attacker {} hold f={} is_stop={} rem={}", a, n - HIT_AT[e], stopped, rem)); }
                    if !stopped { StopModule::set_hit_stop_frame_fix(p, rem); }
                }
                MotionModule::set_rate(m, 0.0);
                KineticModule::clear_speed_all(m);
                macros::FLASH(fighter, 1.0, 1.0, 1.0, 0.75);
                return 0.into();
            }
            MotionModule::set_rate(m, 1.0);
            BURST[e] = n;
        } else if n >= 3 && ControlModule::check_button_trigger(m, *CONTROL_PAD_BUTTON_GUARD) {
            COUNTER_SHIELDS[e].store(0, Ordering::Relaxed);
            shield!(fighter, *MA_MSC_CMD_SHIELD_OFF, *COLLISION_KIND_SHIELD, 0, 1);
            EffectModule::kill_kind(m, Hash40::new("sys_steam"), false, false);
            KineticModule::enable_energy(m, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
            fighter.change_status(
                if air { (*FIGHTER_STATUS_KIND_ESCAPE_AIR).into() }
                else { (*FIGHTER_STATUS_KIND_GUARD_ON).into() },
                false.into()
            );
            return 0.into();
        } else if n >= 100 || (n >= 13 && !held) {
            BURST[e] = n;
        }
        if BURST[e] >= 0 {
            BURST_AIR[e] = air;
            play_sq_recovery(m);
            macros::COL_NORMAL(fighter);
            ControlModule::set_rumble(m, Hash40::new("rbkind_erase"), 0, false, *BATTLE_OBJECT_ID_INVALID as u32);
            COUNTER_SHIELDS[e].store(0, Ordering::Relaxed);
            shield!(fighter, *MA_MSC_CMD_SHIELD_OFF, *COLLISION_KIND_SHIELD, 0, 1);
            HitModule::set_whole(m, smash::app::HitStatus(*HIT_STATUS_INVINCIBLE), 0);
        }
    } else {
        // v91: drop the last 10 frames of the recovery's invincibility (anim frames left <= 10 -> vulnerable).
        let frames_left = MotionModule::end_frame(m) - MotionModule::frame(m);
        if frames_left <= 10.0 {
            HitModule::set_whole(m, smash::app::HitStatus(*HIT_STATUS_NORMAL), 0);
        } else {
            HitModule::set_whole(m, smash::app::HitStatus(*HIT_STATUS_INVINCIBLE), 0);
        }
    }
    if BURST[e] >= 0 {
        let k = n - BURST[e];
        if k == 2 || k == 4 || k == 8 || k == 14 || k == 20 || k == 30 {
            let num = smash::app::Fighter::get_fighter_entry_count();
            for i in 0..num {
                let opp = smash::app::sv_battle_object::module_accessor(smash::app::Fighter::get_id_from_entry_id(i));
                if opp.is_null() || opp == m { continue; }
                log(&format!("v52 opp k={} status=0x{:x} is_stop={} dmg={:.1} dx={:.1} dy={:.1} self_air={}", k, StatusModule::status_kind(opp) as u32, StopModule::is_stop(opp), DamageModule::damage(opp, 0), PostureModule::pos_x(opp) - PostureModule::pos_x(m), PostureModule::pos_y(opp) - PostureModule::pos_y(m), air));
            }
        }
        if k >= SQ_INFLATE && !SQ_SPAWNED[e] {
            // Pop the shell outward on the same beat the burst hitbox and shards appear.
            if air && SQ_AIR_ACTIVE[e] && !SQ_AIR_RELEASED[e] {
                SQ_AIR_RELEASED[e] = true;
            KineticModule::enable_energy(m, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
                KineticModule::change_kinetic(m, *FIGHTER_KINETIC_TYPE_FALL);
                let vy = KineticModule::get_sum_speed_y(m, *KINETIC_ENERGY_RESERVE_ATTRIBUTE_ALL);
                if vy < SQ_RELEASE_SPEED {
                    KineticModule::add_speed(m, &smash::phx::Vector3f {
                        x: 0.0, y: SQ_RELEASE_SPEED - vy, z: 0.0
                    });
                }
            }

            SQ_SPAWNED[e]=true;
            let mut lt = std::time::Instant::now();
            let burst_sound = shell_smash_audio(m, "se_pzenigame_codex_shell_crack", "se_pzenigame_special_S02");
            log(&format!("v35 sq burst SFX handle={burst_sound} k={k}"));
            lap(&mut lt, "burst_sfx");
            DamageModule::add_damage(m, 3.0, 0);

            let incoming = f32::from_bits(SQ_COUNTER_POWER[e].load(Ordering::Relaxed));
            let explosion_damage = if incoming.is_finite() {
                (incoming * SQ_COUNTER_MULT).max(6.0)
            } else { 6.0 };
            {
            skyline::println!("SQ explosion: incoming={} direct={}", incoming, explosion_damage);
            EffectModule::kill_kind(m, Hash40::new("sys_steam"), false, false);
            EffectModule::kill_kind(m, Hash40::new("sys_v_smoke_b"), false, false);
            }

            lap(&mut lt, "burst_pre_attack");
            SQ_COMBO_BURST[e] = HIT_AT[e] < 0 && !(incoming.is_finite() && incoming > 0.0);
            let (kbg, fkb, bkb) = if SQ_COMBO_BURST[e] { (SQ_COMBO_KBG, SQ_COMBO_FKB, SQ_COMBO_BKB) } else { (65, 0, 35) };
            {
            smash_script::macros::ATTACK(
                fighter, 0, 0, Hash40::new("top"),
                explosion_damage, 45, kbg, fkb, bkb, SQ_BURST_RADIUS,
                0.0, 4.0, 0.0,
                None, None, None,
                1.0, 1.0,
                *ATTACK_SETOFF_KIND_OFF,
                *ATTACK_LR_CHECK_POS,
                false, 0, 0.0, 0,
                false, false, false, false, true,
                *COLLISION_SITUATION_MASK_GA,
                *COLLISION_CATEGORY_MASK_ALL,
                *COLLISION_PART_MASK_ALL,
                false, Hash40::new("collision_attr_cutup"),
                *ATTACK_SOUND_LEVEL_L,
                *COLLISION_SOUND_ATTR_CUTUP,
                *ATTACK_REGION_BODY
            );
            }

            lap(&mut lt, "burst_attack_macro");
            log(&format!("v41 sq burst hitbox created k={} dmg={:.1} air={} attack_active={}", k, explosion_damage, air, AttackModule::is_attack(m, 0, false)));
            SQ_NEXT_SHARD[e]=0;
            let mut rets=String::new();
            let my_id=(*m).battle_object_id;
            let live=(0..128).filter(|&q| SQ_FRAGMENTS[q].object!=0 && SQ_FRAGMENTS[q].owner==my_id).count() as u64;
            let before=ArticleModule::get_active_num(m,SQ_ARTICLE);
            SQ_REGEN[e]=true;
            for _ in 0..8 {
                let r=ArticleModule::generate_article(m,SQ_ARTICLE,false,-1);
                rets.push_str(&format!("{:x},", r));
            }
            if VERBOSE.load(Ordering::Relaxed) {
                let mut fl=String::new(); let mut it=String::new();
                for id in 0..=0x99u32 { if WorkModule::is_flag(m,0x20000000+id as i32) { fl.push_str(&format!("{:x},",id)); } let v=WorkModule::get_int(m,0x10000000+id as i32); if v!=0 { it.push_str(&format!("{:x}={},",id,v)); } }
                let mut sf=String::new(); let mut si=String::new();
                for id in 0..0x40i32 { if WorkModule::is_flag(m,0x21000000+id) { sf.push_str(&format!("{:x},",id)); } let v=WorkModule::get_int(m,0x11000000+id); if v!=0 { si.push_str(&format!("{:x}={},",id,v)); } }
                log(&format!("v83 prev=0x{:x} stflags={} stints={}", StatusModule::prev_status_kind(m,0), sf, si));
                log(&format!("v82 prev=0x{:x} flags={} ints={} kin=0x{:x} correct={} touch_down={}", StatusModule::prev_status_kind(m,0), fl, it, KineticModule::get_kinetic_type(m), GroundModule::get_correct(m) as i32, GroundModule::is_touch(m, *GROUND_TOUCH_FLAG_DOWN as u32)));
            }
            log(&format!("v76 gen ctx prev_status=0x{:x} is_stop={} changing={} generatable={} speed_x={:.2} sit={}", StatusModule::prev_status_kind(m,0), StopModule::is_stop(m), StatusModule::is_changing(m), ArticleModule::is_generatable(m,SQ_ARTICLE), KineticModule::get_sum_speed_x(m,*KINETIC_ENERGY_RESERVE_ATTRIBUTE_ALL), StatusModule::situation_kind(m)));
            log(&format!("v74 gen rets={} active_before={} active_after={} pos=({:.1},{:.1}) air={} status=0x{:x}", rets, before, ArticleModule::get_active_num(m,SQ_ARTICLE), PostureModule::pos_x(m), PostureModule::pos_y(m), air, StatusModule::status_kind(m)));
        }
        if k == SQ_INFLATE + 1 && SQ_REGEN[e] {
            SQ_REGEN[e]=false;
            let my_id=(*m).battle_object_id;
            let live=(0..128).filter(|&q| SQ_FRAGMENTS[q].object!=0 && SQ_FRAGMENTS[q].owner==my_id).count();
            if live==0 {
                // v81: normal generate left the articles unstarted; try generate_article_enable once and see if it starts.
                let cnt=|| (0..128).filter(|&q| SQ_FRAGMENTS[q].object!=0 && SQ_FRAGMENTS[q].owner==my_id).count();
                let r=ArticleModule::generate_article_enable(m,SQ_ARTICLE,false,-1);
                let l=cnt();
                log(&format!("v81 generate_article_enable ret={} live={} active={}", r, l, ArticleModule::get_active_num(m,SQ_ARTICLE)));
                if l>0 {
                    for _ in 0..7 { ArticleModule::generate_article_enable(m,SQ_ARTICLE,false,-1); }
                    log(&format!("v81 enable path live={}", cnt()));
                }
            } else { log(&format!("v78 fragments started on their own live={}", live)); }
        }
        if k >= SQ_INFLATE && k <= SQ_INFLATE + 3 {
            log(&format!("v41 sq burst hitbox k={} attack_active={} hit_something={} hit_shield={}", k, AttackModule::is_attack(m, 0, false), AttackModule::is_infliction_status(m, *COLLISION_KIND_MASK_HIT as i32), AttackModule::is_infliction_status(m, *COLLISION_KIND_MASK_SHIELD as i32)));
        }
        // v95: the blast landed point blank: hold the fragments through its freeze, then send one after each victim.
        if k == SQ_INFLATE + 2 && SQ_COMBO_BURST[e]
            && AttackModule::is_infliction_status(m, *COLLISION_KIND_MASK_HIT as i32)
        {
            let damage = (f32::from_bits(SQ_COUNTER_POWER[e].load(Ordering::Relaxed)) * SQ_COUNTER_MULT).max(6.0);
            if start_fragment_combo(m, (damage * 0.65 + 6.0) as i32 - 2) {
                SQ_SHARED_STARTED[e] = true;
            }
        }
        if k >= SQ_INFLATE + 3 && k < SQ_INFLATE + 9 {
            // v60: shorter burst hitbox: shrinks 12->8 over 6 frames, then removed (fragment hitboxes stay).
            let kk = (k - SQ_INFLATE - 3) as f32;
            let t = (kk / 6.0).min(1.0);
            AttackModule::set_size(m, 0, SQ_BURST_RADIUS_END + (SQ_BURST_RADIUS - SQ_BURST_RADIUS_END) * (1.0 - t));
        }
        if k == SQ_INFLATE + 9 {
            AttackModule::clear(m, 0, false);
            log(&format!("v60 burst hitbox 0 removed k={}", k));
        }
        if k > SQ_INFLATE && SQ_TO_SPAWN[e] > 0 {
            let nsp = SQ_TO_SPAWN[e].min(2);
            for _ in 0..nsp { ArticleModule::generate_article(m,SQ_ARTICLE,false,-1); }
            SQ_TO_SPAWN[e] -= nsp;
        }
        let mut lt2 = std::time::Instant::now();
        if k >= SQ_INFLATE && k < SQ_INFLATE + 34 { sq_big_frags(m, k - SQ_INFLATE); lap(&mut lt2, &format!("big_frags k={}", k)); }
        else if k >= SQ_INFLATE + 34 { for i in 0..7 { let h = SQ_BIG[e][i]; if h != 0 { if EffectModule::is_exist_effect(m, h) { EffectModule::kill(m, h, false, true); } SQ_BIG[e][i] = 0; } } }
        if k >= 5 && !SQ_SHARED_STARTED[e] { SQ_SHARED_STARTED[e]=true;
            for j in 0..128 {
                let f=SQ_FRAGMENTS[j];
                if f.object==0 || f.independent { continue; }
                let owner=smash::app::sv_battle_object::module_accessor(f.owner);
                if owner!=m { continue; }
                let i=f.index;
                let (_,_,ang)=SQ_DIRS[i];
                let article=f.object as *mut smash::app::BattleObjectModuleAccessor;
                let hit_y=PostureModule::pos_y(article)-PostureModule::pos_y(m);
                let hit_z=(PostureModule::pos_x(article)-PostureModule::pos_x(m))*PostureModule::lr(m);
                smash_script::macros::ATTACK(
                    fighter,(i+1) as u64,1,Hash40::new("top"),
                    sq_frag_kb(i).0,ang,sq_frag_kb(i).1,0,sq_frag_kb(i).2,3.0,
                    0.0,hit_y,hit_z,
                    None,None,None,1.0,1.0,
                    *ATTACK_SETOFF_KIND_ON,*ATTACK_LR_CHECK_POS,
                    false,0,0.0,0,false,false,false,false,true,
                    *COLLISION_SITUATION_MASK_GA,*COLLISION_CATEGORY_MASK_ALL,
                    *COLLISION_PART_MASK_ALL,false,
                    Hash40::new("collision_attr_normal"),
                    *ATTACK_SOUND_LEVEL_M,*COLLISION_SOUND_ATTR_PUNCH,
                    *ATTACK_REGION_OBJECT
                );
                AttackModule::set_add_reaction_frame(m, (i+1) as i32, SQ_FRAG_HITSTUN, false);
            }
        }

        // v39: the status never gets a situation change on landing, so use the floor touch flag.
        if BURST_AIR[e] && k >= SQ_LAND_CANCEL_K && (!air || GroundModule::is_touch(m, *GROUND_TOUCH_FLAG_DOWN as u32)) {
            log(&format!("v39 sq landed during recovery at k={} (air={}) -> cancel", k, air));
            AttackModule::clear_all(m);
            fighter.change_status(FIGHTER_STATUS_KIND_LANDING.into(), false.into());
            return 0.into();
        }
        let recovery_kind = MotionModule::motion_kind(m);
        let is_custom_recovery = recovery_kind == Hash40::new(SQ_RECOVERY_MOTION).hash
            || recovery_kind == Hash40::new("codex_shell_recover_air").hash;
        if k == 0 || k == SQ_INFLATE || k == 30 || MotionModule::is_end(m) {
            log(&format!("v35 sq burst frame={} recovery={} motion=0x{:x} anim_frame={:.2} ended={}", k, is_custom_recovery, recovery_kind, MotionModule::frame(m), MotionModule::is_end(m)));
        }
        if k >= 30 && (!is_custom_recovery || MotionModule::is_end(m)) {
            log(&format!("v35 sq finishing at k={} recovery={} ended={}", k, is_custom_recovery, MotionModule::is_end(m)));
            finish(fighter);
        }
    }
    0.into()
}
extern "C" fn sq_end(fighter: &mut L2CFighterCommon) -> L2CValue {
    unsafe {
        if !is_solo(ma(fighter)) {
            return original_status(End, fighter, *FIGHTER_STATUS_KIND_SPECIAL_LW)(fighter);
        }
        let m = ma(fighter);
        log_flush();
        {
            let e2 = entry(m);
            let taken = DamageModule::damage(m, 0) - DMG0[e2] - if BURST[e2] >= 0 { 3.0 } else { 0.0 }; // 3.0 is the move's own self-damage at burst
            if taken > 0.0 {
                log(&format!("v50 END took {:.1}% during move: n={} burst={} hit_at={} shield_flag={}", taken, CNT[e2], BURST[e2], HIT_AT[e2], COUNTER_SHIELDS[e2].load(Ordering::Relaxed)));
                shield_dump(m, "at end (took damage)");
            }
        }
        if COUNTER_SHIELDS[entry(m)].swap(0, Ordering::Relaxed) != 0 {
            shield!(fighter, *MA_MSC_CMD_SHIELD_OFF, *COLLISION_KIND_SHIELD, 0, 1);
        }
        HitModule::set_whole(m, smash::app::HitStatus(*HIT_STATUS_NORMAL), 0);
        HitModule::set_status_all(m, smash::app::HitStatus(*HIT_STATUS_NORMAL), 0);
        macros::COL_NORMAL(fighter);
        ControlModule::set_rumble(m, Hash40::new("rbkind_erase"), 0, false, *BATTLE_OBJECT_ID_INVALID as u32);
        ModelModule::set_joint_scale(m, Hash40::new("Shell"), &smash::phx::Vector3f::new(1.0, 1.0, 1.0));
        EffectModule::kill_kind(m, Hash40::new("sys_steam"), false, false);
        EffectModule::kill_kind(m, Hash40::new("sys_v_smoke_b"), false, false);
        if SQ_AIR_ACTIVE[entry(m)] {
            KineticModule::enable_energy(m, *FIGHTER_KINETIC_ENERGY_ID_GRAVITY);
        }
        sq_clear_shards(m);
        AttackModule::clear_all(m);
        0.into()
    }
}


static mut PDONE: [i32; 8] = [0; 8];
unsafe fn shield_dump(m: *mut smash::app::BattleObjectModuleAccessor, tag: &str) {
    let group_count = ShieldModule::get_group_num(m) as i32;
    let mut out = format!("SHDUMP {} group_count={}", tag, group_count);
    for group in 0..group_count.min(5) {
        // The 13.0.5 wrapper returns a signed part count. is_shield does
        // not bounds-check the index into the contiguous part array.
        let part_count = ShieldModule::get_part_size(m, group) as i32;
        out.push_str(&format!(" | group {} parts={}", group, part_count));
        for part in 0..part_count.clamp(0, 16) {
            out.push_str(&format!(
                " part {} active={}",
                part,
                ShieldModule::is_shield(m, part, group)
            ));
        }
    }
    log(&out);
}

mod labels;
mod perf;

const SQUIRTLE_COSTUMES: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

#[skyline::main(name = "solo_moves")]
pub fn main() {
    if std::path::Path::new("sd:/ultimate/solo_verbose.txt").exists() { VERBOSE.store(true, Ordering::Relaxed); }
    perf::init();
    labels::install();
    install_shell_fragments();
    install_counter_shield_events();
    log("solo_moves release 1.0.1 (from v102, Squirtle only) loaded");
    // Ultimate S (and any mod that does the same) installs its Squirtle scripts for costumes 0-7
    // only. Smashline then ignores every script that was installed without a costume list for
    // those costumes. So ours carry the same list, which Smashline shares between the two.
    Agent::new("pzenigame")
        .set_costume(SQUIRTLE_COSTUMES.to_vec())
        .on_line(Main, sq_line)
        .status(Pre, *FIGHTER_STATUS_KIND_SPECIAL_LW, sq_pre)
        .status(Main, *FIGHTER_STATUS_KIND_SPECIAL_LW, sq_main)
        .status(End, *FIGHTER_STATUS_KIND_SPECIAL_LW, sq_end)
        .install();
}


static mut SQ_ARTICLE: i32 = -1;
static mut SQ_NEXT_SHARD: [usize; 8] = [0; 8];
static mut SQ_SPAWNED: [bool; 8] = [false; 8];

// (damage, kbg, bkb) per fragment; straight-down (idx 6) is a weak spike
fn sq_frag_kb(i: usize) -> (f32, i32, i32) {
    if i == 6 { (4.0, 35, 25) } else { (6.5, 65, 50) }
}
const SQ_DIRS: [(f32,f32,u64);8] = [
    (1.0,0.0,361),(0.7,0.7,45),(0.0,1.0,90),
    (-0.7,0.7,135),(-1.0,0.0,180),(-0.7,-0.7,225),
    (0.0,-1.0,270),(0.7,-0.7,315)
];

use smash::lua2cpp::L2CWeaponCommon;
use smash::phx::Vector3f;
use smash_script::notify_event_msc_cmd;

#[derive(Clone,Copy)]
struct ShellFragment {
    burst_x: f32,
    burst_y: f32,
    independent: bool,
    object: usize,
    age: i32,
    index: usize,
    vx: f32,
    vy: f32,
    effect: u32,
    owner: u32,
    // v95: frames to stay frozen, then the blast victim to chase (0 = none) and for how long.
    wait: i32,
    seek: u32,
    seek_frames: i32,
}
const EMPTY_FRAGMENT: ShellFragment = ShellFragment { burst_x: 0.0, burst_y: 0.0, independent: false,
    object:0,age:0,index:0,vx:0.0,vy:0.0,effect:0,owner:0,wait:0,seek:0,seek_frames:0
};
static mut SQ_FRAGMENTS: [ShellFragment;128] = [EMPTY_FRAGMENT;128];

unsafe fn fragment_slot(m: *mut smash::app::BattleObjectModuleAccessor) -> Option<usize> {
    (0..128).find(|&i| SQ_FRAGMENTS[i].object == m as usize)
}

unsafe fn in_blast_hitstun(opp: *mut smash::app::BattleObjectModuleAccessor) -> bool {
    let status = StatusModule::status_kind(opp);
    StopModule::is_stop(opp)
        && (status == *FIGHTER_STATUS_KIND_DAMAGE
            || status == *FIGHTER_STATUS_KIND_DAMAGE_AIR
            || status == *FIGHTER_STATUS_KIND_DAMAGE_FLY
            || status == *FIGHTER_STATUS_KIND_DAMAGE_FLY_ROLL
            || status == *FIGHTER_STATUS_KIND_DAMAGE_FLY_METEOR)
}

// v95: pick, for each opponent the blast just caught, the fragment already heading closest to them.
// Every near fragment freezes with the impact. The picked ones then chase their victim with their own hitbox;
// the rest get no hitbox until they are far out, so one blast gives one follow-up hit per victim.
unsafe fn start_fragment_combo(m: *mut smash::app::BattleObjectModuleAccessor, wait: i32) -> bool {
    let my_id = (*m).battle_object_id;
    let mine = |j: usize| SQ_FRAGMENTS[j].object != 0 && SQ_FRAGMENTS[j].owner == my_id && !SQ_FRAGMENTS[j].independent;
    let mut found = false;
    for entry_id in 0..smash::app::Fighter::get_fighter_entry_count() {
        let id = smash::app::Fighter::get_id_from_entry_id(entry_id);
        if id == my_id || !smash::app::sv_battle_object::is_active(id) { continue; }
        let opp = smash::app::sv_battle_object::module_accessor(id);
        if opp.is_null() || !in_blast_hitstun(opp) { continue; }
        let dx = PostureModule::pos_x(opp) - PostureModule::pos_x(m);
        let dy = PostureModule::pos_y(opp) - PostureModule::pos_y(m);
        if dx * dx + dy * dy > 30.0 * 30.0 { continue; }
        let lr = PostureModule::lr(m);
        let mut best: Option<(usize, f32)> = None;
        for j in 0..128 {
            if !mine(j) || SQ_FRAGMENTS[j].seek != 0 { continue; }
            let (x, y, _) = SQ_DIRS[SQ_FRAGMENTS[j].index];
            let toward = (x * lr * dx + y * dy) / (x * x + y * y).sqrt();
            if best.map_or(true, |(_, score)| toward > score) { best = Some((j, toward)); }
        }
        if let Some((j, _)) = best {
            SQ_FRAGMENTS[j].seek = id;
            SQ_FRAGMENTS[j].seek_frames = SQ_SEEK_FRAMES;
            found = true;
            log(&format!("v95 combo fragment {} chases 0x{:x} dx={:.1} dy={:.1} wait={}", SQ_FRAGMENTS[j].index, id, dx, dy, wait));
        }
    }
    if found {
        for j in 0..128 {
            if mine(j) { SQ_FRAGMENTS[j].wait = wait; }
        }
    }
    found
}

unsafe extern "C" fn fragment_pre(w: &mut L2CWeaponCommon) -> L2CValue {
    log("v76 frag pre ran");
    StatusModule::init_settings(
        w.module_accessor,
        SituationKind(*SITUATION_KIND_AIR),
        *WEAPON_KINETIC_TYPE_NORMAL,
        *GROUND_CORRECT_KIND_AIR as u32,
        GroundCliffCheckKind(0),
        false,0,0,0,0
    );
    0.into()
}

unsafe extern "C" fn fragment_main(w: &mut L2CWeaponCommon) -> L2CValue {
    let m=w.module_accessor;
    let owner_id=WorkModule::get_int(m,*WEAPON_INSTANCE_WORK_ID_INT_LINK_OWNER) as u32;
    let owner=smash::app::sv_battle_object::module_accessor(owner_id);
    if owner.is_null() {
        log("v73 frag spawn FAILED: owner null");
        notify_event_msc_cmd!(w,Hash40::new_raw(0x199c462b5d));
        return 0.into();
    }
    let e=entry(owner);
    let i=SQ_NEXT_SHARD[e]%8;
    SQ_NEXT_SHARD[e]+=1;
    let (dx,dy,ang)=SQ_DIRS[i];
    let lr=PostureModule::lr(owner);
    let pos=Vector3f {
        x:PostureModule::pos_x(owner)+dx*2.0*lr,
        y:PostureModule::pos_y(owner)+5.0+dy*2.0,
        z:PostureModule::pos_z(owner)
    };
    PostureModule::set_pos(m,&pos);
    KineticModule::clear_speed_all(m);
    VisibilityModule::set_whole(m,false);
    let slot=match fragment_slot(m).or_else(||(0..128).find(|&j| SQ_FRAGMENTS[j].object==0)) {
        Some(j)=>j,
        None=>{
            log("v73 frag spawn FAILED: no free slot");
            notify_event_msc_cmd!(w,Hash40::new_raw(0x199c462b5d));
            return 0.into();
        }
    };
    log(&format!("v73 frag {} spawn slot={} pos=({:.1},{:.1}) used_slots={}", i, slot, pos.x, pos.y, (0..128).filter(|&q| SQ_FRAGMENTS[q].object!=0).count()));
    let rot=Vector3f{x:i as f32*45.0,y:0.0,z:i as f32*45.0};
    let effect=EffectModule::req(owner,Hash40::new("pzenigame_shell_fragment"),&pos,&rot,1.0,0,-1,false,0) as u32;
    tint_fragment(owner, effect);
    SQ_FRAGMENTS[slot]=ShellFragment { burst_x: PostureModule::pos_x(owner), burst_y: PostureModule::pos_y(owner)+5.0, independent: false,
        object:m as usize,age:0,index:i,vx:dx*2.75*lr*SQ_FRAG_SLOW,
        vy:dy*2.75*SQ_FRAG_SLOW,effect,owner:owner_id,wait:0,seek:0,seek_frames:0
    };
    w.fastshift(L2CValue::Ptr(fragment_loop as *const () as _))
}

unsafe fn fragment_cleanup(m: *mut smash::app::BattleObjectModuleAccessor) {
    if let Some(j)=fragment_slot(m) {
        let f=SQ_FRAGMENTS[j];
        if smash::app::sv_battle_object::is_active(f.owner) {
            let owner=smash::app::sv_battle_object::module_accessor(f.owner);
            if !owner.is_null() && f.effect!=0 && EffectModule::is_exist_effect(owner,f.effect) {
                EffectModule::kill(owner,f.effect,false,true);
            }
        }
        SQ_FRAGMENTS[j]=EMPTY_FRAGMENT;
    }
    AttackModule::clear_all(m);
}

unsafe extern "C" fn fragment_loop(w: &mut L2CWeaponCommon) -> L2CValue {
    let m=w.module_accessor;
    let j=match fragment_slot(m) {
        Some(j)=>j,
        None=>{
            notify_event_msc_cmd!(w,Hash40::new_raw(0x199c462b5d));
            return 0.into();
        }
    };
    let mut f=SQ_FRAGMENTS[j];
    if StopModule::is_stop(m) { return 0.into(); }
    if f.wait > 0 {
        f.wait -= 1;
        if f.wait == 0 && f.seek != 0 {
            // v95: released: the chasing fragment carries its own hitbox, so Squirtle is not frozen by its hit.
            f.independent = true;
            let (damage, kbg, bkb) = sq_frag_kb(f.index);
            macros::ATTACK(w,0,0,Hash40::new("top"),damage,SQ_SEEK_ANGLE,kbg,0,bkb,3.0,
                0.0,0.0,0.0,None,None,None,1.0,1.0,
                *ATTACK_SETOFF_KIND_ON,*ATTACK_LR_CHECK_POS,false,0,0.0,0,
                false,false,false,false,false,*COLLISION_SITUATION_MASK_GA,
                *COLLISION_CATEGORY_MASK_ALL,*COLLISION_PART_MASK_ALL,false,
                Hash40::new("collision_attr_normal"),*ATTACK_SOUND_LEVEL_M,
                *COLLISION_SOUND_ATTR_PUNCH,*ATTACK_REGION_OBJECT);
            AttackModule::set_add_reaction_frame(m, 0, SQ_FRAG_HITSTUN, false);
            AttackModule::enable_safe_pos(m);
        }
        SQ_FRAGMENTS[j]=f;
        return 0.into();
    }
    f.age+=1;
    let mut chasing = false;
    if f.seek != 0 {
        let landed = AttackModule::is_infliction_status(m, *COLLISION_KIND_MASK_HIT as i32)
            || AttackModule::is_infliction_status(m, *COLLISION_KIND_MASK_SHIELD as i32);
        if landed || f.seek_frames <= 0 || !smash::app::sv_battle_object::is_active(f.seek) {
            f.seek = 0;
        } else {
            let opp = smash::app::sv_battle_object::module_accessor(f.seek);
            if opp.is_null() {
                f.seek = 0;
            } else {
                f.seek_frames -= 1;
                let dx = PostureModule::pos_x(opp) - PostureModule::pos_x(m);
                let dy = PostureModule::pos_y(opp) + 5.0 - PostureModule::pos_y(m);
                let far = (dx * dx + dy * dy).sqrt();
                if far > 0.5 {
                    f.vx = dx / far * SQ_SEEK_SPEED;
                    f.vy = dy / far * SQ_SEEK_SPEED;
                }
                chasing = true;
            }
        }
    }
    if !chasing { f.vy-=0.13*SQ_FRAG_SLOW*SQ_FRAG_SLOW; }
    let pos=Vector3f {
        x:PostureModule::pos_x(m)+f.vx,
        y:PostureModule::pos_y(m)+f.vy,
        z:PostureModule::pos_z(m)
    };
    let origin=smash::phx::Vector2f{x:PostureModule::pos_x(m),y:PostureModule::pos_y(m)};
    let delta=smash::phx::Vector2f{x:f.vx,y:f.vy};
    let surface=GroundModule::ray_check(m,&origin,&delta,true)!=0;
    if (f.age as f32)>=60.0/SQ_FRAG_SLOW || surface
        || !smash::app::sv_battle_object::is_active(f.owner) {
        log(&format!("v73 frag {} die age={} surface={} owner_active={} pos=({:.1},{:.1}) v=({:.2},{:.2}) independent={}", f.index, f.age, surface, smash::app::sv_battle_object::is_active(f.owner), PostureModule::pos_x(m), PostureModule::pos_y(m), f.vx, f.vy, f.independent));
        if !f.independent && smash::app::sv_battle_object::is_active(f.owner) {
            let owner=smash::app::sv_battle_object::module_accessor(f.owner);
            if !owner.is_null() {
                AttackModule::clear(owner,(f.index+1) as i32,false);
            }
        }
        fragment_cleanup(m);
        notify_event_msc_cmd!(w,Hash40::new_raw(0x199c462b5d));
        return 0.into();
    }
    PostureModule::set_pos(m,&pos);
    let owner_for_hit=smash::app::sv_battle_object::module_accessor(f.owner);
    let mut independent=false;
    if !owner_for_hit.is_null() && !f.independent {
        let offset=Vector3f {
            x:0.0,
            y:pos.y-PostureModule::pos_y(owner_for_hit),
            z:(pos.x-PostureModule::pos_x(owner_for_hit))*PostureModule::lr(owner_for_hit)
        };
        if AttackModule::is_attack(owner_for_hit,(f.index+1) as i32,false) { AttackModule::set_offset(owner_for_hit,(f.index+1) as i32,&offset); }
        if (pos.x-f.burst_x).powi(2)+(pos.y-f.burst_y).powi(2) >= 625.0 {
            AttackModule::clear(owner_for_hit,(f.index+1) as i32,false);
            independent=true;
            f.independent=true;
        }
    }
    if independent {
        let (_,_,ang)=SQ_DIRS[f.index];
    macros::ATTACK(w,0,0,Hash40::new("top"),sq_frag_kb(f.index).0,ang,sq_frag_kb(f.index).1,0,sq_frag_kb(f.index).2,3.0,
        0.0,0.0,0.0,None,None,None,1.0,1.0,
        *ATTACK_SETOFF_KIND_ON,*ATTACK_LR_CHECK_F,false,0,0.0,0,
        false,false,false,false,false,*COLLISION_SITUATION_MASK_GA,
        *COLLISION_CATEGORY_MASK_ALL,*COLLISION_PART_MASK_ALL,false,
        Hash40::new("collision_attr_normal"),*ATTACK_SOUND_LEVEL_M,
        *COLLISION_SOUND_ATTR_PUNCH,*ATTACK_REGION_OBJECT);
    AttackModule::set_add_reaction_frame(m, 0, SQ_FRAG_HITSTUN, false);
    AttackModule::enable_safe_pos(m);
    }
    let owner=smash::app::sv_battle_object::module_accessor(f.owner);
    let k=f.age as f32;
    let i=f.index as f32;
    let k=k*SQ_FRAG_SLOW;
    let rot=Vector3f{x:k*4.0+i*45.0,y:k*6.0,z:i*45.0+k*3.0};
    if !owner.is_null() && EffectModule::is_exist_effect(owner,f.effect) {
        EffectModule::set_pos(owner,f.effect,&pos);
        EffectModule::set_rot(owner,f.effect,&rot);
    }
    SQ_FRAGMENTS[j]=f;
    0.into()
}

unsafe extern "C" fn fragment_end(w: &mut L2CWeaponCommon) -> L2CValue {
    fragment_cleanup(w.module_accessor);
    0.into()
}

fn install_shell_fragments() {
    unsafe {
        let cloned=smashline::clone_weapon("pzenigame","shellfragment",*WEAPON_KIND_SHEIK_NEEDLE,false);
        SQ_ARTICLE=cloned.generate_id;
        smashline::update_weapon_count(*FIGHTER_KIND_PZENIGAME,SQ_ARTICLE,24);
    }
    Agent::new("pzenigame_shellfragment")
        .status(Pre,0,fragment_pre)
        .status(Main,0,fragment_main)
        .status(End,0,fragment_end)
        .install();
}

static mut SQ_SHARED_STARTED: [bool; 8] = [false; 8];
