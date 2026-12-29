//! Narrow read-only DS3 regulation 1.35 extractor. No game memory access.
//! Format validated against supplied Data0.bdt and Smithbox CSV using the
//! independent Python reference. Unknown formats fail closed.
use aes::Aes256;
use cbc::cipher::{block_padding::NoPadding, BlockDecryptMut, KeyIvInit};
use flate2::read::ZlibDecoder;
use std::{collections::{BTreeMap,BTreeSet}, fs, io::{self, Read, Write}, path::Path};

const KEY: &[u8;32] = b"ds3#jn/8_7(rsY9pg55GFN7VFL#+3n/)";
const MAX: usize = 128*1024*1024;
type Res<T> = Result<T, String>;
fn err(message:&str)->String {message.to_owned()}
fn check(ok:bool,message:&str)->Res<()> {if ok {Ok(())}else{Err(err(message))}}
fn part(b:&[u8],o:usize,n:usize)->Res<&[u8]> {
    b.get(o..o.checked_add(n).ok_or("offset overflow")?).ok_or_else(||err("truncated data"))
}
fn u16le(b:&[u8],o:usize)->Res<u16>{Ok(u16::from_le_bytes(part(b,o,2)?.try_into().unwrap()))}
fn u32le(b:&[u8],o:usize)->Res<u32>{Ok(u32::from_le_bytes(part(b,o,4)?.try_into().unwrap()))}
fn i32le(b:&[u8],o:usize)->Res<i32>{Ok(i32::from_le_bytes(part(b,o,4)?.try_into().unwrap()))}
fn u64le(b:&[u8],o:usize)->Res<usize>{
    usize::try_from(u64::from_le_bytes(part(b,o,8)?.try_into().unwrap())).map_err(|_|err("offset too large"))
}
fn u32be(b:&[u8],o:usize)->Res<usize>{Ok(u32::from_be_bytes(part(b,o,4)?.try_into().unwrap()) as usize)}
fn read_bounded(p:&Path)->Res<Vec<u8>>{
    let f=fs::File::open(p).map_err(|e|e.to_string())?;
    let mut b=Vec::new();
    f.take((MAX+1) as u64).read_to_end(&mut b).map_err(|e|e.to_string())?;
    check(b.len()<=MAX,"input exceeds 128 MiB")?;
    Ok(b)
}
fn decrypt(b:&[u8])->Res<Vec<u8>>{
    check(b.len()>=32 && b.len()%16==0,"invalid encrypted Data0.bdt length")?;
    let mut payload=b[16..].to_vec();
    let cipher=cbc::Decryptor::<Aes256>::new_from_slices(KEY,&b[..16]).map_err(|_|err("AES init failed"))?;
    cipher.decrypt_padded_mut::<NoPadding>(&mut payload).map_err(|_|err("AES decrypt failed"))?;
    Ok(payload)
}
fn dcx(b:&[u8])->Res<Vec<u8>> {
    // DS3 sample: DCX DFLT 0x10000 / 0x24 / 0x44, zlib data at 0x4c.
    check(part(b,0,4)?==b"DCX\0" && u32be(b,4)?==0x10000 &&
        u32be(b,0x08)?==0x18 && u32be(b,0x0c)?==0x24 && u32be(b,0x10)?==0x44 && u32be(b,0x14)?==0x4c &&
        part(b,0x18,4)?==b"DCS\0" && part(b,0x24,8)?==b"DCP\0DFLT" &&
        part(b,0x44,4)?==b"DCA\0" && u32be(b,0x48)?==8,"unsupported DCX (expected DS3 DFLT profile)")?;
    let size=u32be(b,0x1c)?;
    let compressed=u32be(b,0x20)?;
    check(size>0 && size<=MAX,"invalid DCX uncompressed length")?;
    let mut decoder=ZlibDecoder::new(part(b,0x4c,compressed)?);
    let mut out=Vec::new();
    (&mut decoder).take((size+1) as u64).read_to_end(&mut out).map_err(|e|e.to_string())?;
    check(out.len()==size,"DCX size mismatch")?;
    Ok(out)
}
fn utf16_name(b:&[u8],off:usize,end:usize)->Res<String>{
    check(off<end && end<=b.len() && off%2==0,"invalid BND name offset")?;
    let mut words=Vec::new();
    for p in (off..end).step_by(2).take(2048) {
        if p+2>end {break;}
        let v=u16le(b,p)?;
        if v==0 {return String::from_utf16(&words).map_err(|_|err("invalid BND UTF16 name"));}
        words.push(v);
    }
    Err(err("unterminated BND filename"))
}
fn member<'a>(b:&'a [u8],target:&str)->Res<&'a [u8]> {
    check(part(b,0,4)?==b"BND4" && part(b,8,4)?==b"\x00\x00\x01\x00" &&
        u64le(b,0x10)?==64 && part(b,0x18,8)?==b"01350000" &&
        u64le(b,0x20)?==36 && part(b,0x30,4)?==b"\x01\x74\x04\x00",
        "unsupported BND4 header (expected DS3 regulation 1.35)")?;
    let count=u32le(b,12)? as usize;
    check(count>0 && count<=4096,"invalid BND file count")?;
    let names_start=64+count*36;
    let names_end=u64le(b,0x28)?;
    check(names_start<=names_end && names_end<=b.len(),"invalid BND header size")?;
    let mut found=None;
    for i in 0..count {
        let p=64+i*36;
        let name=u32le(b,p+32)? as usize;
        check(name>=names_start,"invalid BND name pointer")?;
        let name=utf16_name(b,name,names_end)?;
        if name.rsplit(['\\','/']).next().is_some_and(|s|s.eq_ignore_ascii_case(target)){
            check(found.is_none(),"duplicate PARAM member")?;
            let n=u64le(b,p+8)?;
            let offset=u32le(b,p+24)? as usize;
            check(u32le(b,p)?==0x40 && n==u64le(b,p+16)? && offset>=names_end,
                "unsupported compressed or invalid PARAM member")?;
            found=Some(part(b,offset,n)?);
        }
    }
    found.ok_or_else(||format!("{target} not found"))
}
type Rows=BTreeMap<i32,Vec<u8>>;
fn param_rows(b:&[u8],stride:usize,kind:&[u8])->Res<Rows>{
    check(part(b,0x0c,4)?==b"\x00\x00\x00\x00" && part(b,0x2c,4)?==b"\x00\x85\x07\x00",
        "unsupported DS3 PARAM header")?;
    let count=u16le(b,10)? as usize;
    let start=u64le(b,0x30)?;
    let end=u32le(b,0)? as usize;
    let ty=u64le(b,0x10)?;
    check(count>0 && start==64+count*24 && end==start+count*stride &&
        end<=b.len() && ty>=end && part(b,ty,kind.len())?==kind,"unexpected PARAM row layout/type")?;
    let mut rows=BTreeMap::new();
    let mut offsets=BTreeSet::new();
    for i in 0..count {
        let p=64+i*24;
        let id=i32le(b,p)?;
        let off=u64le(b,p+8)?;
        check(id>=0 && off>=start && off<end && (off-start)%stride==0 && offsets.insert(off),
            "invalid/duplicate PARAM row offset")?;
        check(rows.insert(id,part(b,off,stride)?.to_vec()).is_none(),"duplicate PARAM ID")?;
    }
    Ok(rows)
}
fn binder(b:&[u8])->Res<Vec<u8>>{
    let d=if b.starts_with(b"DCX\0")||b.starts_with(b"BND4"){b.to_vec()}else{decrypt(b)?};
    if d.starts_with(b"BND4"){Ok(d)}else{dcx(&d)}
}
fn item_rows(d:&[u8])->Res<Rows>{
    param_rows(member(d,"ItemLotParam.param")?,152,b"ITEMLOT_PARAM_ST")
}
#[cfg(test)]
fn extract(b:&[u8])->Res<Rows>{item_rows(&binder(b)?)}
fn shop_report(d:&[u8])->Res<String>{
    let rows=param_rows(member(d,"ShopLineupParam.param")?,36,b"SHOP_LINEUP_PARAM")?;
    render_shops(&rows)
}
fn render_shops(rows:&Rows)->Res<String>{
    let mut out=String::from("\n# ShopLineupParam: raw acquisition candidates only; never boolean pickup flags.\n");
    for id in [110025,110055,119906]{
        let Some(r)=rows.get(&id) else{continue;};
        let quantity=i16::from_le_bytes(part(r,20,2)?.try_into().unwrap());
        out.push_str(&format!("[[shop_rows]]\nid = {id}\nequip_id = {}\nvalue = {}\nmtrl_id = {}\nevent_flag = {}\nqwc_id = {}\nsell_quantity = {quantity}\nshop_type = {}\nequip_type = {}\n\n",
            i32le(r,0)?,i32le(r,4)?,i32le(r,8)?,i32le(r,12)?,i32le(r,16)?,part(r,22,1)?[0],part(r,23,1)?[0]));
    }
    Ok(out)
}
fn render(rows:&Rows)->Res<String>{
    let mut out=String::from("# DS3 ItemLotParam: positive row-level getItemFlagId only.\n# Raw extraction, not proof of pickup semantics; duplicates may occur.\n[item_lots]\n");
    for (id,row) in rows {
        let flag=i32le(row,128)?;
        if flag>0 {out.push_str(&format!("{id} = {flag}\n"));}
    }
    Ok(out)
}
fn audit(rows:&Rows)->Res<String>{
    let mut out=String::from("ID,getItemFlagId");
    for i in 1..=8 {out.push_str(&format!(",ItemLotId{i},LotItemCategory{i:02},LotItemBasePoint{i:02},GetItemFlagId{i:02},LotItemNum{i}"));}
    out.push('\n');
    for (id,r) in rows {
        out.push_str(&format!("{id},{}",i32le(r,128)?));
        for i in 0..8 {
            out.push_str(&format!(",{},{},{},{},{}",i32le(r,i*4)?,u32le(r,32+i*4)?,u16le(r,64+i*2)?,i32le(r,96+i*4)?,r[138+i]));
        }
        out.push('\n');
    }
    Ok(out)
}
fn write_new(path:&Path,data:&str)->Res<()> {
    // Never overwrite the source or any existing output; the caller explicitly
    // removes/renames old reports before running another seed.
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
    f.write_all(data.as_bytes()).map_err(|e|e.to_string())
}
fn run()->Res<()>{
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    if args.first().and_then(|a|a.to_str())==Some("--bosses"){
        check(args.len()==4,"Usage: ds3_checks_extractor --bosses <mapstudio dir> <event dir> <new report.txt>")?;
        let maps=ds3_checks_extractor::boss_maps::MapSet::load(Path::new(&args[1]),Path::new(&args[2]));
        return write_new(Path::new(&args[3]),&maps.report());
    }
    check(args.len()==3,"Usage: ds3_checks_extractor <Data0.bdt> <new lot_flags.toml> <new item_lots.csv>")?;
    let source=Path::new(&args[0]);let flags=Path::new(&args[1]);let csv=Path::new(&args[2]);
    check(!flags.exists()&&!csv.exists()&&flags!=csv,"output already exists or paths are identical")?;
    let data=read_bounded(source)?;
    let d=binder(&data)?;
    let rows=item_rows(&d)?;
    let mut report=render(&rows)?;let audit=audit(&rows)?;
    let positive=report.lines().filter(|l|l.contains(" = ")).count();
    match shop_report(&d){
        Ok(shop)=>report.push_str(&shop),
        Err(e)=>eprintln!("Shop diagnostics unavailable: {e}"),
    }
    write_new(flags,&report)?;write_new(csv,&audit)?;
    println!("Extracted {} ItemLotParam rows. Positive row flags: {}.",rows.len(),positive);
    Ok(())
}
fn main(){
    if let Err(e)=run(){let _=writeln!(io::stderr(),"DS3 extraction failed: {e}");std::process::exit(1);}
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn rejects_truncated_or_unknown() {
        assert!(extract(&[]).is_err());
        assert!(extract(b"BND4").is_err());
        assert!(extract(b"DCX\0").is_err());
    }
    #[test] fn shop_rows_are_separate_and_signed(){
        let mut row=vec![0;36];
        row[0..4].copy_from_slice(&2013i32.to_le_bytes());
        row[4..8].copy_from_slice(&(-1i32).to_le_bytes());
        row[12..16].copy_from_slice(&74001020i32.to_le_bytes());
        row[20..22].copy_from_slice(&1i16.to_le_bytes());
        row[23]=3;
        let r=render_shops(&BTreeMap::from([(110025,row)])).unwrap();
        assert!(r.contains("[[shop_rows]]"));
        assert!(r.contains("event_flag = 74001020"));
        assert!(r.contains("value = -1"));
        assert!(!r.contains("[item_lots]"));
    }
    #[test] fn row_flag_not_other_item_fields() {
        let mut row=vec![0;152];
        row[96..100].copy_from_slice(&123i32.to_le_bytes());
        row[128..132].copy_from_slice(&54000050i32.to_le_bytes());
        let rows=BTreeMap::from([(4000050,row)]);
        assert!(render(&rows).unwrap().contains("4000050 = 54000050"));
        assert!(!render(&rows).unwrap().contains(" = 123"));
    }
}
