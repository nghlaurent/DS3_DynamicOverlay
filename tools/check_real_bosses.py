"""Independent MSB3/EMEVD audit from supplied randomizer ZIP. No game files included.
Usage: python tools/check_real_bosses.py randomizer.zip
Checks binary structure and exact identity pairs; not a Rust or gameplay test.
"""
import re, struct, sys, tomllib, zipfile, zlib
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def unpack(b,fmt,o): return struct.unpack_from("<"+fmt,b,o)
def text(b,o):
    assert 0<=o<len(b) and o%2==0
    e=o
    while e+2<=len(b) and b[e:e+2]!=b"\0\0" and e-o<512:e+=2
    assert b[e:e+2]==b"\0\0"
    return b[o:e].decode("utf-16le")
def dcx(raw):
    assert raw[:4]==b"DCX\0" and struct.unpack_from(">5I",raw,4)==(0x10000,0x18,0x24,0x44,0x4c)
    assert raw[24:28]==b"DCS\0" and raw[36:44]==b"DCP\0DFLT" and raw[68:72]==b"DCA\0"
    size,compressed=struct.unpack_from(">II",raw,28)
    assert 0<size<=32*1024*1024 and 76+compressed<=len(raw)
    dec=zlib.decompressobj();b=dec.decompress(raw[76:76+compressed],size+1)
    assert len(b)==size and dec.eof
    return b
def msb(b,wanted):
    assert b[:16]==b"MSB \x01\x00\x00\x00\x10\x00\x00\x00\x00\x00\x01\xff"
    sections={};pos=16
    for _ in range(8):
        if not pos:break
        _,n,name=unpack(b,"IIQ",pos);assert 0<n<=100000
        o=unpack(b,f"{n}Q",pos+16);end=o[-1] or len(b)
        assert pos+16+n*8<=name<end<=len(b)
        assert all(name<x<end for x in o[:-1])
        assert all(a<c for a,c in zip(o[:-2],o[1:-1]))
        sections[text(b[:end],name)]=[b[a:c] for a,c in zip(o[:-1],(*o[1:-1],end))]
        pos=o[-1]
    assert not pos
    models=sections["MODEL_PARAM_ST"];out={}
    for p in sections["PARTS_PARAM_ST"]:
        if unpack(p,"I",8)[0]!=2:continue
        base,ty=unpack(p,"QQ",0xb0);assert base>=0xd0
        entity=unpack(p,"I",base)[0]
        if entity not in wanted:continue
        idx=unpack(p,"I",16)[0];m=models[idx]
        model=text(m,unpack(m,"Q",0)[0])
        assert re.fullmatch(r"c[0-9]{4}",model)
        assert base+4<=ty<=len(p)-16
        think,npc=unpack(p,"II",ty+8)
        assert entity not in out
        out[entity]=(model,npc,think)
    return out
def refs(b):
    assert b[:12]==b"EVD\0\x00\xff\x01\x00\xcd\x00\x00\x00" and unpack(b,"I",12)[0]==len(b)
    n,start=unpack(b,"QQ",0x20);ln,base=unpack(b,"QQ",0x70)
    assert n<=100000 and start>=0x90 and start+n*32<=base and base+ln<=len(b)
    found=set()
    for i in range(n):
        _,_,sz,off,_=unpack(b,"IIQQQ",start+i*32)
        if sz:
            assert off+sz<=ln
            found.update(unpack(b,f"{sz//4}I",base+off))
    return found
def main():
    anchors=re.findall(r'Encounter\{flag:(\d+),entities:&\[([^\]]+)\],map:"([^"]+)"\}',(ROOT/"companion/ds3_checks_extractor/src/boss_maps.rs").read_text())
    pairs=re.findall(r'\("(c\d+)",(\d+)\)=>\("([^"]+)","([^"]+)"\)',(ROOT/"crates/ds3_overlay_dll/src/real_bosses.rs").read_text())
    labels={(model,int(npc)):en for model,npc,en,_ in pairs}
    assert len(labels)==29 and len(anchors)==25 and len({f for f,_,_ in anchors})==25
    assert {int(f) for f,_,_ in anchors}=={r["flag"] for r in tomllib.loads((ROOT/"tables/en/bosses.toml").read_text())["bosses"]}
    total=0;mapped=0
    with zipfile.ZipFile(sys.argv[1]) as z:
        for name in sorted({m for _,_,m in anchors}):
            entries=[(int(f),[int(e) for e in ids.split(",")]) for f,ids,m in anchors if m==name]
            enemies=msb(dcx(z.read(f"map/mapstudio/{name}.msb.dcx")),{e for _,ids in entries for e in ids})
            event=refs(dcx(z.read(f"event/{name}.emevd.dcx")))
            for f,ids in entries:
                assert f in event and all(e in event for e in ids)
                values=[enemies[e] for e in ids]
                names=[labels.get((model,npc)) for model,npc,_ in values]
                print(f"{f}: {list(zip(ids,values,names))}")
                total+=len(ids);mapped+=all(n is not None for n in names)
    print(f"{mapped}/25 encounter identities, {total}/29 entity references")
    assert mapped==25 and total==29
if __name__=="__main__":main()
