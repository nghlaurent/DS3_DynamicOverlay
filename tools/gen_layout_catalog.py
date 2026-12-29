"""Generate offline editor catalog from the DS3 source tables.
Run from any directory: python tools/gen_layout_catalog.py (Python 3.11+).
"""
import json
from pathlib import Path
import tomllib

root = Path(__file__).resolve().parents[1]
def read(path):
    return tomllib.loads((root / path).read_text(encoding="utf-8"))
catalog = []
for group in read("tables/goods.toml")["groups"]:
    category = "infusions" if group["name"] == "Infusions" else group["kind"]
    for row in group["items"]:
        catalog.append(dict(key=row["key"], name=row["name"], iconKey=row["key"],
                            category=category, countable=group["kind"] in {"upgrades", "materials"},
                            **({"target": row["target"]} if "target" in row else {})))
# Gesture is a virtual HUD entry, not a goods registry item.
catalog.append(dict(key="path_of_the_dragon", name="Path of the Dragon", iconKey="path_of_the_dragon", category="keys", countable=False))
for boss in read("tables/en/bosses.toml")["bosses"]:
    catalog.append(dict(key=f"boss:{boss['flag']}", name=boss["name"], category="bosses",
                        iconKey=None, countable=False))
def js(value):
    return json.dumps(value, ensure_ascii=False, indent=2)
out = "// Generated from tables/goods.toml, tables/en/bosses.toml and assets/icons.\n"
out += "window.LAYOUT_CATALOG = " + js(catalog) + ";\n"
out += "window.DS3_ICON_KEYS = " + js(sorted(p.stem for p in (root/"assets/icons").glob("*.png"))) + ";\n"
(root / "layout_editor_assets/catalog.js").write_text(out, encoding="utf-8")
