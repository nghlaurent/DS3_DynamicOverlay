"""Verify the eight alpha.5 user diagnostic logs (not shipped).
Usage: python tools/check_shop_diagnostics.py DIRECTORY
"""
import re
import sys
from pathlib import Path

directory = Path(sys.argv[1])
for prefix, slot in (("", 1), ("rando_", 2)):
    baseline = None
    for stage, expected in zip(("00_before", "01_tower", "02_grave", "03_reload"),
                               ((0,0), (1,0), (1,1), (1,1))):
        path = directory / f"{prefix}shop_{stage}.txt"
        log = path.read_text(encoding="utf-8-sig")
        assert "Native controls matched; two samples compared." in log
        assert f"save slot Some({slot}), NG Some(0)" in log
        for flag, value in zip((74001020,74001090), expected):
            bits = ", ".join(["Some(true)" if value else "Some(false)"] + ["Some(false)"]*7)
            assert f"base {flag}: ascending bits [{bits}] | LSB-first Some({value}) | MSB-first Some({128*value})" in log
        checks = re.findall(r"^(.+?) \| lot .*? \| effective Some\((\d+)\) \| .*? \| state Some\((true|false)\)", log, re.M)
        assert len(checks) == 21 and sum(s == "true" for _, _, s in checks) == 1
        if baseline is None:
            baseline = checks
        assert checks == baseline
        print(f"PASS: {path.name}: shop bases {expected}; other 21 checks unchanged")
