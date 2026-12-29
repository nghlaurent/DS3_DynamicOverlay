"""Import user-supplied PNGs using an explicit item-to-icon CSV (Python 3.11+).
No downloads, game file changes, or invented icon IDs.
"""
import argparse
import csv
import hashlib
import io
import json
from pathlib import Path
import re
import shutil
import struct
import tomllib

ROOT = Path(__file__).resolve().parents[1]
GOODS_PREFIX = 0x40000000

def integer(s):
    s = str(s).strip()
    return int(s, 16 if s.lower().startswith("0x") else 10)

def item_rows(path):
    data = tomllib.loads(path.read_text(encoding="utf-8-sig"))
    result = {}
    for group in data["groups"]:
        for row in group["items"]:
            raw = row["id"]
            if not isinstance(raw, int) or not GOODS_PREFIX <= raw < 0x50000000:
                raise ValueError(f"Unsupported goods ID: {raw!r}")
            if raw in result:
                raise ValueError(f"Duplicate goods ID {raw:#x}")
            key = row.get("key")
            if key is not None and (not isinstance(key, str) or not re.fullmatch(r"[a-z][a-z0-9_-]{0,119}", key)):
                raise ValueError(f"Invalid goods key: {key!r}")
            filename = row.get("file", f"{key}.png" if key else f"0x{raw:08X}.png")
            if not isinstance(filename, str) or not re.fullmatch(r"[a-zA-Z0-9_.-]{1,120}[.]png", filename) or filename[:-4] in (".", ".."):
                raise ValueError(f"Unsafe registry PNG filename: {filename!r}")
            result[raw] = row["name"], filename
    return result

def mappings(path, id_col, icon_col, mode):
    data = path.read_text(encoding="utf-8-sig")
    dialect = csv.Sniffer().sniff(data[:8192], delimiters=",;\t")
    reader = csv.DictReader(io.StringIO(data), dialect=dialect)
    if not reader.fieldnames or id_col not in reader.fieldnames or icon_col not in reader.fieldnames:
        raise ValueError(f"Expected CSV columns {id_col!r}, {icon_col!r}; got {reader.fieldnames}")
    result = {}
    for row in reader:
        raw = integer(row[id_col])
        if mode == "param":
            if not 0 <= raw < 0x10000000:
                raise ValueError(f"Not a parameter row ID: {raw}")
            raw += GOODS_PREFIX
        elif not GOODS_PREFIX <= raw < 0x50000000:
            raise ValueError(f"Not an encoded goods ID: {raw}")
        if not str(row[icon_col] or "").strip():
            continue
        icon = integer(row[icon_col])
        if not 0 <= icon <= 65535:
            raise ValueError(f"Invalid iconId {icon} for {raw:#x}")
        if raw in result and result[raw] != icon:
            raise ValueError(f"Conflicting iconId for {raw:#x}")
        result[raw] = icon
    return result

def inspect_png(path):
    # Basic structure / bounds checks; the Rust image decoder performs actual decoding.
    if path.stat().st_size > 16 * 1024 * 1024:
        raise ValueError("PNG exceeds 16 MiB")
    with path.open("rb") as f:
        head = f.read(24)
    if len(head) != 24 or head[:8] != b"\x89PNG\r\n\x1a\n" or head[8:16] != b"\x00\x00\x00\x0dIHDR":
        raise ValueError("Invalid PNG header")
    w, h = struct.unpack(">II", head[16:24])
    if not 1 <= w <= 4096 or not 1 <= h <= 4096:
        raise ValueError(f"PNG dimensions outside 1–4096: {w}x{h}")
    return w, h

def import_icons(args):
    rows = item_rows(args.items)
    mapping = mappings(args.csv, args.id_column, args.icon_column, args.id_mode)
    index = {}
    for p in args.png_dir.rglob("*"):
        if p.is_file() and p.suffix.lower() == ".png":
            index.setdefault(p.name.casefold(), []).append(p)
    report = []
    for raw, (name, filename_out) in rows.items():
        key = f"0x{raw:08X}"
        record = {"item": name, "item_id": key, "param_id": raw-GOODS_PREFIX}
        output = args.output / filename_out
        icon = mapping.get(raw)
        record["icon_id"] = icon
        record["output_file"] = filename_out
        if icon is None or icon == 0:
            record["status"] = "missing_mapping"
        else:
            filename = args.pattern.format(icon_id=icon)
            if Path(filename).name != filename or not re.fullmatch(r"[a-zA-Z0-9_.-]+[.]png", filename, re.I):
                raise ValueError(f"Unsafe PNG filename: {filename}")
            found = index.get(filename.casefold(), [])
            if len(found) != 1:
                record["status"] = "missing_png" if not found else "ambiguous_png"
                record["expected"] = filename
                record["matches"] = [str(p) for p in found]
            else:
                p = found[0]
                try:
                    record["dimensions"] = inspect_png(p)
                except (ValueError, OSError) as exc:
                    record["status"] = "invalid_png"
                    record["error"] = str(exc)
                else:
                    record["source"] = str(p)
                    record["sha256"] = hashlib.sha256(p.read_bytes()).hexdigest()
                    if output.exists():
                        old = hashlib.sha256(output.read_bytes()).hexdigest()
                        record["status"] = "already_present" if old == record["sha256"] else "existing_conflict"
                    elif args.apply:
                        args.output.mkdir(parents=True, exist_ok=True)
                        # Exclusive creation protects existing personal icons.
                        with p.open("rb") as src, output.open("xb") as dst:
                            shutil.copyfileobj(src, dst)
                        record["status"] = "imported"
                    else:
                        record["status"] = "ready"
        report.append(record)
        print(f"{record['status']:18} {key} {name} (iconId={icon})")
    success = {"ready", "imported", "already_present"}
    n = sum(r["status"] in success for r in report)
    print(f"\n{n}/{len(report)} ready or present. Mode: {'apply' if args.apply else 'dry-run'}")
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        args.report.write_text(json.dumps(report, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")
    return 0 if n == len(report) else 2

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--csv", type=Path, required=True, help="User-provided EquipParamGoods CSV or explicit item/icon mapping")
    parser.add_argument("--png-dir", type=Path, required=True)
    parser.add_argument("--items", type=Path, default=ROOT/"tables"/"goods.toml")
    parser.add_argument("--output", type=Path, default=ROOT/"assets"/"icons")
    parser.add_argument("--id-column", default="ID")
    parser.add_argument("--icon-column", default="iconId")
    parser.add_argument("--id-mode", choices=("param", "raw"), default="param")
    parser.add_argument("--pattern", default="{icon_id}.png", help="Exact PNG filename pattern, e.g. icon_{icon_id:05d}.png")
    parser.add_argument("--report", type=Path)
    parser.add_argument("--apply", action="store_true", help="Copy icons; default is dry-run")
    args = parser.parse_args()
    if not args.png_dir.is_dir():
        parser.error("--png-dir must be a directory")
    try:
        return import_icons(args)
    except (ValueError, OSError, csv.Error, KeyError) as exc:
        parser.exit(1, f"ERROR: {exc}\n")

if __name__ == "__main__":
    raise SystemExit(main())
