#![feature(proc_macro_hygiene)]
//! Solo Squirtle: Shell Smash (Down B), Z-Hydro Vortex (Final Smash) and the results screen fix,
//! in one plugin. Each part only acts on the solo Squirtle added through The CSK Collection.

mod hydro;
mod moves;
mod results;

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
    moves::install();
    hydro::install();
    results::install();
}
