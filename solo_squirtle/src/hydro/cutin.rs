// The Final Smash cut-in window.
//
// The game's cut-in swaps a "called Pokemon" for Pokemon Trainer before it looks up the
// picture, and a solo Squirtle ends up asking for Pokemon Trainer's. His own picture
// (chara_6_zenigame, from the solo mod) is a separate file. Two steps show it without
// replacing any file: wherever the game gathers Pokemon Trainer's pictures it gathers his
// too, and while a solo Squirtle is starting his Final Smash the cut-in's lookup is pointed
// at his own entry. Pokemon Trainer's own cut-in is left alone.
use smash::phx::Hash40;
use std::io::Write;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};

// Game version 13.0.5. The lookup takes (picture list, character, color, picture type);
// the preload takes (result list, request, mode) and returns the pictures to load. The
// cut-in's call and the first instructions of everything used here are checked first, so
// another version is never patched.
const EXPECTED: [(usize, u32); 7] = [
    (0x1396f80, 0x321f07e3),
    (0x1396f8c, 0x947aa0e9),
    (0x1411ae0, 0xd101c3ff),
    (0x1411ae4, 0xf9000bfb),
    (0x32631a0, 0xa9be4ff4),
    (0x392e290, 0xd10203ff),
    (0x392eb40, 0xd100c3ff),
];
// The game's own character finder, allocator and free, and where its database is kept.
const FIND: usize = 0x32631a0;
const ALLOCATE: usize = 0x392e290;
const FREE: usize = 0x392eb40;
const DATABASE: usize = 0x532f730;
// What turns (character, color, picture type) into the key of a loaded picture.
const PICTURE_KEY: usize = 0x3238a70;
// What the lookup returns for a picture that is not loaded.
const NOT_LOADED: usize = 0x532f4a8;
const CUT_IN: u32 = 6;
const STOCK_ICON: u32 = 2;
// When a Squirtle last stood on the results screen, in milliseconds since the plugin
// started. The picture lookup runs in menus too, where the stage cannot be asked for,
// so it only checks this time.
static RESULTS_SEEN: AtomicU64 = AtomicU64::new(0);
static CLOCK: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn now_ms() -> u64 {
    CLOCK.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1
}

/// Called every frame for each Squirtle standing on the results screen.
pub fn on_results() {
    RESULTS_SEEN.store(now_ms(), Ordering::SeqCst);
}

fn on_results_screen() -> bool {
    let seen = RESULTS_SEEN.load(Ordering::SeqCst);
    seen != 0 && now_ms().saturating_sub(seen) < 500
}
// A character identifier without a database position, which the game then searches for.
const UNPLACED: u64 = 0xC1FF_FF00_0000_0000;
const NAME: u64 = 0xFF_FFFF_FFFF;

// One bit per player whose solo Squirtle is starting a Final Smash.
static STARTING: AtomicU32 = AtomicU32::new(0);

// A short record of what the cut-in asked for, so a failure can be traced.
const LOG: &str = "sd:/ultimate/hydro_vortex_cutin.log";
static LINES: AtomicU32 = AtomicU32::new(0);
static PRELOADS: AtomicU32 = AtomicU32::new(0);

fn note(line: &str) {
    if LINES.fetch_add(1, Ordering::SeqCst) >= 150 {
        return;
    }
    if !std::path::Path::new("sd:/ultimate/solo_verbose.txt").exists() {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(LOG) {
        let _ = writeln!(file, "{line}");
    }
}

// The color each player's Squirtle had in the last match: solo, or Pokemon Trainer's.
// -1 when that player had no such Squirtle.
static SOLO_COLOR: [AtomicI32; 8] = [const { AtomicI32::new(-1) }; 8];
static TRAINER_COLOR: [AtomicI32; 8] = [const { AtomicI32::new(-1) }; 8];
static ICON_NOTES: AtomicU32 = AtomicU32::new(0);

/// Called every frame for each Squirtle during a match. A match opens with the entry
/// animation, which clears what the last match saw. Once linked to a Trainer, a Squirtle
/// counts as the Trainer's for the rest of the match.
pub fn track(player: usize, color: i32, linked: bool, entering: bool) {
    let player = player % 8;
    if entering {
        SOLO_COLOR[player].store(-1, Ordering::SeqCst);
        TRAINER_COLOR[player].store(-1, Ordering::SeqCst);
    }
    if linked || TRAINER_COLOR[player].load(Ordering::SeqCst) >= 0 {
        TRAINER_COLOR[player].store(color, Ordering::SeqCst);
        SOLO_COLOR[player].store(-1, Ordering::SeqCst);
    } else {
        SOLO_COLOR[player].store(color, Ordering::SeqCst);
    }
}

// On the results screen, a stock icon asked for as Pokemon Trainer's in a color that only a
// solo Squirtle had in the match is his. A color a Trainer also had is left alone.
fn solo_icon_color(color: u32) -> bool {
    let color = color as i32;
    let solo = SOLO_COLOR.iter().any(|c| c.load(Ordering::SeqCst) == color);
    let trainer = TRAINER_COLOR.iter().any(|c| c.load(Ordering::SeqCst) == color);
    solo && !trainer
}

pub fn starting(player: usize) {
    STARTING.fetch_or(1 << player, Ordering::SeqCst);
    note(&format!("solo squirtle final smash, player {player}"));
}

pub fn started(player: usize) {
    STARTING.fetch_and(!(1 << player), Ordering::SeqCst);
}

unsafe fn text() -> usize {
    skyline::hooks::getRegionAddress(skyline::hooks::Region::Text) as usize
}

// For tracing a failure: the key that was wanted and the keys the list holds.
unsafe fn describe(list: u64, own: u64, color: u32, kind: u32) {
    let key: unsafe extern "C" fn(u64, u32, u32) -> u64 =
        std::mem::transmute(text() + PICTURE_KEY);
    note(&format!("wanted key {:#x}", key(own, color, kind) & NAME));
    let map = *(list as *const usize);
    if map == 0 {
        return;
    }
    // A fixed stack, so tracing needs no allocator calls the plugin did not already use.
    let mut waiting = [0usize; 64];
    waiting[0] = *((map + 0x40) as *const usize);
    let mut top = 1;
    let mut keys = String::new();
    let mut seen = 0;
    while top > 0 {
        top -= 1;
        let node = waiting[top];
        if node == 0 || seen >= 24 {
            continue;
        }
        seen += 1;
        keys.push_str(&format!(" {:#x}", *((node + 0x20) as *const u64) & NAME));
        waiting[top] = *(node as *const usize);
        waiting[top + 1] = *((node + 8) as *const usize);
        top += 2;
    }
    note(&format!("list holds {seen}:{keys}"));
}

// One picture to load, and the game's list of them.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Picture {
    character: u64,
    color: u32,
    padding: u32,
}

#[repr(C)]
pub struct Pictures {
    begin: *mut Picture,
    end: *mut Picture,
    capacity: *mut Picture,
}

// The game's identifier for a character, from its database.
unsafe fn find(name: u64) -> Option<u64> {
    let holder = *((text() + DATABASE) as *const usize);
    if holder == 0 {
        return None;
    }
    let manager = *((holder + 8) as *const usize);
    if manager == 0 {
        return None;
    }
    let database = *((manager + 0x168) as *const usize);
    if database == 0 {
        return None;
    }
    let search: unsafe extern "C" fn(usize, u64) -> u64 = std::mem::transmute(text() + FIND);
    let found = search(database, name);
    (found & NAME == name).then_some(found)
}

// Adds solo Squirtle's picture to a list that has Pokemon Trainer's, so the two are loaded
// and released together.
unsafe fn add_own(list: &mut Pictures, requested: u64, mode: u32) {
    if list.begin.is_null() {
        return;
    }
    let count = list.end.offset_from(list.begin);
    if !(1..=8).contains(&count) {
        return;
    }
    let count = count as usize;
    let entries = std::slice::from_raw_parts(list.begin, count);
    let trainer = Hash40::new("ui_chara_ptrainer").hash;
    let own = Hash40::new("ui_chara_zenigame").hash;
    let Some(color) = entries.iter().find(|p| p.character & NAME == trainer).map(|p| p.color)
    else {
        return;
    };
    // The solo mod has pictures for the eight standard colors.
    if color >= 8 || entries.iter().any(|p| p.character & NAME == own) {
        return;
    }
    let log = PRELOADS.fetch_add(1, Ordering::SeqCst) < 40;
    let Some(character) = find(own) else {
        if log {
            note("solo squirtle is not in the character database");
        }
        return;
    };
    let allocate: unsafe extern "C" fn(u64, u64) -> *mut Picture =
        std::mem::transmute(text() + ALLOCATE);
    let free: unsafe extern "C" fn(*mut Picture) = std::mem::transmute(text() + FREE);
    let longer = allocate(0x10, ((count + 1) * std::mem::size_of::<Picture>()) as u64);
    if longer.is_null() {
        return;
    }
    std::ptr::copy_nonoverlapping(list.begin, longer, count);
    longer.add(count).write(Picture { character, color, padding: 0 });
    free(list.begin);
    list.begin = longer;
    list.end = longer.add(count + 1);
    list.capacity = list.end;
    if log {
        note(&format!(
            "added solo squirtle's picture: request={:#x} mode={mode} color={color}",
            requested & NAME
        ));
    }
}

#[skyline::hook(offset = 0x1411ae0)]
unsafe fn preload(list: *mut Pictures, request: *const u64, mode: u32) -> u64 {
    let result = call_original!(list, request, mode);
    add_own(&mut *list, *request, mode);
    result
}

#[skyline::hook(offset = 0x323f330)]
unsafe fn lookup(list: u64, character: u64, color: u32, kind: u32) -> usize {
    if kind == STOCK_ICON && on_results_screen() {
        let name = character & NAME;
        let trainer = name == Hash40::new("ui_chara_ptrainer").hash
            || name == Hash40::new("ui_chara_pzenigame").hash;
        let redirect = trainer && solo_icon_color(color);
        if ICON_NOTES.fetch_add(1, Ordering::SeqCst) < 40 {
            note(&format!("results stock icon: character={name:#x} color={color} redirect={redirect}"));
        }
        if redirect {
            let own = UNPLACED | Hash40::new("ui_chara_zenigame").hash;
            let picture = call_original!(list, own, color, kind);
            if picture != text() + NOT_LOADED {
                return picture;
            }
            note("solo squirtle's stock icon is not loaded");
        }
        return call_original!(list, character, color, kind);
    }
    if kind != CUT_IN {
        return call_original!(list, character, color, kind);
    }
    let solo = STARTING.load(Ordering::SeqCst) != 0;
    let name = character & NAME;
    note(&format!("cut-in picture: character={name:#x} color={color} solo={solo}"));
    if solo
        && (name == Hash40::new("ui_chara_ptrainer").hash
            || name == Hash40::new("ui_chara_pzenigame").hash)
    {
        let own = UNPLACED | Hash40::new("ui_chara_zenigame").hash;
        let picture = call_original!(list, own, color, kind);
        if picture != text() + NOT_LOADED {
            note("showing solo squirtle's picture");
            return picture;
        }
        note("solo squirtle's picture is not loaded");
        describe(list, own, color, kind);
    }
    call_original!(list, character, color, kind)
}

pub fn install() {
    if std::path::Path::new("sd:/ultimate/solo_verbose.txt").exists() { let _ = std::fs::write(LOG, ""); }
    let matches = EXPECTED
        .iter()
        .all(|&(at, word)| unsafe { *((text() + at) as *const u32) } == word);
    if !matches {
        note("game code differs from 13.0.5, cut-in left alone");
        return;
    }
    skyline::install_hooks!(lookup, preload);
    note("cut-in hooks installed");
}
