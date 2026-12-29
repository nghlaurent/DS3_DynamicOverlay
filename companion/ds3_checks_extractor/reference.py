"""Independent, read-only DS3 1.35 extractor. Requires cryptography.
Usage: python reference.py Data0.bdt lot_flags.toml item_lots.csv
"""
import csv
import struct
import sys
import zlib
from pathlib import Path
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

KEY = b"ds3#jn/8_7(rsY9pg55GFN7VFL#+3n/)"
MAX = 128 * 1024 * 1024


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unpack(fmt, data, offset):
    return struct.unpack_from(fmt, data, offset)[0]


def extract_member(data, member):
    require(len(data) <= MAX, "Input too large")
    if not data.startswith((b"DCX\0", b"BND4")):
        require(len(data) >= 32 and len(data) % 16 == 0, "Invalid AES input")
        decryptor = Cipher(algorithms.AES(KEY), modes.CBC(data[:16])).decryptor()
        data = decryptor.update(data[16:]) + decryptor.finalize()
    if not data.startswith(b"BND4"):
        require(data[:4] == b"DCX\0" and
                struct.unpack_from(">5I", data, 4) == (0x10000, 0x18, 0x24, 0x44, 0x4c)
                and data[24:28] == b"DCS\0" and data[36:44] == b"DCP\0DFLT"
                and data[68:72] == b"DCA\0" and unpack(">I", data, 72) == 8,
                "Unsupported DCX")
        size, compressed = struct.unpack_from(">II", data, 28)
        require(0 < size <= MAX and 76 + compressed <= len(data), "Invalid DCX lengths")
        dec = zlib.decompressobj()
        data = dec.decompress(data[76:76 + compressed], size + 1)
        require(len(data) == size and dec.eof, "Invalid DCX stream")
    require(data[:4] == b"BND4" and data[8:12] == b"\0\0\1\0"
            and unpack("<Q", data, 16) == 64 and data[24:32] == b"01350000"
            and unpack("<Q", data, 32) == 36 and data[48:52] == b"\1\x74\4\0",
            "Unsupported BND4")
    count = unpack("<I", data, 12)
    names_start, names_end = 64 + count * 36, unpack("<Q", data, 40)
    require(0 < count <= 4096 and names_start <= names_end <= len(data), "Invalid BND size")
    found = None
    for j in range(count):
        flag, _, stored, raw, off, _, name = struct.unpack_from("<IiQQIII", data, 64 + 36 * j)
        require(names_start <= name < names_end and name % 2 == 0, "Invalid BND name")
        end = name
        while end + 2 <= names_end and end - name < 4096 and data[end:end + 2] != b"\0\0":
            end += 2
        require(end + 2 <= names_end and data[end:end + 2] == b"\0\0", "Unterminated BND name")
        filename = data[name:end].decode("utf-16le").replace("\\", "/").rsplit("/", 1)[-1]
        if filename.lower() == member.lower():
            require(found is None and flag == 0x40 and stored == raw
                    and off >= names_end and off + stored <= len(data), "Unsupported PARAM member")
            found = data[off:off + stored]
    require(found is not None, f"Missing {member}")
    return found


def extract(data):
    data = extract_member(data, "ItemLotParam.param")
    require(data[12:16] == bytes(4) and data[44:48] == b"\0\x85\7\0", "Unknown PARAM header")
    count = unpack("<H", data, 10)
    start, end, ty = unpack("<Q", data, 48), unpack("<I", data, 0), unpack("<Q", data, 16)
    require(count > 0 and start == 64 + count * 24 and end == start + count * 152
            and end <= ty and data[ty:ty + 16] == b"ITEMLOT_PARAM_ST", "Invalid PARAM layout")
    rows, offsets = {}, set()
    for j in range(count):
        id_, _, offset, _ = struct.unpack_from("<iIQQ", data, 64 + 24 * j)
        require(id_ >= 0 and id_ not in rows and start <= offset < end
                and (offset - start) % 152 == 0 and offset not in offsets, "Invalid/duplicate row")
        rows[id_] = data[offset:offset + 152]
        offsets.add(offset)
    return dict(sorted(rows.items()))


def row_fields(row):
    fields = {"getItemFlagId": unpack("<i", row, 128),
              "cumulateNumFlagId": unpack("<i", row, 132),
              "cumulateNumMax": row[136], "LotItemRarity": row[137]}
    for i in range(8):
        j = i + 1
        for key, fmt, offset in (
            (f"ItemLotId{j}", "<i", i * 4),
            (f"LotItemCategory{j:02}", "<I", 32 + i * 4),
            (f"LotItemBasePoint{j:02}", "<H", 64 + i * 2),
            (f"cumulateLotPoint{j:02}", "<H", 80 + i * 2),
            (f"GetItemFlagId{j:02}", "<i", 96 + i * 4),
            (f"LotItemNum{j}", "<B", 138 + i),
        ):
            fields[key] = unpack(fmt, row, offset)
    return fields


def main(args):
    require(len(args) == 3, "Usage: reference.py Data0.bdt new_lot_flags.toml new_item_lots.csv")
    source, flags, audit = map(Path, args)
    require(not flags.exists() and not audit.exists() and flags.resolve() != audit.resolve(),
            "Output exists or identical paths")
    with source.open("rb") as f:
        rows = extract(f.read(MAX + 1))
    records = {id_: row_fields(row) for id_, row in rows.items()}
    positive = {id_: r["getItemFlagId"] for id_, r in records.items() if r["getItemFlagId"] > 0}
    columns = ["ID", "getItemFlagId"]
    for i in range(1, 9):
        columns.extend((f"ItemLotId{i}", f"LotItemCategory{i:02}",
                        f"LotItemBasePoint{i:02}", f"GetItemFlagId{i:02}", f"LotItemNum{i}"))
    with flags.open("x", encoding="utf-8", newline="\n") as f:
        f.write("# DS3 ItemLotParam: positive row-level getItemFlagId only.\n"
                "# Raw extraction, not proof of pickup semantics; duplicates may occur.\n[item_lots]\n")
        for id_, flag in positive.items():
            f.write(f"{id_} = {flag}\n")
    with audit.open("x", encoding="utf-8", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=columns, extrasaction="ignore", lineterminator="\n")
        writer.writeheader()
        for id_, row in records.items():
            writer.writerow({"ID": id_, **row})
    print(f"Extracted {len(rows)} ItemLotParam rows. Positive row flags: {len(positive)}.")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (ValueError, OSError, struct.error, zlib.error, UnicodeError) as exc:
        sys.exit(f"DS3 extraction failed: {exc}")
