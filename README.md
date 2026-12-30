# Solo Squirtle – Shell Smash & Hydro Vortex (plugin source)

This is the source code for the three Skyline plugins in the GameBanana mod
**Standalone Squirtle (Custom Down B + Final Smash!)** by Oreo162:
https://gamebanana.com/mods/763559

| Folder | Builds | What it does |
|---|---|---|
| `solo_squirtle/` | `libsolo_squirtle.nro` | Everything, in one plugin since 1.0.2. `src/moves/` is Down B, **Shell Smash**: the shell counter, charge, burst and the 8 shell fragments. It also points the solo fighter's move list at its own page, and adds the mod's 5 sound labels to `soundlabelinfo.sli` as it loads (`labels.rs`). `perf.rs` is a frame timing probe for testing, off unless `sd:/ultimate/solo_perf.txt` exists. `src/hydro/` is the Final Smash, **Z-Hydro Vortex**: the vortex, the pull and the finisher, plus the cut-in and results screen pictures (`cutin.rs`). `src/results.rs` keeps solo Squirtle visible on the results screen when he loses. |

1.0.1 and older shipped these as three plugins (`libsolo_moves.nro`, `libhydro_vortex.nro`, `libsolo_results.nro`). `libsolo_squirtle.nro` stays off while any of them is still installed.

The code only affects the solo Squirtle added through The CSK Collection.
Pokémon Trainer's Squirtle is left vanilla.

`motion/motion_list.motdiff` is the ARCropolis motion list patch the mod ships in each `fighter/pzenigame/motion/body/c0X` folder. It adds the 7 new animations on top of whichever `motion_list.bin` is loaded. It uses the YAML style of serde_yaml 0.8, which is what ARCropolis 4.1.4 reads.

## Changelog

**v1.0.2**

- One plugin instead of three (`solo_squirtle/`), same behavior.
- The database file now sets Squirtle's portrait positions (`layout_database_entries`, tuned in game from the game's own Squirtle entry).
- The announcer call is registered with The CSK Collection's `add_narration_characall_entry`, the way Ultimate S registers its calls. The automatic scan of the announcer folder alone missed it when other mods added calls.
- Credits: VERNON, for the solo Pokémon slot research.

**v1.0.1**

- Works with Ultimate S (tested with Ultimate S 5.1.0 on Smash 13.0.5). All three plugins now register their Squirtle scripts for costumes 0 to 7, which Smashline needs when another mod (like Ultimate S) installs Squirtle scripts with a costume list. Before, Down B and the Final Smash went back to vanilla while Ultimate S was on.
- The mod no longer ships whole copies of soundlabelinfo.sli and motion_list.bin. `libsolo_moves.nro` adds the 5 sound labels as the game loads the file (`solomoves/src/labels.rs`), and `motion/motion_list.motdiff` adds the 7 animations on top of whatever motion list is loaded.
- The KO tally on the results screen shows Squirtle's head instead of Pokémon Trainer's (`hydro/src/cutin.rs`).
- Shell Smash in the air: the counter sphere now covers attacks from below, getting launched gives the air version back, and Down B can start as soon as hitstun ends.
- Shell fragments now match the shell color of each of the 8 skins (`EffectModule::set_rgb` per costume).
- `libsolo_results.nro` only writes logs when `sd:/ultimate/solo_verbose.txt` exists, like the other two.

**v1.0**

- First release.

## AI disclosure

These plugins were developed with AI assistance. **Claude (Anthropic)** wrote
most of the code, in Claude Code sessions. The ideas are Oreo162's. Oreo162
created both moves and decided their appearance and function: which effects
appear where and when, frame data, damage, knockback and the counter rules.
The numbers come from Oreo162's testing. Oreo162 asked for each value to go up or
down, gave exact figures or an acceptable range, and rejected values that didn't
meet those criteria. Oreo162 tested every build on hardware and sent back the
changes that drove each revision. That was 120+ hand-tested versions: 98 for Shell Smash and 29 for the Final
Smash. Oreo162 also made the Final Smash cut-in art and the move icons, which are
in the mod folder, not in these plugins. The Squirtle announcer call was made
with NiceVoice (AI voice tool). The AI Usage section on the GameBanana page
reflects all of this.

## Building

Requirements:
- [cargo-skyline](https://github.com/jam1garner/cargo-skyline). The versions used were
  cargo-skyline 3.5.0 and the skyline toolchain `rustc 1.95.0-nightly (a423f68a0 2026-02-13)`.
- Dependencies (pinned in each `Cargo.lock`): skyline-rs, skyline-smash,
  [smashline 2](https://github.com/HDR-Development/smashline) and smash-script.

```
cd solo_squirtle && cargo skyline build --release
```

The `.nro` file ends up in `target/aarch64-skyline-switch/release/`.

The release builds also passed a path remap so that no local folder names end up
in the binaries. Built that way from this folder, the output is byte-identical to
the `.nro` file in the GameBanana download:

```
CARGO_ENCODED_RUSTFLAGS="$(printf -- '--cfg\x1fskyline_std_v3\x1f--remap-path-prefix=%s=/build' "$HOME")" cargo skyline build --release
```

Target: Super Smash Bros. Ultimate 13.0.5. The plugins check the game version.

## License

© Oreo162. Licensed under
[CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/), the same
terms as the mod. You can read and build it. For anything else, ask first.
