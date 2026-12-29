//! Narrow DS3 MSB3/EMEVD reader: fixed encounter anchors, no memory access.
use std::{collections::{BTreeMap,BTreeSet}, fs, io::Read, path::{Path,PathBuf}, time::SystemTime};
use flate2::read::ZlibDecoder;
type R<T>=Result<T,String>;
const MAX:usize=32*1024*1024;
#[derive(Clone,Copy,Debug)]
pub struct Encounter {pub flag:u32,pub entities:&'static [u32],pub map:&'static str}
pub const ENCOUNTERS:&[Encounter]=&[
    Encounter{flag:14000800,entities:&[4000800],map:"m40_00_00_00"},
    Encounter{flag:13000800,entities:&[3000800],map:"m30_00_00_00"},
    Encounter{flag:13000890,entities:&[3000899],map:"m30_00_00_00"},
    Encounter{flag:13100800,entities:&[3100800],map:"m31_00_00_00"},
    Encounter{flag:13300850,entities:&[3300850],map:"m33_00_00_00"},
    Encounter{flag:13500800,entities:&[3500800],map:"m35_00_00_00"},
    Encounter{flag:13300800,entities:&[3300801],map:"m33_00_00_00"},
    Encounter{flag:13800800,entities:&[3800800],map:"m38_00_00_00"},
    Encounter{flag:13800830,entities:&[3800830],map:"m38_00_00_00"},
    Encounter{flag:13700850,entities:&[3700850],map:"m37_00_00_00"},
    Encounter{flag:13700800,entities:&[3700800],map:"m37_00_00_00"},
    Encounter{flag:13900800,entities:&[3900800],map:"m39_00_00_00"},
    Encounter{flag:13010800,entities:&[3010800],map:"m30_01_00_00"},
    Encounter{flag:13000830,entities:&[3000830],map:"m30_00_00_00"},
    Encounter{flag:14000830,entities:&[4000830],map:"m40_00_00_00"},
    Encounter{flag:13410830,entities:&[3410830, 3410832],map:"m34_01_00_00"},
    Encounter{flag:13200800,entities:&[3200800],map:"m32_00_00_00"},
    Encounter{flag:13200850,entities:&[3200850, 3200851],map:"m32_00_00_00"},
    Encounter{flag:14100800,entities:&[4100800],map:"m41_00_00_00"},
    Encounter{flag:14500800,entities:&[4500801, 4500800],map:"m45_00_00_00"},
    Encounter{flag:14500860,entities:&[4500860],map:"m45_00_00_00"},
    Encounter{flag:15000800,entities:&[5000801],map:"m50_00_00_00"},
    Encounter{flag:15100800,entities:&[5100800],map:"m51_00_00_00"},
    Encounter{flag:15100850,entities:&[5100850],map:"m51_00_00_00"},
    Encounter{flag:15110800,entities:&[5110801, 5110800],map:"m51_01_00_00"},
];
#[derive(Clone,Debug)]
pub struct Enemy {pub entity:u32,pub model:String,pub npc:u32,pub think:u32}
fn need(ok:bool,msg:&str)->R<()> {if ok{Ok(())}else{Err(msg.into())}}
fn sl(b:&[u8],p:usize,n:usize)->R<&[u8]>{b.get(p..p.checked_add(n).ok_or("offset overflow")?).ok_or("truncated file".into())}
fn u32l(b:&[u8],p:usize)->R<u32>{Ok(u32::from_le_bytes(sl(b,p,4)?.try_into().unwrap()))}
fn u64l(b:&[u8],p:usize)->R<usize>{usize::try_from(u64::from_le_bytes(sl(b,p,8)?.try_into().unwrap())).map_err(|_|"offset overflow".into())}
fn u32b(b:&[u8],p:usize)->R<usize>{Ok(u32::from_be_bytes(sl(b,p,4)?.try_into().unwrap()) as usize)}
fn utf16(b:&[u8],p:usize)->R<String>{
    need(p%2==0 && p<b.len(),"invalid UTF16 offset")?;
    let mut words=Vec::new();
    for x in b[p..].chunks_exact(2).take(256){
        let n=u16::from_le_bytes(x.try_into().unwrap());
        if n==0{return String::from_utf16(&words).map_err(|_|"invalid UTF16".into());}
        words.push(n);
    }
    Err("unterminated name".into())
}
fn dcx(p:&Path)->R<Vec<u8>>{
    let mut b=Vec::new();
    fs::File::open(p).map_err(|e|e.to_string())?.take((MAX+1) as u64).read_to_end(&mut b).map_err(|e|e.to_string())?;
    need(b.len()<=MAX && sl(&b,0,4)?==b"DCX\0"&&u32b(&b,4)?==0x10000&&u32b(&b,8)?==0x18&&u32b(&b,12)?==0x24&&u32b(&b,16)?==0x44&&u32b(&b,20)?==0x4c&&sl(&b,24,4)?==b"DCS\0"&&sl(&b,36,8)?==b"DCP\0DFLT"&&sl(&b,68,4)?==b"DCA\0"&&u32b(&b,72)?==8,"unsupported DCX")?;
    let n=u32b(&b,28)?;let c=u32b(&b,32)?;
    need(n>0&&n<=MAX&&76usize.checked_add(c).is_some_and(|x|x<=b.len()),"invalid DCX sizes")?;
    let mut out=Vec::new();
    ZlibDecoder::new(sl(&b,76,c)?).take((n+1) as u64).read_to_end(&mut out).map_err(|e|e.to_string())?;
    need(out.len()==n,"DCX size mismatch")?;
    Ok(out)
}
fn section<'a>(b:&'a [u8],pos:usize)->R<(String,Vec<&'a [u8]>,usize)>{
    need(pos<=b.len().saturating_sub(24),"invalid section pointer")?;
    let count=u32l(b,pos+4)? as usize;
    need(count>0&&count<=100_000,"invalid section count")?;
    let head=pos+16+count*8;
    need(head<=b.len(),"section header truncated")?;
    let name=u64l(b,pos+8)?;
    let next=u64l(b,pos+16+(count-1)*8)?;
    let end=if next==0{b.len()}else{next};
    need(end>=head&&end<=b.len()&&name>=head&&name<end,"section limits")?;
    let name_text=utf16(&b[..end],name)?;
    let mut starts=Vec::new();
    for i in 0..count-1{
        let at=u64l(b,pos+16+i*8)?;
        need(at>name&&at<end&&starts.last().is_none_or(|x|*x<at),"invalid entry offset")?;
        starts.push(at);
    }
    starts.push(end);
    let entries=starts.windows(2).map(|w|&b[w[0]..w[1]]).collect();
    Ok((name_text,entries,next))
}
pub fn parse_msb(b:&[u8],wanted:&BTreeSet<u32>)->R<BTreeMap<u32,Enemy>>{
    need(sl(b,0,16)?==b"MSB \x01\x00\x00\x00\x10\x00\x00\x00\x00\x00\x01\xff","unsupported MSB3")?;
    let mut pos=16;let mut models=None;let mut parts=None;
    for _ in 0..8{
        if pos==0{break;}
        let (name,entries,next)=section(b,pos)?;
        if name=="MODEL_PARAM_ST"{need(models.is_none(),"duplicate models")?;models=Some(entries);}
        else if name=="PARTS_PARAM_ST"{need(parts.is_none(),"duplicate parts")?;parts=Some(entries);}
        pos=next;
    }
    need(pos==0,"unexpected MSB sections")?;
    let models=models.ok_or("models missing")?;
    let parts=parts.ok_or("parts missing")?;
    let mut result=BTreeMap::new();
    for p in parts{
        if u32l(p,8)?!=2{continue;}
        let base=u64l(p,0xb0)?;
        need(base>=0xd0,"invalid enemy entity data")?;
        let entity=u32l(p,base)?;
        if !wanted.contains(&entity){continue;}
        let mi=u32l(p,16)? as usize;
        let m=models.get(mi).ok_or("enemy model missing")?;
        let model=utf16(m,u64l(m,0)?)?;
        need(model.len()==5&&model.starts_with('c')&&model.as_bytes()[1..].iter().all(u8::is_ascii_digit),"unsupported enemy model")?;
        let ty=u64l(p,0xb8)?;
        need(ty>=base+4&&ty<=p.len().saturating_sub(16),"invalid enemy type data")?;
        let enemy=Enemy{entity,model,npc:u32l(p,ty+12)?,think:u32l(p,ty+8)?};
        need(result.insert(entity,enemy).is_none(),"duplicate encounter entity")?;
    }
    Ok(result)
}
// Reference presence is a structural check, not a proof of flag semantics.
fn event_refs(b:&[u8],wanted:&BTreeSet<u32>)->R<BTreeSet<u32>>{
    need(sl(b,0,12)?==b"EVD\0\x00\xff\x01\x00\xcd\x00\x00\x00"&&u32l(b,12)? as usize==b.len(),"unsupported EMEVD")?;
    let n=u64l(b,0x20)?;let start=u64l(b,0x28)?;let len=u64l(b,0x70)?;let base=u64l(b,0x78)?;
    need(n<=100_000&&start>=0x90&&start.checked_add(n*32).is_some_and(|x|x<=base)&&base.checked_add(len).is_some_and(|x|x<=b.len()),"invalid EMEVD header")?;
    let mut found=BTreeSet::new();
    for i in 0..n{
        let p=start+i*32;let size=u64l(b,p+8)?;
        if size==0{continue;}
        let off=u64l(b,p+16)?;
        need(off.checked_add(size).is_some_and(|x|x<=len),"invalid EMEVD argument range")?;
        for chunk in sl(b,base+off,size)?.chunks_exact(4){
            let v=u32::from_le_bytes(chunk.try_into().unwrap());
            if wanted.contains(&v){found.insert(v);}
        }
    }
    Ok(found)
}
type Stamp=Option<(u64,SystemTime)>;
fn stamp(p:&Path)->Stamp{let m=fs::metadata(p).ok()?;if !m.is_file(){return None;}Some((m.len(),m.modified().ok()?))}
#[derive(Debug)]
pub struct MapSet { pub rows:BTreeMap<u32,R<Vec<Enemy>>>, inputs:Vec<(PathBuf,Stamp)> }
impl MapSet{
    pub fn load(maps:&Path,events:&Path)->Self{
        let mut rows=BTreeMap::new();let mut inputs=Vec::new();
        let names:BTreeSet<_>=ENCOUNTERS.iter().map(|e|e.map).collect();
        for name in names{
            let encounters:Vec<_>=ENCOUNTERS.iter().filter(|e|e.map==name).collect();
            let ids:BTreeSet<_>=encounters.iter().flat_map(|e|e.entities.iter().copied()).collect();
            let refs:BTreeSet<_>=ids.iter().copied().chain(encounters.iter().map(|e|e.flag)).collect();
            let m=maps.join(format!("{name}.msb.dcx"));let e=events.join(format!("{name}.emevd.dcx"));
            let ms=stamp(&m);let es=stamp(&e);
            let result=(||->R<_>{
                let enemies=parse_msb(&dcx(&m)?,&ids)?;
                let flags=event_refs(&dcx(&e)?,&refs)?;
                need(ms.is_some()&&es.is_some()&&stamp(&m)==ms&&stamp(&e)==es,"source changed during extraction")?;
                Ok((enemies,flags))
            })();
            inputs.push((m,ms));inputs.push((e,es));
            for encounter in encounters{
                let value=match &result{
                    Ok((enemies,flags))=>{
                        if !flags.contains(&encounter.flag)||!encounter.entities.iter().all(|id|flags.contains(id)){
                            Err("missing EMEVD references".into())
                        }else{
                            encounter.entities.iter().map(|id|enemies.get(id).cloned().ok_or_else(||format!("entity {id} missing"))).collect()
                        }
                    }
                    Err(e)=>Err(e.clone()),
                };
                rows.insert(encounter.flag,value);
            }
        }
        Self{rows,inputs}
    }
    pub fn unchanged(&self)->bool{self.inputs.iter().all(|(p,s)|stamp(p)==*s)}
    pub fn report(&self)->String{
        let mut out=String::from("DS3 Real-bosses map extraction (raw model/NPC, EMEVD references)\n");
        for (f,row) in &self.rows{
            match row{
                Ok(enemies)=>for e in enemies{out.push_str(&format!("{f} | {} | {} | NPC {} | Think {}\n",e.entity,e.model,e.npc,e.think));},
                Err(e)=>out.push_str(&format!("{f} | unavailable: {e}\n")),
            }
        }
        out
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn anchors_unique(){assert_eq!(ENCOUNTERS.len(),25);assert_eq!(ENCOUNTERS.iter().map(|e|e.flag).collect::<BTreeSet<_>>().len(),25);assert_eq!(ENCOUNTERS.iter().flat_map(|e|e.entities).collect::<BTreeSet<_>>().len(),29);}
    #[test] fn invalid_input(){assert!(parse_msb(b"MSB ",&BTreeSet::new()).is_err());assert!(event_refs(b"EVD\0",&BTreeSet::new()).is_err());}
}
