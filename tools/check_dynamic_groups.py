"""Reproduce the alpha.4 audit, without Rust or the DS3 process.
python tools/check_dynamic_groups.py vanilla.bdt seed1.bdt seed2.bdt [...]
"""
import sys
import tomllib
from pathlib import Path
from check_randomizer import extract,row_fields,mapping,resolve,root
from audit_shop import shop
from check_shop_probe import eligible

def load(path):
    return {i:row_fields(r) for i,r in extract(Path(path).read_bytes()).items()}

def main(args):
    if len(args)<2:sys.exit(__doc__)
    vanilla=load(args[0])
    checks=tomllib.loads((root/"tables/en/checks.toml").read_text())["check"]
    vflags,vpeers=mapping(vanilla)
    vanilla_shops=eligible(shop(args[0]))
    for c in checks:
        assert resolve(c,vflags,vpeers,vanilla_shops)[0]==c.get("gesture_flag",c.get("shop_flag",c.get("vanilla_flag")))
        if "continuation_end" not in c:continue
        group=sorted([c["lot_id"]]+c.get("related_lot_ids",[]))
        end=c["continuation_end"]
        assert group==list(range(group[0],group[-1]+1))
        assert group==sorted(vpeers[c["vanilla_flag"]])
        assert all(i not in vanilla for i in range(group[-1]+1,end+1))
        assert group[-1]<end<=group[0]+7
    print("PASS: all continuation intervals contain no preexisting vanilla rows")
    for p in args:
        rows=load(p)
        flags,peers=mapping(rows)
        shops=shop(p)
        results=[(c,*resolve(c,flags,peers,eligible(shops))) for c in checks]
        known=[f for _,f,_ in results if f is not None]
        assert len(known)==len(set(known))
        print(f"{Path(p).name}: {len(rows)} rows; {len(flags)} positive flags; {len(known)}/{len(checks)} candidates")
        for c,f,reason in results:
            if f is None or reason=="dynamic contiguous candidate":
                print(f"  {c['name']}: {f} ({reason})")
        for i,row in sorted(shops.items()):
            if i in (110025,110055,119906):
                print("  Shop diagnostic",i,row)
    c={"lot_id":10,"vanilla_flag":54000050,"continuation_end":17}
    def fake(rows,check=c):
        flags=dict(rows)
        peers={}
        for i,f in flags.items():peers.setdefault(f,[]).append(i)
        return resolve(check,flags,peers)[0]
    assert fake([(10,54000050),(11,54000050)])==54000050
    for bad in ([(10,54000050),(12,54000050)],
                [(10,54000050),(11,54000050),(99,54000050)],
                [(10,54000030),(11,54000030)],
                [(11,54000050),(12,54000050)],
                [(i,54000050) for i in range(10,19)]):
        assert fake(bad) is None,bad
    print("PASS: rejects gaps, unrelated peers, changed shared flag, missing anchor, and overrun")

if __name__=="__main__":
    main(sys.argv[1:])
