//! Lets a single-slot (solo) Pokemon be seen when it loses (13.0.5).
//!
//! The game's own "game_lose" script for Squirtle turns the whole
//! model off, because in the normal game only the Trainer is shown clapping. A solo Pokemon
//! has no Trainer, so its model is left on. A Trainer's Pokemon keeps the normal behavior.
//!
//! Solo is the same test the Final Smash uses (no link to a Trainer), watched during the
//! match. A Pokemon that was never seen in a match, or was ever linked, is hidden as normal.
//!
//! The victory screen stands every loser on the same floor, which leaves a solo Squirtle
//! low in its clapping window. They are lifted until the top of the model is level
//! with Mario's (heights measured from each model in its own losing animation). The No Contest
//! screen plays the same losing animation on the open stage, so the lift is limited to the spot
//! where the clapping window's losers stand.
#![feature(proc_macro_hygiene)]

use smash::app::lua_bind::*;
use smash::phx::Vector3f;
use smash::lib::lua_const::*;
use smash::lua2cpp::{L2CAgentBase, L2CFighterCommon};
use smash_script::macros;
use smashline::*;

const RESULT_STAGE: i32 = 0x136;
const POKEMON: [&str; 1] = ["pzenigame"];

static mut SEEN: [bool; 8] = [false; 8];
static mut TRAINER: [bool; 8] = [false; 8];
static mut LIFTED: [bool; 8] = [false; 8];
static mut SKIPPED: [bool; 8] = [false; 8];

// Top of the model during "lose", in game units at model scale 1.
const MARIO_TOP: f32 = 15.17;
const SQUIRTLE_TOP: f32 = 10.23;

// The clapping window's losers stand far off to the side: logged at x = 1100 and 1400, z = 300.
const WINDOW_MIN_X: f32 = 900.0;
const WINDOW_Z: f32 = 300.0;

unsafe fn lift_loser(m: *mut smash::app::BattleObjectModuleAccessor) {
    let e = entry(m);
    if MotionModule::motion_kind(m) != smash::hash40("lose") {
        LIFTED[e] = false;
        SKIPPED[e] = false;
        return;
    }
    if !(SEEN[e] && !TRAINER[e] && !linked(m)) {
        return;
    }
    let kind = smash::app::utility::get_kind(&mut *m);
    let top = if kind == *FIGHTER_KIND_PZENIGAME {
        SQUIRTLE_TOP
    } else {
        return;
    };
    let (x, z) = (PostureModule::pos_x(m), PostureModule::pos_z(m));
    let in_window = x >= WINDOW_MIN_X && (z - WINDOW_Z).abs() < 1.0;
    if !in_window {
        if !SKIPPED[e] {
            SKIPPED[e] = true;
            log(&format!("no lift entry={e} kind={kind:#x} pos=({x:.1}, {:.1}, {z:.1})", PostureModule::pos_y(m)));
        }
        return;
    }
    let scale = ModelModule::scale(m);
    let y = (MARIO_TOP - top * scale).max(0.0);
    let was = Vector3f {
        x: PostureModule::pos_x(m),
        y: PostureModule::pos_y(m),
        z: PostureModule::pos_z(m),
    };
    PostureModule::set_pos(m, &Vector3f { x: was.x, y, z: was.z });
    if !LIFTED[e] {
        LIFTED[e] = true;
        log(&format!(
            "lift entry={e} kind={kind:#x} scale={scale} x={x:.1} z={z:.1} y {} -> {y}",
            was.y
        ));
    }
}

unsafe fn entry(m: *mut smash::app::BattleObjectModuleAccessor) -> usize {
    (WorkModule::get_int(m, *FIGHTER_INSTANCE_WORK_ID_INT_ENTRY_ID) as usize) % 8
}

unsafe fn linked(m: *mut smash::app::BattleObjectModuleAccessor) -> bool {
    LinkModule::is_link(m, *FIGHTER_POKEMON_LINK_NO_PTRAINER)
}

fn in_match() -> bool {
    unsafe { smash::app::stage::get_stage_id() != RESULT_STAGE }
}

extern "C" fn watch(f: &mut L2CFighterCommon) {
    unsafe {
        if in_match() {
            let m = f.module_accessor;
            let e = entry(m);
            // A match opens with the entry animation: forget what the last match saw.
            if StatusModule::status_kind(m) == *FIGHTER_STATUS_KIND_ENTRY {
                TRAINER[e] = false;
            }
            SEEN[e] = true;
            if linked(m) {
                TRAINER[e] = true;
            }
        } else {
            lift_loser(f.module_accessor);
        }
    }
}

unsafe extern "C" fn game_lose(agent: &mut L2CAgentBase) {
    if macros::is_excute(agent) {
        let m = agent.module_accessor;
        let e = entry(m);
        let solo = SEEN[e] && !TRAINER[e] && !linked(m);
        VisibilityModule::set_whole(m, solo);
        log(&format!(
            "lose entry={e} seen={} trainer={} linked_now={} shown={solo}",
            SEEN[e], TRAINER[e], linked(m)
        ));
    }
}

fn log(line: &str) {
    use std::io::Write;
    const PATH: &str = "sd:/ultimate/solo_results.log";
    if !std::path::Path::new("sd:/ultimate/solo_verbose.txt").exists() {
        return;
    }
    if std::fs::metadata(PATH).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(PATH) {
        let _ = writeln!(file, "{line}");
    }
}

const SQUIRTLE_COSTUMES: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

#[skyline::main(name = "solo_results")]
pub fn main() {
    for name in POKEMON {
        // Ultimate S (and any mod that does the same) installs its Squirtle scripts for costumes 0-7
        // only. Smashline then ignores every script that was installed without a costume list for
        // those costumes. So ours carry the same list, which Smashline shares between the two.
        Agent::new(name)
            .set_costume(SQUIRTLE_COSTUMES.to_vec())
            .on_line(Main, watch)
            .acmd("game_lose", game_lose, Priority::Default)
            .install();
    }
    log("start release 1.0 (from v7, Squirtle only): lose script replaced, solo Squirtle lifted in the clapping window only");
}
