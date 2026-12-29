"""Audit alpha.5 against user-provided seed files (not distributed).
Usage: python tools/check_key_items_phases.py spoiler.txt Data0.bdt randomizer.zip
No spoiler location output.
"""
import re,sys,tomllib,zipfile
from pathlib import Path
from check_randomizer import extract,row_fields,mapping,resolve,root
from check_shop_probe import eligible
from audit_shop import shop
from check_real_bosses import msb,dcx,refs

log=Path(sys.argv[1]).read_text(encoding="utf-8-sig")
hints=log.split("-- Hints for key items:",1)[1].split("-- Hints for quest items:",1)[0].strip().splitlines()
assert len(hints)==18
expected={line.split(": ",1)[0] for line in hints}-{"Path of the Dragon"}
assert len(expected)==17
en=tomllib.loads((root/"tables/en/checks.toml").read_text())["check"]
fr=tomllib.loads((root/"tables/fr/checks.toml").read_text())["check"]
assert {c["name"] for c in en}==expected
r=extract(Path(sys.argv[2]).read_bytes())
flags,peers=mapping({i:row_fields(row) for i,row in r.items()})
shops=eligible(shop(sys.argv[2]))
for checks in (en,fr):
    resolved=[resolve(c,flags,peers,shops)[0] for c in checks]
    assert len(resolved)==17 and None not in resolved and len(set(resolved))==17
print("PASS: 17/17 selected major-key locations match spoiler hints; all resolve uniquely in both locales.")

placements=log.split("-- Boss placements",1)[1].split("-- Miniboss placements",1)[0]
lines=re.findall(r"^Replacing .*? \(#(\d+)\).*?: (.*?) \(#\d+\) from .*?$",placements,re.M)
assert len(lines)==29 and len({int(entity) for entity,_ in lines})==29
names=dict((int(entity),name) for entity,name in lines)
anchors=re.findall(r'Encounter\{flag:(\d+),entities:&\[([^\]]+)\],map:"([^"]+)"\}',(root/"companion/ds3_checks_extractor/src/boss_maps.rs").read_text())
pairs=re.findall(r'\("(c\d+)",(\d+)\)=>\("([^"]+)","([^"]+)"\)',(root/"crates/ds3_overlay_dll/src/real_bosses.rs").read_text())
labels={(model,int(npc)):en for model,npc,en,_ in pairs}
aliases={"Lords of Cinder":"Soul of Cinder","Consumed King Oceiros":"Oceiros, the Consumed King","Champion's Gravetender and Gravetender Greatwolf":"Champion's Gravetender & Gravetender Greatwolf"}
# Display-only aliases requested in alpha.5.1; spoiler labels remain unchanged.
aliases.update({
    "Lothric, Younger Prince":"Twin Princes Lothric and Lorian",
    "Demon Prince":"Demon in Pain & Demon from Below | Demon Prince",
    "Blackflame Friede":"Father Ariandel and Friede | Blackflame Friede",
    "Slave Knight Gael 1":"Slave Knight Gael P1",
    "Slave Knight Gael 2":"Slave Knight Gael P2",
})

seen=set();count=0
with zipfile.ZipFile(sys.argv[3]) as z:
    for mapname in sorted({m for _,_,m in anchors}):
        entries=[(int(f),[int(e) for e in ids.split(",")]) for f,ids,m in anchors if m==mapname]
        enemies=msb(dcx(z.read(f"map/mapstudio/{mapname}.msb.dcx")),{e for _,ids in entries for e in ids})
        event=refs(dcx(z.read(f"event/{mapname}.emevd.dcx")))
        for flag,ids in entries:
            assert flag in event and all(id_ in event for id_ in ids)
            for id_ in ids:
                model,npc,_=enemies[id_]
                assert labels[model,npc]==aliases.get(names[id_],names[id_]),(id_,labels[model,npc],names[id_])
                seen.add(id_);count+=1
assert count==29 and seen==names.keys()
sizes=[len(ids.split(",")) for _,ids,_ in anchors]
assert sizes.count(1)==21 and sizes.count(2)==4 and sum(sizes)==29
assert sum(sizes[:])==29
print("PASS: 29/29 individual identities agree with spoiler placements; 21 single and 4 double encounters.")
