# Solo Squirtle – Shell Smash & Hydro Vortex (plugin source)

This is the source code for the three Skyline plugins in the GameBanana mod
**Standalone Squirtle (Custom Down B + Final Smash!)** by Oreo162:
https://gamebanana.com/mods/763559

| Folder | Builds | What it does |
|---|---|---|
| `solomoves/` | `libsolo_moves.nro` | Solo Squirtle's Down-B, **Shell Smash**: the shell counter, charge, burst and the 8 shell fragments. It also points the solo fighter's move list at its own page. |
| `hydro/` | `libhydro_vortex.nro` | The Final Smash, **Z-Hydro Vortex**: the Waterium Z cut-in (`src/cutin/*.bntx`), the vortex, the pull and the finisher. |
| `results/` | `libsolo_results.nro` | Results-screen fix so the solo fighter shows up correctly. |

The code only affects the solo Squirtle added through The CSK Collection.
Pokémon Trainer's Squirtle is left vanilla.

## AI disclosure

These plugins were developed with AI assistance. **Claude (Anthropic)** wrote
most of the code, in Claude Code sessions. The ideas are Oreo162's. Oreo162
created both moves and decided their appearance and function: which effects
appear where and when, frame data, damage, knockback and the counter rules.
The numbers come from Oreo162's testing. Oreo162 asked for each value to go up or
down, gave exact figures or an acceptable range, and rejected values that didn't
meet those criteria. Oreo162 tested every build on hardware and sent back the
changes that drove each revision. That was 90+ iterations for Shell Smash and about 30 for the Final
Smash. Oreo162 also made the cut-in art and the announcer call. The AI Usage
section on the GameBanana page reflects this.

## Building

Requirements:
- [cargo-skyline](https://github.com/jam1garner/cargo-skyline). The versions used were
  cargo-skyline 3.5.0 and the skyline toolchain `rustc 1.95.0-nightly (a423f68a0 2026-02-13)`.
- Dependencies (pinned in each `Cargo.lock`): skyline-rs, skyline-smash,
  [smashline 2](https://github.com/HDR-Development/smashline) and smash-script.

```
cd solomoves && cargo skyline build --release
cd ../hydro   && cargo skyline build --release
cd ../results && cargo skyline build --release
```

The `.nro` files end up in `target/aarch64-skyline-switch/release/`.

The release builds also passed a path remap so that no local folder names end up
in the binaries. Built that way from this folder, the output is byte-identical to
the `.nro` files in the GameBanana download:

```
CARGO_ENCODED_RUSTFLAGS="$(printf -- '--cfg\x1fskyline_std_v3\x1f--remap-path-prefix=%s=/build' "$HOME")" cargo skyline build --release
```

Target: Super Smash Bros. Ultimate 13.0.5. The plugins check the game version.

## License

© Oreo162. Licensed under
[CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/), the same
terms as the mod. You can read and build it; for anything else, ask first.
The cut-in images in `hydro/src/cutin/` are part of the mod's art and are covered
by the same terms.
