#![feature(proc_macro_hygiene)]
//! Solo Squirtle: Shell Smash (Down B), Z-Hydro Vortex (Final Smash) and the results screen fix,
//! in one plugin. Each part only acts on the solo Squirtle added through The CSK Collection.

mod hydro;
mod moves;
mod results;

extern "C" {
    /// From The CSK Collection (libthe_csk_collection.nro), as declared in the_csk_collection_api.
    fn add_narration_characall_entry(name: *mut i8) -> bool;
}

#[skyline::main(name = "solo_squirtle")]
pub fn main() {
    // 1.0.1 and older came as three plugins. If any of them is still installed, it already
    // runs its own part, and installing ours too would run every script twice. So this
    // plugin stays off until the old files are deleted.
    const PLUGINS: &str = "sd:/atmosphere/contents/01006A800016E000/romfs/skyline/plugins/";
    for old in ["libsolo_moves.nro", "libhydro_vortex.nro", "libsolo_results.nro"] {
        if std::path::Path::new(&format!("{PLUGINS}{old}")).exists() {
            println!("[solo_squirtle] {old} from an older version is still installed: delete it. solo_squirtle stays off until then.");
            return;
        }
    }
    // Registers the announcer call with The CSK Collection directly, the way Ultimate S registers its
    // calls. CSK's automatic scan of the announcer folder alone can miss it when other mods add calls.
    let name = std::ffi::CString::new("vc_narration_characall_oc_squirtle").unwrap();
    let added = unsafe { add_narration_characall_entry(name.into_raw() as _) };
    println!("[solo_squirtle] announcer call registered with The CSK Collection: {added}");
    moves::install();
    hydro::install();
    results::install();
}
