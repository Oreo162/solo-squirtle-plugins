"""Builds database/expansion_pokemon.json for The CSK Collection from the game's own files.

Usage: python3 make_database.py <dir with ui/param/database/ui_chara_db.prc and ui_layout_db.prc> <out.json>

Every value comes from Pokemon Trainer's Squirtle (ui_chara_pzenigame) in the game's
ui_chara_db and ui_layout_db, except the few that make him a fighter of his own, which are
set below with the reason. Needs prc.py (a small reader for the game's param files).
"""
import json, os, re, sys
from prc import parse, h40

src, out = sys.argv[1], sys.argv[2]
names = ["db_root", "ui_chara_id", "ui_layout_id", "ui_chara_pzenigame", "ui_series_id", "fighter_kind_corps",
         "fighter_type", "save_no", "chara_count", "skill_list_order", "is_patch", "is_dlc", "exhibit_year",
         "exhibit_day_order", "color_num",
         # value names, so hashes print as text
         "fighter_kind_zenigame", "fighter_type_normal", "ui_series_pokemon"] + ["n%02d_index" % i for i in range(8)]
lay_names = re.findall(r"chara_\d(?:_\d)?_(?:offset_[xy]|scale)", " ".join(
    f"chara_{a}_{b}" for a in ["0", "1", "1_1", "1_2", "1_3", "1_4", "1_5", "3_0", "3_1", "3_2", "3_3", "3_4", "3_5",
                                "3_6", "3_7", "5", "7_0", "7_1"] for b in ["offset_x", "offset_y", "scale"]))
lay_names += ["chara_color", "spirits_eye_visible", "eye_flash_info_pos_x", "eye_flash_info_pos_y",
              "chara_select_icon_list_scale", "chara_select_icon_list_offset_x", "chara_select_icon_list_offset_y"]
lay_names += [f"eye_{e}_flash_count" for e in range(3)]
lay_names += [f"eye_{e}_flash{i}_pos_{a}" for e in range(3) for i in range(5) for a in "xy"]
labels = {h40(s): s for s in names + lay_names}

def row(file, key):
    data, _ = parse(open(os.path.join(src, "ui/param/database", file), "rb").read(), labels)
    return next(r for r in data["db_root"] if r.get(key) == ("H", "ui_chara_pzenigame"))

c = row("ui_chara_db.prc", "ui_chara_id")
def h(v):
    if v[1].startswith("0x"):
        sys.exit(f"unknown name {v[1]}")
    return v[1]
entry = {
    "ui_chara_id": "ui_chara_zenigame",              # the new fighter
    "clone_from_ui_chara_id": "ui_chara_pzenigame",  # every other field comes from Trainer's Squirtle
    "name_id": "zenigame",                           # picks the zenigame portraits and names
    "fighter_kind": h(c["fighter_kind_corps"]),      # plays as the Squirtle fighter itself
    "fighter_kind_corps": h(c["fighter_kind_corps"]),
    "fighter_type": h(c["fighter_type"]),
    "alt_chara_id": "",                              # no Pokemon Change partner
    "ui_series_id": h(c["ui_series_id"]),
    "disp_order": 37,                                # right after Pokemon Trainer
    "skill_list_order": c["skill_list_order"],
    "save_no": c["save_no"],
    "chara_count": c["chara_count"],
    "can_select": True,                              # Trainer's Squirtle can't be picked, this one can
    "is_called_pokemon": False,                      # not called out by a Trainer
    "is_patch": c["is_patch"],
    "is_dlc": c["is_dlc"],
    "exhibit_year": -1,                              # as in 1.0.1 (tested). Trainer's Squirtle has 1996 / 22701
    "exhibit_day_order": -1,
    "extra_index_maps": {"color_num": c["color_num"], **{f"n{i:02d}_index": c[f"n{i:02d}_index"] for i in range(8)}},
    "extra_hash_maps": {
        "original_chara_hash": "ui_chara_zenigame",
        "characall_label_c00": "vc_narration_characall_oc_squirtle",  # the mod's own announcer call
        "characall_label_c07": "vc_narration_characall_oc_squirtle",
    },
}
l = row("ui_layout_db.prc", "ui_chara_id")
layout = {"ui_layout_id": "ui_chara_zenigame_00", "ui_chara_id": "ui_chara_zenigame"}
for k, v in l.items():
    if k in ("ui_layout_id", "ui_chara_id"):
        continue
    if str(k).startswith("0x"):
        sys.exit(f"unnamed layout field {k}")
    if str(k).startswith("chara_3_"):
        # Trainer's Squirtle values frame the Pokemon for a spot beside the Trainer, so on a fighter's own
        # cards they sit too low (tested). With no values at all he sits too high. Halfway between the two.
        v = v / 2 if "offset" in str(k) else (v + 1.0) / 2
    layout[k] = round(v, 4) if isinstance(v, float) else v
doc = {"character_database_entries": [entry], "layout_database_entries": [layout],
       "fighter_jingle": {"ui_chara_zenigame": "z28_f_ptrainer"}}
open(out, "w").write(json.dumps(doc, indent=2, ensure_ascii=False) + "\n")
print("wrote", out)
