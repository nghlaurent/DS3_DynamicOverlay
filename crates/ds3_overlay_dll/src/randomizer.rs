//! Explicit opt-in, read-only external extractor. Runs in a background worker; no game writes.
use ds3_overlay_common::OverlayConfig;
use crate::reload_worker::Worker;
use serde::Deserialize;
use std::{collections::BTreeMap, fs, io::Read, path::{Path,PathBuf},
    process::{Command,Stdio}, time::{Duration,Instant,SystemTime}};
use std::os::windows::process::CommandExt;

#[derive(Clone,Debug,PartialEq,Eq)]
struct Paths { regulation: Option<PathBuf>, extractor: Option<PathBuf> }
impl Paths {
    fn new(base:&Path,cfg:&OverlayConfig)->Self {
        let path=|v:Option<&str>|v.map(str::trim).filter(|s|!s.is_empty()).map(|s|base.join(s));
        let regulation=path(cfg.data0_path.as_deref());
        if regulation.is_none(){return Self{regulation,extractor:None};}
        let companion=base.join("companion").join("ds3_checks_extractor.exe");
        let adjacent=base.join("ds3_checks_extractor.exe");
        let extractor=match path(cfg.checks_extractor_path.as_deref()){
            Some(p) if p==companion&&!p.is_file()&&adjacent.is_file()=>Some(adjacent),
            Some(p)=>Some(p),
            None=>regulation.as_ref().map(|_|if companion.is_file(){companion}else{adjacent}),
        };
        Self{regulation,extractor}
    }
}
#[derive(Debug)]
pub(crate) struct LotMap {
    flags:BTreeMap<u32,u32>,
    peers:BTreeMap<u32,Vec<u32>>,
    shop_rows:Vec<ShopRow>,
}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
struct ShopRow {
    id:u32,equip_id:i32,event_flag:i32,sell_quantity:i16,shop_type:u8,equip_type:u8,
    value:i32,mtrl_id:i32,qwc_id:i32,
}
impl LotMap {
    pub fn parse(raw:&str)->Result<Self,String> {
        // TOML table keys are strings. Parse explicitly rather than relying on
        // a deserializer to coerce numeric keys.
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Raw {item_lots:BTreeMap<String,u32>, #[serde(default)] shop_rows:Vec<ShopRow>}
        let raw:Raw=toml::from_str(raw).map_err(|e|e.to_string())?;
        if raw.item_lots.is_empty()||raw.item_lots.len()>65535 {return Err("Invalid extractor map size".into());}
        let mut flags=BTreeMap::new();
        for (k,v) in raw.item_lots {
            let id=k.parse::<u32>().map_err(|_|format!("Invalid lot ID: {k}"))?;
            if id==0||id.to_string()!=k||v==0||v>i32::MAX as u32||flags.insert(id,v).is_some(){
                return Err("Invalid or duplicate lot entry".into());
            }
        }
        let mut peers:BTreeMap<u32,Vec<u32>>=BTreeMap::new();
        for (&lot,&flag) in &flags {peers.entry(flag).or_default().push(lot);}
        let mut shop_ids=std::collections::BTreeSet::new();
        if raw.shop_rows.len()>3||raw.shop_rows.iter().any(|r|!matches!(r.id,110025|110055|119906)||!shop_ids.insert(r.id)){
            return Err("Invalid shop diagnostics".into());
        }
        Ok(Self{flags,peers,shop_rows:raw.shop_rows})
    }
    // Verified stock-two goods slot from the four alpha.3 purchase exports.
    // Keep other quantities, shop types and material/quest variants unsupported.
    pub fn grave_quantity_two(&self)->bool{
        self.shop_rows.iter().any(|r|r.id==110055&&r.event_flag==74001090&&
            r.sell_quantity==2&&r.shop_type==0&&r.equip_type==3&&
            r.qwc_id==70000100&&r.mtrl_id == -1&&r.equip_id>=0&&r.value>=0)
    }
    // Only the audited finite slots may be probed. A changed flag,
    // unsupported quantity or conflicting Tower alias remains unknown.
    pub fn shop_probe_ids(&self)->Vec<u32>{
        let row=|id|self.shop_rows.iter().find(|r|r.id==id);
        let eligible=|r:&ShopRow,flag|r.event_flag==flag&&r.sell_quantity==1&&r.shop_type==0&&r.equip_type<=3;
        let mut ids=Vec::new();
        if let Some((a,b))=row(110025).zip(row(119906)){
            if eligible(a,74001020)&&eligible(b,74001020)&&a.equip_id==b.equip_id&&a.equip_type==b.equip_type{
                ids.push(74001020);
            }
        }
        if row(110055).is_some_and(|r|eligible(r,74001090))||self.grave_quantity_two(){ids.push(74001090);}
        ids
    }
    // Other previously probeable stock-two variants remain diagnostic only.
    pub fn shop_diagnostic_ids(&self)->Vec<u32>{
        let mut ids=self.shop_probe_ids();
        if !ids.contains(&74001090)&&self.shop_rows.iter().any(|r|r.id==110055&&r.event_flag==74001090&&
            r.sell_quantity==2&&r.shop_type==0&&r.equip_type<=3){
            ids.push(74001090);
        }
        ids
    }
    pub fn describe_shops(&self)->String{
        let mut out=String::from("ShopLineupParam (raw diagnostics only; no acquisition state):\n");
        if self.shop_rows.is_empty(){out.push_str("No supported shop rows in extractor output.\n");}
        for r in &self.shop_rows{
            out.push_str(&format!("row {} equip_id {} equip_type {} value {} mtrl_id {} event_flag {} qwc_id {} sell_quantity {} shop_type {}\n",
                r.id,r.equip_id,r.equip_type,r.value,r.mtrl_id,r.event_flag,r.qwc_id,r.sell_quantity,r.shop_type));
        }
        out
    }
    // A continuation is a candidate only if the entire original contiguous
    // group is present, all flag peers form a contiguous prefix, the flag
    // is unchanged and the tail stays in an audited empty vanilla interval.
    // The limit (max 8 total IDs) is a conservative policy, not game semantics.
    pub fn resolve_continuation(&self,lot:u32,related:&[u32],vanilla:Option<u32>,end:Option<u32>)->Option<u32>{
        let flag=vanilla.filter(|&flag|crate::bosses::supported_pickup_flag(flag))?;
        let end=end?;
        let mut declared=vec![lot];declared.extend_from_slice(related);declared.sort_unstable();
        let first=*declared.first()?;
        let last=*declared.last()?;
        if end<=last||end.checked_sub(first)?>7||!declared.windows(2).all(|p|p[0].checked_add(1)==Some(p[1])){
            return None;
        }
        let peers=self.peers.get(&flag)?;
        if peers.len()<=declared.len()||!peers.starts_with(&declared)||
            peers.last().copied()?>end||!peers.windows(2).all(|p|p[0].checked_add(1)==Some(p[1])){
            return None;
        }
        Some(flag)
    }
    pub fn describe(&self,lot:u32,vanilla:Option<u32>)->String{
        let primary=self.flags.get(&lot).copied();
        format!("primary flag {:?}, primary peers {:?}, vanilla peers {:?}",
            primary,primary.and_then(|flag|self.peers.get(&flag)),
            vanilla.and_then(|flag|self.peers.get(&flag)))
    }
    pub fn resolve(&self,lot:u32,related:&[u32],vanilla:Option<u32>,variants:&[Vec<u32>])->Result<u32,&'static str>{
        // Alternative groups are only accepted for the original acquisition flag.
        // Every variant is explicitly declared from a source audit. Never infer
        // new peer identities from adjacent row IDs or randomized item contents.
        if let Some(flag)=vanilla.filter(|&flag|crate::bosses::supported_pickup_flag(flag)){
            if let Some(peers)=self.peers.get(&flag){
                if variants.iter().any(|group| {
                    let mut group=group.clone();group.sort_unstable();&group==peers
                }) && (self.flags.get(&lot).is_none() || self.flags.get(&lot)==Some(&flag)){
                    return Ok(flag);
                }
            }
        }
        let flag=*self.flags.get(&lot).ok_or("lot missing or no positive flag")?;
        // Never reinterpret another event family as a validated pickup flag.
        if !crate::bosses::supported_pickup_flag(flag){return Err("unsupported pickup flag");}
        let mut declared=vec![lot];declared.extend_from_slice(related);declared.sort_unstable();
        if self.peers.get(&flag)!=Some(&declared){return Err("shared or changed lot group");}
        Ok(flag)
    }
}
pub(crate) enum Mode { Vanilla, Loading, Ready(LotMap), Unavailable(String) }
impl Mode {
    pub fn status(&self)->String {
        match self {Self::Vanilla=>"Vanilla Checklist".into(),Self::Loading=>"Randomizer Checklist (loading...)".into(),Self::Ready(_)=>"Randomizer Checklist".into(),
            Self::Unavailable(e)=>format!("Randomized checks unavailable: {e}")}
    }
}
type Stamp=(u64,SystemTime);
fn stamp(path:&Path)->Result<Stamp,String>{
    let m=fs::metadata(path).map_err(|e|e.to_string())?;
    if !m.is_file(){return Err("Expected a file".into());}
    Ok((m.len(),m.modified().map_err(|e|e.to_string())?))
}
struct Scratch(PathBuf);
impl Scratch {
    fn new()->Result<Self,String>{
        let now=SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
        let p=std::env::temp_dir().join(format!("ds3-overlay-extractor-{}-{now}",std::process::id()));
        fs::create_dir(&p).map_err(|e|e.to_string())?;Ok(Self(p))
    }
}
impl Drop for Scratch { fn drop(&mut self){let _=fs::remove_dir_all(&self.0);} }
fn read_map(path:&Path)->Result<LotMap,String>{
    let mut raw=String::new();
    fs::File::open(path).map_err(|e|e.to_string())?.take(2*1024*1024+1)
        .read_to_string(&mut raw).map_err(|e|e.to_string())?;
    if raw.len()>2*1024*1024{return Err("Extractor report too large".into());}
    LotMap::parse(&raw)
}
fn run(paths:&Paths)->Result<(LotMap,Stamp,PathBuf),String>{
    let source=paths.regulation.as_ref().ok_or("data0_path missing")?.canonicalize().map_err(|e|format!("data0_path: {e}"))?;
    let exe=paths.extractor.as_ref().ok_or("checks_extractor_path missing")?.canonicalize().map_err(|e|format!("checks_extractor_path: {e}"))?;
    if !exe.is_file()||!exe.extension().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("exe")){
        return Err("Expected a trusted DS3 extractor .exe".into());
    }
    let before=stamp(&source)?;
    let dir=Scratch::new()?;
    let flags=dir.0.join("lot_flags.toml");
    let csv=dir.0.join("item_lots.csv");
    // Command arguments are passed separately; no shell, and no global cache.
    let mut child=Command::new(&exe).arg(&source).arg(&flags).arg(&csv)
        .current_dir(&dir.0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .spawn().map_err(|e|format!("Cannot launch extractor: {e}"))?;
    let start=Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success()=>break,
            Ok(Some(status))=>return Err(format!("Extractor exited: {status}")),
            Ok(None) if start.elapsed()<Duration::from_secs(15)=>std::thread::sleep(Duration::from_millis(50)),
            _=>{if child.kill().is_ok(){let _=child.wait();}return Err("Extractor timeout or wait failure".into());}
        }
    }
    if stamp(&source)?!=before{return Err("Regulation changed during extraction".into());}
    let map=read_map(&flags)?;
    if !csv.is_file(){return Err("Extractor did not produce both reports".into());}
    Ok((map,before,source))
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Request{
    paths:Paths,
    data_stamp:Option<Stamp>,
    extractor_stamp:Option<Stamp>,
}
impl Request{
    fn new(base:&Path,cfg:&OverlayConfig)->Self{
        let paths=Paths::new(base,cfg);
        let data_stamp=paths.regulation.as_deref().and_then(|p|stamp(p).ok());
        let extractor_stamp=paths.extractor.as_deref().and_then(|p|stamp(p).ok());
        Self{paths,data_stamp,extractor_stamp}
    }
    fn initial_mode(&self)->Mode{
        if self.paths.regulation.is_none(){Mode::Vanilla}else{Mode::Loading}
    }
}
type LoadResult=Result<(LotMap,Stamp,PathBuf),String>;
pub(crate) struct Randomizer {
    request:Request,
    mode:Mode,
    worker:Option<Worker<(Request,LoadResult)>>,
}
impl Randomizer {
    pub fn new(base:&Path,cfg:&OverlayConfig)->Self{
        let request=Request::new(base,cfg);
        let mode=request.initial_mode();
        let mut this=Self{request,mode,worker:None};
        this.start();
        this
    }
    fn start(&mut self){
        if !matches!(self.mode,Mode::Loading)||self.worker.is_some(){return;}
        let request=self.request.clone();
        match Worker::spawn("ds3-checks-reload",move||{
            let result=run(&request.paths);
            (request,result)
        }){
            Ok(worker)=>self.worker=Some(worker),
            Err(e)=>self.mode=Mode::Unavailable(e),
        }
    }
    pub fn mode(&self)->&Mode{&self.mode}
    pub fn poll(&mut self,base:&Path,cfg:&OverlayConfig)->bool{
        let current=Request::new(base,cfg);
        let mut changed=current!=self.request;
        if changed{
            // Immediately clear old mapping and shop IDs. Never fall back to
            // vanilla flags when a randomized source is loading or unavailable.
            self.request=current;
            self.mode=self.request.initial_mode();
        }
        if self.worker.as_ref().is_some_and(|w|w.finished()){
            if let Some(worker)=self.worker.take(){
                match worker.finish(){
                    Ok((request,result)) if request==self.request&&matches!(self.mode,Mode::Loading)=>{
                        // Recheck the desired source after the background job finished.
                        let latest=Request::new(base,cfg);
                        if latest!=self.request{
                            self.request=latest;
                            self.mode=self.request.initial_mode();
                        }else{
                            self.mode=match result{
                                Ok((map,old,path)) if stamp(&path).ok()==Some(old)&&Some(old)==self.request.data_stamp=>{
                                    tracing::info!(lots=map.flags.len(),"DS3 randomized check map loaded");
                                    Mode::Ready(map)
                                }
                                Ok(_) => Mode::Unavailable("Data0 changed during extraction".into()),
                                Err(e)=>Mode::Unavailable(e),
                            };
                        }
                        changed=true;
                    }
                    // A previous seed finished after a different request: ignore it.
                    Ok(_)=>{},
                    Err(e) if matches!(self.mode,Mode::Loading)=>{self.mode=Mode::Unavailable(e);changed=true;}
                    Err(_)=>{},
                }
            }
        }
        let loading=matches!(self.mode,Mode::Loading);
        self.start();
        changed||(loading&&!matches!(self.mode,Mode::Loading))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn stale_background_result_does_not_replace_vanilla(){
        let base=std::env::temp_dir();
        let cfg=OverlayConfig{data0_path:Some("missing/Data0.bdt".into()),..Default::default()};
        let request=Request::new(&base,&cfg);
        let old=request.clone();
        let worker=Worker::spawn("test-stale-checks",move||(old,Err("obsolete".into()))).unwrap();
        let mut r=Randomizer{request,mode:Mode::Loading,worker:Some(worker)};
        let vanilla=OverlayConfig::default();
        assert!(r.poll(&base,&vanilla));
        assert!(matches!(r.mode(),Mode::Vanilla));
        for _ in 0..100{
            r.poll(&base,&vanilla);
            if r.worker.is_none(){break;}
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(r.worker.is_none());
        assert!(matches!(r.mode(),Mode::Vanilla));
    }
    #[test] fn request_tracks_vanilla_and_seed_changes(){
        let base=std::env::temp_dir().join(format!("ds3-hot-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&base).unwrap();
        let mut cfg=OverlayConfig::default();
        let vanilla=Request::new(&base,&cfg);
        assert!(matches!(vanilla.initial_mode(),Mode::Vanilla));
        cfg.data0_path=Some("Data0.bdt".into());
        let missing=Request::new(&base,&cfg);
        assert!(matches!(missing.initial_mode(),Mode::Loading));
        fs::write(base.join("Data0.bdt"),b"seed1").unwrap();
        let seed1=Request::new(&base,&cfg);
        assert_ne!(missing,seed1);
        fs::write(base.join("Data0.bdt"),b"seed22").unwrap();
        let seed2=Request::new(&base,&cfg);
        assert_ne!(seed1,seed2);
        cfg.data0_path=None;
        assert_eq!(Request::new(&base,&cfg),vanilla);
        fs::remove_dir_all(&base).unwrap();
    }
    #[test] fn extractor_companion_alias_and_default(){
        let base=std::env::temp_dir().join(format!("ds3-extract-path-{}-{:?}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(base.join("companion")).unwrap();
        let adjacent=base.join("ds3_checks_extractor.exe");
        let companion=base.join("companion").join("ds3_checks_extractor.exe");
        fs::write(&adjacent,b"test").unwrap();
        let mut cfg=OverlayConfig{data0_path:Some("Data0.bdt".into()),..Default::default()};
        assert_eq!(Paths::new(&base,&cfg).extractor,Some(adjacent.clone()));
        cfg.checks_extractor_path=Some("companion/ds3_checks_extractor.exe".into());
        assert_eq!(Paths::new(&base,&cfg).extractor,Some(adjacent));
        fs::write(&companion,b"test").unwrap();
        assert_eq!(Paths::new(&base,&cfg).extractor,Some(companion));
        cfg.checks_extractor_path=Some("custom.exe".into());
        assert_eq!(Paths::new(&base,&cfg).extractor,Some(base.join("custom.exe")));
        fs::remove_dir_all(base).unwrap();
    }
    #[test] fn audited_variant_requires_exact_peers_and_original_flag(){
        let m=LotMap::parse("[item_lots]\n1=54000050\n2=54000050\n3=54000030").unwrap();
        assert_eq!(m.resolve(1,&[],Some(54000050),&[vec![1,2]]),Ok(54000050));
        assert!(m.resolve(1,&[],Some(54000050),&[vec![1,2,3]]).is_err());
        assert!(m.resolve(1,&[],Some(54000030),&[vec![1,2]]).is_err());
        assert_eq!(m.resolve(4,&[1,2],Some(54000050),&[vec![1,2]]),Ok(54000050));
        assert!(m.resolve(3,&[1,2],Some(54000050),&[vec![1,2]]).is_err());
    }
    #[test] fn continuation_bounded_and_no_collisions(){
        let m=LotMap::parse("[item_lots]\n10=54000050\n11=54000050\n12=54000050").unwrap();
        assert_eq!(m.resolve_continuation(10,&[11],Some(54000050),Some(17)),Some(54000050));
        assert_eq!(m.resolve_continuation(10,&[],Some(54000050),Some(17)),Some(54000050));
        assert!(m.resolve_continuation(10,&[11],Some(54000050),Some(11)).is_none());
        assert!(m.resolve_continuation(10,&[11],Some(54000050),Some(18)).is_none());
        assert!(m.resolve_continuation(10,&[12],Some(54000050),Some(17)).is_none());
        assert!(m.resolve_continuation(10,&[],Some(54000030),Some(17)).is_none());
        assert!(m.resolve_continuation(10,&[],Some(54000050),None).is_none());
        let gap=LotMap::parse("[item_lots]\n10=54000050\n12=54000050").unwrap();
        assert!(gap.resolve_continuation(10,&[],Some(54000050),Some(17)).is_none());
        let extra=LotMap::parse("[item_lots]\n10=54000050\n11=54000050\n99=54000050").unwrap();
        assert!(extra.resolve_continuation(10,&[],Some(54000050),Some(17)).is_none());
        let changed=LotMap::parse("[item_lots]\n10=54000030\n11=54000050\n12=54000050").unwrap();
        assert!(changed.resolve_continuation(10,&[],Some(54000050),Some(17)).is_none());
    }
    #[test] fn shop_metadata_not_pickup_flags(){
        let m=LotMap::parse("[item_lots]\n1=54000050\n[[shop_rows]]\nid=110025\nequip_id=2013\nevent_flag=74001020\nsell_quantity=1\nshop_type=0\nequip_type=3\nvalue=-1\nmtrl_id=-1\nqwc_id=-1").unwrap();
        assert!(m.describe_shops().contains("74001020"));
        assert!(m.shop_probe_ids().is_empty()); // missing the duplicate Tower alias
        let mut m=m;
        let r=&m.shop_rows[0];
        let alias=ShopRow{id:119906,equip_id:r.equip_id,event_flag:r.event_flag,sell_quantity:r.sell_quantity,shop_type:r.shop_type,equip_type:r.equip_type,value:r.value,mtrl_id:r.mtrl_id,qwc_id:r.qwc_id};
        m.shop_rows.push(alias);
        assert_eq!(m.shop_probe_ids(),vec![74001020]);
        m.shop_rows[1].sell_quantity=2;
        assert!(m.shop_probe_ids().is_empty());
        assert!(!m.flags.values().any(|&v|v==74001020));
    }
    #[test] fn quantity_two_grave_counter_is_gated(){
        let data="[item_lots]\n1=54000050\n[[shop_rows]]\nid=110055\nequip_id=294\nevent_flag=74001090\nsell_quantity=2\nshop_type=0\nequip_type=3\nvalue=1500\nmtrl_id=-1\nqwc_id=70000100";
        let m=LotMap::parse(data).unwrap();
        assert!(m.grave_quantity_two());
        assert_eq!(m.shop_probe_ids(),vec![74001090]);
        assert_eq!(m.shop_diagnostic_ids(),vec![74001090]);
        for unverified in [data.replace("equip_type=3","equip_type=2"),data.replace("qwc_id=70000100","qwc_id=70000101"),data.replace("mtrl_id=-1","mtrl_id=0")]{
            let other=LotMap::parse(&unverified).unwrap();
            assert!(!other.grave_quantity_two());
            assert!(other.shop_probe_ids().is_empty());
            assert_eq!(other.shop_diagnostic_ids(),vec![74001090]);
        }
        for invalid in [data.replace("sell_quantity=2","sell_quantity=3"),data.replace("event_flag=74001090","event_flag=74001091"),data.replace("shop_type=0","shop_type=1"),data.replace("equip_type=3","equip_type=4")] {
            let bad=LotMap::parse(&invalid).unwrap();
            assert!(bad.shop_probe_ids().is_empty());
            assert!(bad.shop_diagnostic_ids().is_empty());
        }
    }
    #[test] fn resolves_only_exact_supported_group(){
        let m=LotMap::parse("[item_lots]\n1=54000050\n2=54000030\n3=54000030\n4=6770").unwrap();
        assert_eq!(m.resolve(1,&[],None,&[]),Ok(54000050));
        assert_eq!(m.resolve(2,&[3],None,&[]),Ok(54000030));
        assert!(m.resolve(2,&[],None,&[]).is_err());
        assert!(m.resolve(2,&[5],None,&[]).is_err());
        assert!(m.resolve(4,&[],None,&[]).is_err());
        assert!(m.resolve(5,&[],None,&[]).is_err());
        assert!(LotMap::parse("[item_lots]\n01=5").is_err());
        assert!(LotMap::parse("[item_lots]\n1=0").is_err());
    }
}
