//! Squirtle's five custom sound labels, added to whichever soundlabelinfo.sli the game loads.
//!
//! v1.0 shipped a whole copy of soundlabelinfo.sli. ARCropolis can only load one copy of that
//! file, so the mod clashed with any other mod that ships one (Ultimate S, for example). Now the
//! file is patched as it loads, on top of whichever version is loaded: another mod's or the game's.

extern "C" {
    fn arcrop_register_callback(hash: u64, length: usize, cb: extern "C" fn(u64, *mut u8, usize, &mut usize) -> bool);
    fn arcrop_load_file(hash: u64, buffer: *mut u8, length: usize, out_size: &mut usize) -> bool;
}

const LABELS: &str = "sound/param/soundlabelinfo.sli";
/// Size of the game's own file in 13.0.5 (20,797 labels).
const GAME_SIZE: usize = 332_764;
/// Room for our labels and for other mods' callbacks that add their own.
const HEADROOM: usize = 0x4000;
/// A stock Squirtle label, to read the id of Squirtle's sound bank from.
const BANK_ID_LABEL: &str = "se_pzenigame_hide_shell";
/// Squirtle's sound bank id in 13.0.5, used only if the stock label is missing.
const FALLBACK_BANK: u32 = 2039;

/// (label, its tone in the mod's se_pzenigame.nus3bank). The same rows v1.0 shipped.
const OURS: [(&str, u32); 5] = [
    ("se_pzenigame_codex_shell_crack", 60),
    ("se_pzenigame_codex_shell_tuck", 61),
    ("se_pzenigame_codex_counter_hit", 62),
    ("se_pzenigame_codex_shell_rumble", 63),
    ("se_pzenigame_hydro_z_chime", 64),
];

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// Adds or updates our labels. Rows stay sorted by label hash. None when nothing changes.
fn patch_labels(sli: &[u8]) -> Option<Vec<u8>> {
    if sli.get(..4)? != b"SLI\0" {
        return None;
    }
    let count = u32_at(sli, 8)? as usize;
    let mut rows = (0..count)
        .map(|i| {
            let at = 12 + 16 * i;
            Some((u64_at(sli, at)?, u32_at(sli, at + 8)?, u32_at(sli, at + 12)?))
        })
        .collect::<Option<Vec<_>>>()?;
    rows.sort_by_key(|r| r.0);
    let bank = rows
        .binary_search_by_key(&smash::hash40(BANK_ID_LABEL), |r| r.0)
        .map(|i| rows[i].1)
        .unwrap_or(FALLBACK_BANK);
    let mut changed = false;
    for (label, tone) in OURS {
        let row = (smash::hash40(label), bank, tone);
        match rows.binary_search_by_key(&row.0, |r| r.0) {
            Ok(i) if rows[i] == row => {}
            Ok(i) => {
                rows[i] = row;
                changed = true;
            }
            Err(i) => {
                rows.insert(i, row);
                changed = true;
            }
        }
    }
    if !changed {
        return None;
    }
    let mut out = sli[..8].to_vec();
    out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    for (label, bank, tone) in rows {
        out.extend_from_slice(&label.to_le_bytes());
        out.extend_from_slice(&bank.to_le_bytes());
        out.extend_from_slice(&tone.to_le_bytes());
    }
    Some(out)
}

extern "C" fn on_labels(hash: u64, data: *mut u8, length: usize, out_size: &mut usize) -> bool {
    let mut len = 0;
    // Loads the file as it would be without us: another mod's copy or the game's.
    if !unsafe { arcrop_load_file(hash, data, length, &mut len) } {
        crate::log("labels: could not load soundlabelinfo.sli, left as is");
        return false;
    }
    let buf = unsafe { std::slice::from_raw_parts_mut(data, length) };
    match patch_labels(&buf[..len]) {
        Some(out) if out.len() <= length => {
            buf[..out.len()].copy_from_slice(&out);
            *out_size = out.len();
            crate::log(&format!("labels: added Squirtle labels, {} -> {} bytes", len, out.len()));
        }
        Some(out) => {
            *out_size = len;
            crate::log(&format!("labels: no room ({} > {}), left as is", out.len(), length));
        }
        None => {
            *out_size = len;
            crate::log("labels: Squirtle labels already present");
        }
    }
    true
}

/// Size of the largest copy of the file in any mod folder, so a bigger copy still fits.
fn largest_mod_copy() -> usize {
    let mut size = 0;
    if let Ok(mods) = std::fs::read_dir("sd:/ultimate/mods") {
        for dir in mods.flatten() {
            if let Ok(meta) = std::fs::metadata(dir.path().join(LABELS)) {
                size = size.max(meta.len() as usize);
            }
        }
    }
    size
}

pub fn install() {
    let size = largest_mod_copy().max(GAME_SIZE) + HEADROOM;
    unsafe { arcrop_register_callback(smash::hash40(LABELS), size, on_labels) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_added_once_and_stay_sorted() {
        let mut sli = b"SLI\0\x01\0\0\0".to_vec();
        let rows = [(smash::hash40(BANK_ID_LABEL), 2039u32, 22u32), (u64::MAX, 1, 1)];
        sli.extend_from_slice(&(rows.len() as u32).to_le_bytes());
        for (l, b, t) in rows {
            sli.extend_from_slice(&l.to_le_bytes());
            sli.extend_from_slice(&b.to_le_bytes());
            sli.extend_from_slice(&t.to_le_bytes());
        }
        let out = patch_labels(&sli).unwrap();
        assert_eq!(u32_at(&out, 8).unwrap(), 7);
        let hashes: Vec<u64> = (0..7).map(|i| u64_at(&out, 12 + 16 * i).unwrap()).collect();
        assert!(hashes.windows(2).all(|w| w[0] < w[1]));
        assert!(patch_labels(&out).is_none());
    }
}
