"""Diagnostic only; compare shop rows for the two vanilla key locations.
Usage: python tools/audit_shop.py vanilla/Data0.bdt randomized/Data0.bdt
Never turn a raw shop EventFlag into a boolean pickup flag.
"""
import struct
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"companion/ds3_checks_extractor"))
from reference import extract_member, require, unpack

def shop(path):
    b=extract_member(Path(path).read_bytes(),"ShopLineupParam.param")
    count=unpack("<H",b,10)
    start,end,ty=unpack("<Q",b,48),unpack("<I",b,0),unpack("<Q",b,16)
    require(b[12:16]==bytes(4) and b[44:48]==b"\0\x85\7\0" and
            count>0 and start==64+count*24 and end==start+count*36 and
            end<=ty and b[ty:ty+17]==b"SHOP_LINEUP_PARAM","Unsupported shop layout")
    rows={}
    offsets=set()
    for i in range(count):
        id_,_,o,_=struct.unpack_from("<iIQQ",b,64+24*i)
        require(id_>=0 and id_ not in rows and start<=o<end and
                (o-start)%36==0 and o not in offsets,"Invalid shop row")
        offsets.add(o)
        rows[id_]=struct.unpack_from("<iiiiihBB",b,o)
    return rows

if __name__=="__main__":
    if len(sys.argv)!=3:sys.exit(__doc__)
    vanilla,randomized=map(shop,sys.argv[1:])
    print("Row | equipId, value, mtrlId, eventFlag, qwcId, sellQuantity, shopType, equipType")
    for id_,row in sorted(vanilla.items()):
        if row[-1]==3 and row[0] in (2009,2013):
            print(id_, "vanilla",row, "randomized",randomized.get(id_))
