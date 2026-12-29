"""Audit the two diagnostic shop bases against supplied DS3 1.35 Data0 files.
Usage: python tools/check_shop_probe.py vanilla.bdt seed1.bdt seed2.bdt
"""
import sys
from pathlib import Path
from audit_shop import shop

def eligible(rows):
    def valid(id_,flag):
        row=rows.get(id_)
        return row is not None and row[3]==flag and row[5]==1 and row[6]==0 and 0<=row[7]<=3
    result=[]
    if valid(110025,74001020) and valid(119906,74001020):
        if (rows[110025][0],rows[110025][7])==(rows[119906][0],rows[119906][7]):
            result.append(74001020)
    grave=rows.get(110055)
    quantity_two=(grave is not None and grave[3]==74001090 and grave[5]==2
                  and grave[6]==0 and grave[7]==3 and grave[4]==70000100
                  and grave[2]==-1 and grave[0]>=0 and grave[1]>=0)
    if valid(110055,74001090) or quantity_two:result.append(74001090)
    return result

if __name__ == "__main__":
    for path in sys.argv[1:]:
        rows=shop(path)
        assert eligible(rows)==[74001020,74001090],path
        for flag,ids in [(74001020,{110025,119906}),(74001090,{110055})]:
            assert {i for i,r in rows.items() if abs(r[3]-flag)<8}==ids
        mod=dict(rows)
        del mod[119906]
        assert eligible(mod)==[74001090]
        mod=dict(rows)
        r=list(mod[110055]);r[3]+=1;mod[110055]=tuple(r)
        assert eligible(mod)==[74001020]
        print(f"PASS: {Path(path).name}: two unique eligible bases, no adjacent overlapping shop rows")
