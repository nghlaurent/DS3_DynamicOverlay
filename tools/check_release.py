"""Static validation of the shipped release. Run with Python 3.11+ and Node."""
from pathlib import Path
import json
import re
import subprocess
import tempfile
import tomllib

root = Path(__file__).resolve().parents[1]
def read(name):
    return tomllib.loads((root / name).read_text(encoding="utf-8"))
for f in root.rglob("*.toml"):
    tomllib.loads(f.read_text(encoding="utf-8"))
cfg=read("ds3_overlay.toml")
cfg_text=(root/"ds3_overlay.toml").read_text(encoding="utf-8")
for option in ("icons_dir","boss_panel_layout","data0_path","checks_extractor_path","checks_panel_layout","real_boss_panel_layout","log_level"):
    assert option not in cfg
    assert re.search(rf"(?m)^# {option} = ",cfg_text)
assert {p.relative_to(root).as_posix() for p in root.rglob("*") if p.is_file() and p.name.lower().startswith("readme")}=={"README.md","README_FR.md"}
assert not any(p.is_file() and p.name.lower().startswith("changelog") for p in root.rglob("*"))
assert all(p.suffix.lower() in {".png",".jpg",".jpeg",".webp",".gif",".svg",".avif"} for p in (root/"docs").rglob("*") if p.is_file())
assert (root/"LICENSE").is_file()
for name in ("README.md","README_FR.md"):
    readme=(root/name).read_text(encoding="utf-8")
    assert "V1.0.0" in readme
    for target in re.findall(r"\]\(([^)]+)\)",readme):
        if target.startswith(("http://","https://","#")): continue
        assert (root/target.split("#",1)[0]).exists(), (name,target)

assert "mapstudio_path" not in cfg_text and "event_path" not in cfg_text
assert '# data0_path = "C:/.../ModEngine2/mod/Data0.bdt"' in cfg_text
layout=read("layouts/dashboard.toml")
items=[i for g in read("tables/goods.toml")["groups"] for i in g["items"]]
keys={i["key"] for i in items}
assert len(items)==len(keys)==55
assert len({i["id"] for i in items})==55
assert len([i for i in items if "flag" in i])==19
bosses=[read(f"tables/{lang}/bosses.toml")["bosses"] for lang in ("en","fr")]
assert len(bosses[0])==len(bosses[1])==25
assert sum(b["dlc"] for b in bosses[0])==6
assert {(b["flag"],b["region"],b["dlc"]) for b in bosses[0]}=={(b["flag"],b["region"],b["dlc"]) for b in bosses[1]}
# User-provided scaling levels are name prefixes, not new tracker fields.
levels=[[int(re.match(r"^\[(\d+)\] ",b["name"])[1]) for b in rows] for rows in bosses]
assert levels[0]==levels[1]==[1,2,11,3,4,5,6,7,8,9,11,10,12,12,15,16,14,14,17,18,18,19,20,20,20]
checks=[read(f"tables/{lang}/checks.toml")["check"] for lang in ("en","fr")]
assert len(checks[0])==len(checks[1])==17
assert { "Clé de la salle de l'ascenseur", "Petite bannière de l'Émissaire" } <= {c["name"] for c in checks[1]}
def check_identity(c):
    return (c["region"],c["dynamic"],c.get("lot_id"),c.get("shop_flag"),c.get("gesture_flag"),c.get("vanilla_flag"),c.get("continuation_end"),tuple(c.get("related_lot_ids",[])),tuple(map(tuple,c.get("randomizer_lot_groups",[]))),c.get("unresolved",False),c.get("dlc",False))
assert [check_identity(c) for c in checks[0]]==[check_identity(c) for c in checks[1]]
assert all(c["dynamic"] for c in checks[0])
assert {c["name"] for c in checks[0]}=={
    "Basin of Vows","Cell Key","Cinders of a Lord (Abyss Watchers)",
    "Cinders of a Lord (Aldrich)","Cinders of a Lord (Lothric)","Cinders of a Lord (Yhorm)",
    "Coiled Sword","Contraption Key","Grand Archives Key","Jailbreaker's Key",
    "Jailer's Key Ring","Lift Chamber Key","Old Cell Key","Small Doll",
    "Small Envoy Banner","Small Lothric Banner","Tower Key",
}
assert sum(c.get("unresolved",False) for c in checks[0])==0
assert {c["shop_flag"] for c in checks[0] if "shop_flag" in c}=={74001020}
assert len({c["vanilla_flag"] for c in checks[0] if "vanilla_flag" in c})==16
icons={f.stem for f in (root/"assets/icons").glob("*.png")}
assert icons==keys|{"path_of_the_dragon"}
keys=keys|{"path_of_the_dragon"}
french_layout=read("layouts/french_challenge.toml")
assert cfg["layout_file"]=="layouts/dashboard.toml"
assert sorted(p.name for p in (root/"layouts").glob("*.toml"))==["dashboard.toml","french_challenge.toml"]
for layout,expected in ((layout,[5,56]),(french_layout,[6,66])):
    assert [s["name"] for s in layout["section"]]==["minimalist","extended"]
    assert [len(s["tile"]) for s in layout["section"]]==expected
    assert layout["default_section"]=="minimalist"
    for sec in layout["section"]:
        occupied=set()
        for tile in sec["tile"]:
            if tile["kind"]=="item": assert tile["key"] in keys
            if tile.get("icon"): assert tile["icon"] in icons
            col,row,w,h=tile["col"],tile["row"],tile.get("w",tile.get("col_span",1)),tile.get("h",tile.get("row_span",1))
            assert 0<=col<col+w<=layout["grid"]["columns"]
            assert 0<=row<row+h<=32
            cells={(x,y) for x in range(col,col+w) for y in range(row,row+h)}
            assert not occupied.intersection(cells)
            occupied.update(cells)
layout=read("layouts/dashboard.toml")
for sec in french_layout["section"]:
    assert {"pb","nbtries"} <= {t.get("metric") for t in sec["tile"]}
assert [cfg[k] for k in ("checks_panel_hotkey","boss_panel_hotkey","layout_section_hotkey","hide_all_hotkey","real_bosses_panel_hotkey")]==["F6","F7","F8","F9","F10"]
assert cfg["challenge"]["enabled"] is False
assert cfg["keep_overlay_focus"] is True and cfg["log_enabled"] is False and cfg["boss_locale"] == "auto"
assert not (root/"ds3_layout.toml").exists()
assert {k:cfg[k] for k in ("show_debug","boss_panel_expand_all_regions","boss_panel_visible","checks_panel_expand_all_regions","checks_panel_visible","real_boss_panel_visible")} == {
    k:False for k in ("show_debug","boss_panel_expand_all_regions","boss_panel_visible","checks_panel_expand_all_regions","checks_panel_visible","real_boss_panel_visible")
}
assert (cfg["scale"],cfg["text_size"],cfg["icon_size"],cfg["gray_tint"],cfg["default_layout_section"])==(1.0,18.0,24.0,0.40,"minimalist")
assert cfg["plugins"]=={"enabled":True,"dir":"plugins","disabled":[]}
assert read("Cargo.toml")["workspace"]["default-members"]==["crates/ds3_overlay_dll","crates/ds3_overlay_injector"]
dll_manifest=read("crates/ds3_overlay_dll/Cargo.toml")
assert dll_manifest["features"]=={"default":[],"dev-tools":[]}
batch=(root/"build.bat").read_text(encoding="utf-8")
assert "--features ds3_overlay_dll/dev-tools" in batch
assert "copy layouts\\french_challenge.toml" in batch
app=(root/"crates/ds3_overlay_dll/src/lib.rs").read_text(encoding="utf-8")
assert 'const DEV_TOOLS: bool = cfg!(feature = "dev-tools");' in app
assert 'if DEV_TOOLS {self.key_diagnostic.observe(&self.snapshot);}' in app
assert app.count('self.reader.diagnostic_shop_values(')==1
f6=app.split("                    if DEV_TOOLS {\n",1)[1].split('            if self.plugin_window {',1)[0]
for section in ("Pickup flag diagnostic","Challenge diagnostic","Ring Tracker","Item Tracker"):
    assert f'collapsing_header("{section}"' in f6
assert 'self.reader.diagnostic_shop_values(' in f6
assert app.count('self.reader.diagnostic_gesture(')==1
assert '#[cfg(feature="dev-tools")]\n                        if ui.button("Export boss location diagnostic")' in app
mode=(root/"crates/ds3_overlay_dll/src/randomizer.rs").read_text()
assert all(x in mode for x in ('"Vanilla Checklist"','"Randomizer Checklist"','"Randomized checks unavailable: {e}"'))
assert 'ui.text_wrapped(self.tables.randomizer_status());' in app
assert 'self.hud.pressed(ui,4) { self.open_real_bosses(); }' in app
assert 'self.real_bosses.blind_rows(fr,&self.snapshot,self.tables.bosses())' in app
assert 'let fr=self.tables.language()=="fr";' in app
locale=(root/"crates/ds3_overlay_dll/src/locale.rs").read_text()
tables=(root/"crates/ds3_overlay_dll/src/tables.rs").read_text()
assert all(x in locale for x in ('SteamAPI_ISteamApps_GetCurrentGameLanguage','SteamAPI_GetHSteamUser','appmanifest_374320.acf','UserConfig','MountedConfig','fn overrides_and_fallback','fn scoped_manifest_and_precedence'))
assert 'locale::resolve(requested,false)' in tables and 'locale::resolve(requested,true)' in tables
assert 'self.locale.language,"bosses.toml"' in tables and 'self.locale.language,"regions.toml"' in tables and 'self.locale.language,"checks.toml"' in tables
blind=app.split('            if self.real_window {\n',1)[1].split('            if self.hud.config().show_debug {',1)[0]
assert 'port_panel::Kind::RealBosses' in blind
assert 'ui.text_wrapped(mode);' in blind
assert blind.index('ui.text_wrapped(format!("Real-bosses:')<blind.index('ui.text_wrapped(mode);')<blind.index('ui.separator();')
assert 'if status!=mode' in blind

assert 'row.label.as_deref().unwrap_or("---")' in blind
assert not any(x in blind for x in ('display_place','tooltip','row.flag','row.name','region','scope','catalog('))
assert 'scaling' not in blind.lower()
assert 'sort_blind_rows(&mut rows)' in (root/"crates/ds3_overlay_dll/src/real_bosses.rs").read_text()
real=(root/"crates/ds3_overlay_dll/src/real_bosses.rs").read_text()
assert 'configured(base,cfg.data0_path.as_deref())' in real
assert 'if self.request.vanilla{"Vanilla Real-bosses"}else{"Randomizer Real-bosses"}' in real
assert 'parent()?.join("map").join("mapstudio")' in real
assert 'explicit_events.unwrap_or_else' in real
assert 'auto_discovery_and_overrides' in real
assert 'self.real_bosses.report(&self.snapshot)' in app
assert '("c5250",525001)=>("Twin Princes Lothric and Lorian",' in real
assert '("c5250",525000)=>("Lorian, Elder Prince",' in real
assert next(b for b in bosses[0] if b['flag']==13410830)['name']=='[16] Lorian, Elder Prince | Twin Princes Lothric and Lorian'
assert 'for &entity in encounter.entities' in real
assert 'let done=complete(encounter.flag);' in real
assert 'phase_rows(|flag,entity|' in real
assert 'vanilla_rows(active,self.catalog(fr),|flag|' in real
assert 'unscaled_name(&r.name)' in real
assert 'fn vanilla_25_unscaled_encounters()' in real
assert 'config.startup_panels()' in app
assert 'self.real_bosses.enabled()' not in app
assert 'Kind::RealBosses=>config.real_boss_panel_layout.as_deref()' in (root/"crates/ds3_overlay_dll/src/port_panel.rs").read_text()
assert '#[cfg(feature="dev-tools")]\n                        if ui.button("Export real-bosses diagnostic")' in app
anchors=(root/"companion/ds3_checks_extractor/src/boss_maps.rs").read_text()
assert len(re.findall(r"Encounter\{flag:",anchors))==25
assert sum(len(x.split(",")) for x in re.findall(r"entities:&\[([^\]]+)\]",anchors))==29
identity_pairs={(model,int(npc)):(en,fr) for model,npc,en,fr in re.findall(r'\("(c\d+)",(\d+)\)=>\("([^"]+)","([^"]+)"\)',real)}
encounter_flags={int(flag) for flag in re.findall(r'Encounter\{flag:(\d+),',anchors)}
assert len(identity_pairs)==29 and len(encounter_flags)==25
for table in bosses:
    assert {row["flag"] for row in table}==encounter_flags
    names=[re.sub(r'^\[\d+\] ', '',row["name"]) for row in table]
    assert len(set(names))==25 and all(n and not n.startswith("[") for n in names)
vanilla_code=real.split("fn vanilla_rows(",1)[1].split("fn sources_requested(",1)[0]
assert "for encounter in ENCOUNTERS" in vanilla_code and vanilla_code.count("rows.push(")==1
assert "catalog.bosses.iter().find" in vanilla_code

assert [t for t in layout["section"][1]["tile"] if t.get("key")=="path_of_the_dragon"]==[{"kind":"item","key":"path_of_the_dragon","col":7,"row":3}]

native=(root/"crates/ds3_overlay_dll/src/bosses.rs").read_text(encoding="utf-8")
normal=native.split("pub fn sample_checks(",1)[1].split("pub fn diagnostic_shop_values(",1)[0]
shop=native.split("pub fn diagnostic_shop_values(",1)[1].split("pub fn diagnostic_gesture_flag(",1)[0]
guard=native.split("fn validate_native_controls(",1)[1].split("pub fn sample_checks(",1)[0]
assert normal.count("self.validate_native_controls(m,f,getter)")==2
assert shop.count("self.validate_native_controls(m,f,getter)")==2
assert "BOSSES.iter()" not in normal and "BOSSES.iter()" not in shop
assert "getter.read(m,6000)" in guard and "getter.read(m,6001)" in guard
assert "self.global_words(0,6)" in guard
manifest=read("Cargo.toml")
assert manifest["workspace"]["package"]["version"]=="1.0.0"
assert re.fullmatch(r"(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)",manifest["workspace"]["package"]["version"])
assert manifest["workspace"]["dependencies"]["hudhook"]["version"]=="0.9.3"

assert 'self.reader.diagnostic_gesture(' in f6
assert '#[cfg(feature="dev-tools")]' in f6
assert all(c.get("vanilla_flag")!=6079 and c.get("flag")!=6079 for c in checks[0])
assert all("gesture_flag" not in c for rows in checks for c in rows)
for lot,group in ((62300,[52302,62300]),(62320,[52300,52301,62320,62321]),(55200,[55200,55201])):
    assert group in next(c for c in checks[0] if c.get("lot_id")==lot)["randomizer_lot_groups"]
assert [50902,50903,60910,60911] in next(c for c in checks[0] if c["name"]=="Lift Chamber Key")["randomizer_lot_groups"]
assert [50901,50902,60910,60911] in next(c for c in checks[0] if c["name"]=="Lift Chamber Key")["randomizer_lot_groups"]
assert 'diagnostic_shop_values(self.tables.checks().shop_diagnostic_ids()' in f6
assert 'shop quantity not validated (diagnostic only)' in (root/"crates/ds3_overlay_dll/src/checks.rs").read_text()

assert 'validated shop counter (stock 2)' in (root/"crates/ds3_overlay_dll/src/checks.rs").read_text()
assert 'id==74001090&&grave_quantity_two' in normal
assert 'grave_counter_complete(read(),read())' in normal
assert '1|2=>Some(true)' in native
assert 'grave_quantity_two()' in app

assert 'if DEV_TOOLS && ui.collapsing_header("Region diagnostic (experimental)"' in app
html=(root/"layout_editor.html").read_text(encoding="utf-8")
assert (root/"layout_editor_assets").is_dir()
assert 'layout_editor_assets' not in batch
assert '# checks_extractor_path = "companion/ds3_checks_extractor.exe"' in cfg_text
build_script=(root/"crates/ds3_overlay_dll/build.rs").read_text()
assert 'stage_editor(workspace,destination)' in build_script and 'stage_companion(workspace,destination)' in build_script
assert 'companion_target_dir(destination,&target)?' in build_script
assert 'root.join("companion-build")' in build_script
assert 'out.join("companion-build")' not in build_script
assert 'fn companion_target_uses_short_independent_root()' in build_script
assert '.arg("--target-dir").arg(&nested)' in build_script
assert '.env("CARGO_BUILD_BUILD_DIR",&nested)' in build_script
assert all(x in build_script and x in batch for x in ["ds3_checks_extractor.exe","ds3_checks_extractor.pdb"])
assert read("Cargo.toml")["profile"]["release"]["package"]["ds3_checks_extractor"]=={"debug":1,"strip":"none"}
# Audit each exact source tag and construct a standalone test representative of the Rust bundler.
def inline(m):
    name=m[1]
    content=(root/"layout_editor_assets"/name).read_text(encoding="utf-8")
    return f'<script data-source="{name}">\n{content}\n</script>'
bundled=re.sub(r'<link rel="stylesheet" href="layout_editor_assets/style\.css\?v=\d+" />',lambda _: '<style data-source="style.css">\n'+(root/"layout_editor_assets/style.css").read_text()+'\n</style>',html)
bundled=re.sub(r'<script src="layout_editor_assets/([\w.]+)\?v=\d+"></script>',inline,bundled)
assert 'layout_editor_assets/' not in bundled and bundled.count('<script data-source=')==4
assert not re.search(r'<script[^>]+src=|<link[^>]+rel="stylesheet"',bundled)
assert 'btn-hotkeys' not in bundled and 'hotkey-dialog' not in bundled
assert 'hotkeys.js' not in build_script and not (root/"layout_editor_assets/hotkeys.js").exists()
assert 'a.download = "layout.toml";' in bundled
catalog=(root/"layout_editor_assets/catalog.js").read_text(encoding="utf-8")
# The background reload clears old values at the request boundary and checks worker keys before commit.
randomizer=(root/"crates/ds3_overlay_dll/src/randomizer.rs").read_text()
assert 'Worker::spawn("ds3-checks-reload"' in randomizer and 'request==self.request' in randomizer
assert 'self.mode=self.request.initial_mode()' in randomizer and 'Mode::Loading' in randomizer
assert 'Worker::spawn("ds3-bosses-reload"' in real and 'request==self.request' in real and 'self.maps=None;' in real
assert 'self.reader.update_table_flags' in app
m=re.search(r"window\.LAYOUT_CATALOG = (\[.*?\]);",catalog,re.S)
assert len(json.loads(m[1]))==81
assert "DS3_DEFAULT_LAYOUT" not in catalog and "DS3_DEFAULT_LAYOUT" not in bundled
with tempfile.TemporaryDirectory() as tmp:
    subprocess.run(["node",str(root/"tools/test_layout_editor.cjs"),str(Path(tmp)/"layout.toml"),str(Path(tmp)/"french.toml")],check=True)
    for name,expected in (("layout.toml",layout),("french.toml",french_layout)):
        layout_export=tomllib.loads((Path(tmp)/name).read_text())
        for data in (expected,layout_export):
            for sec in data["section"]:
                for tile in sec["tile"]:
                    if tile.get("label")=="":tile.pop("label")
        assert expected==layout_export, name
print("PASS: shipped TOML, 55 goods + 1 gesture / 56 icons, 19 flags, 25 encounters / 29 phases, 17 checks, 2 presets (61 + 72 tiles), 81-entry catalog, blank editor and import/export.")
