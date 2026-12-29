"""Independent sample audit; not a substitute for Rust or live tests.
python tools/check_randomizer.py vanilla.csv randomized.bdt randomized.csv
"""
import collections
import csv
import sys
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / "companion/ds3_checks_extractor"))
from reference import extract, row_fields
from check_shop_probe import eligible
from audit_shop import shop


def table(path):
    with open(path, encoding="utf-8-sig", newline="") as f:
        sample = f.read(10000)
        f.seek(0)
        return {int(r["ID"]): r for r in csv.DictReader(f, delimiter=";" if sample.count(";") > sample.count(",") else ",")}


def mapping(rows):
    flags = {i: int(r["getItemFlagId"]) for i, r in rows.items() if int(r["getItemFlagId"]) > 0}
    peers = collections.defaultdict(list)
    for lot, flag in flags.items():
        peers[flag].append(lot)
    return flags, peers


def resolve(check, flags, peers, shop_ids=()):
    if "gesture_flag" in check:
        return check["gesture_flag"], "gesture mapping (runtime consensus required)"
    if "shop_flag" in check:
        flag = check["shop_flag"]
        return (flag, "validated shop flag") if flag in shop_ids else (None, "shop rows unavailable or mismatched")
    lot = check.get("lot_id")
    flag = flags.get(lot)
    if lot is None:
        return None, "no verified lot"
    original = check.get("vanilla_flag")
    declared = sorted([lot] + check.get("related_lot_ids", []))
    end = check.get("continuation_end")
    actual = sorted(peers.get(original, []))
    if (original is not None and 50_000_000 <= original < 60_000_000 and end is not None
            and declared == list(range(declared[0], declared[-1]+1))
            and declared[-1] < end <= declared[0]+7
            and len(actual)>len(declared) and actual[:len(declared)]==declared
            and actual[-1]<=end
            and actual==list(range(actual[0],actual[-1]+1))):
        return original, "dynamic contiguous candidate"
    if original is not None and 50_000_000 <= original < 60_000_000 and flag in (None, original):
        if any(sorted(peers.get(original, [])) == sorted(group) for group in check.get("randomizer_lot_groups", [])):
            return original, "audited variant"
    if flag is None:
        return None, "lot missing or no positive flag"
    if not 50_000_000 <= flag < 60_000_000:
        return None, "unsupported pickup flag"
    if sorted(peers[flag]) != sorted([lot] + check.get("related_lot_ids", [])):
        return None, "shared or changed lot group"
    return flag, "candidate"


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    vanilla = table(sys.argv[1])
    randomized = {i: row_fields(row) for i, row in extract(Path(sys.argv[2]).read_bytes()).items()}
    reference = table(sys.argv[3])
    assert randomized.keys() == reference.keys()
    assert all(int(reference[i][key]) == val for i, row in randomized.items() for key, val in row.items())
    print(f"PASS: {len(randomized)} randomized rows, {len(randomized) * 52} matching numeric fields")
    checks = tomllib.loads((root / "tables/en/checks.toml").read_text())["check"]
    vflags, vpeers = mapping(vanilla)
    rflags, rpeers = mapping(randomized)
    shop_ids = eligible(shop(sys.argv[2]))
    results = []
    for c in checks:
        flag, _ = resolve(c, vflags, vpeers, (74001090,74001020))
        assert flag == c.get("gesture_flag",c.get("shop_flag", c.get("vanilla_flag"))), c
        flag, reason = resolve(c, rflags, rpeers, shop_ids)
        results.append(flag)
        print(f"{c['name']}: {flag if flag is not None else reason}")
    known = [f for f in results if f is not None]
    assert len(known) == len(set(known))
    print(f"PASS: vanilla {sum('vanilla_flag' in c or 'shop_flag' in c or 'gesture_flag' in c for c in checks)}/{len(checks)} candidates; randomized {len(known)}/{len(checks)} candidates")
