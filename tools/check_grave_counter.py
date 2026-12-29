"""Replay the four alpha.3 user exports and audit the matching Data0 independently.
Usage: python tools/check_grave_counter.py diagnostic_dir Data0.bdt
The user logs and game data are not included in the release.
"""
import re
import sys
from pathlib import Path
from check_shop_probe import eligible
from audit_shop import shop

directory=Path(sys.argv[1])
rows=shop(sys.argv[2])
assert rows[110055]==(294,1500,-1,74001090,70000100,2,0,3)
assert {i for i,r in rows.items() if 74001082<=r[3]<=74001097}=={110055}
assert eligible(rows)==[74001020,74001090]
for index,value in [(5,3),(7,2),(4,70000101),(2,0),(3,74001091)]:
    altered=dict(rows)
    row=list(rows[110055]);row[index]=value;altered[110055]=tuple(row)
    assert eligible(altered)==[74001020]
def decode(a,b):
    if a is None or a!=b or len(a)!=8 or None in a:
        return None
    n=sum(int(bit)<<i for i,bit in enumerate(a))
    return n!=0 if n in (0,1,2) else None

baseline=None
previous_igt=-1
for stage,value,state in zip(('00_before','01_purchase','02_purchase','03_reload'),(0,1,2,2),(False,True,True,True)):
    path=directory/f'grave_{stage}.txt'
    log=path.read_text(encoding='utf-8-sig')
    assert 'Native controls 6000/6001 matched; two samples compared.' in log
    assert 'Shop probe context: save slot Some(1), NG Some(0)' in log
    igt=int(re.search(r'Shop probe context: .* IGT Some\((\d+)\)',log)[1])
    assert igt>previous_igt;previous_igt=igt
    assert 'row 110055 equip_id 294 equip_type 3 value 1500 mtrl_id -1 event_flag 74001090 qwc_id 70000100 sell_quantity 2 shop_type 0' in log
    m=re.search(r'^base 74001090: ascending bits \[(.*?)\] \| LSB-first Some\((\d+)\)',log,re.M)
    bits=tuple({'Some(true)':True,'Some(false)':False,'None':None}[x] for x in m[1].split(', '))
    assert int(m[2])==value and decode(bits,bits)==state
    assert 'base 74001020: ascending bits ['+', '.join(['Some(false)']*8)+'] | LSB-first Some(0)' in log
    checks=re.findall(r'^(.+?) \| lot .*? \| effective Some\((\d+)\) \| .*? \| state Some\((true|false)\)',log,re.M)
    assert len(checks)==22 and len({f for _,f,_ in checks})==22
    if baseline is None:baseline=checks
    assert checks==baseline
    # This is a historical alpha.4 replay; alpha.5 default tables have 17
    # entries and no Grave Key, so do not compare against the current tables.
    print(f'PASS: {path.name}: value {value}, Grave completed {state}; aggregate {sum(s=="true" for _,_,s in checks)+int(state)}/23; other 22 checks unchanged')
assert decode((True,True)+ (False,)*6,(True,True)+(False,)*6) is None
assert decode((False,)*8,(True,)+(False,)*7) is None
assert decode((None,)+(False,)*7,(None,)+(False,)*7) is None
print('PASS: unverified metadata, unknown/unstable/out-of-range states rejected; Data0 shop window has no other row.')
