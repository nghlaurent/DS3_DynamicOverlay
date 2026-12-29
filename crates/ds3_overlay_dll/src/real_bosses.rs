//! 25 vanilla encounters or 29 randomized boss/phase identities; completion uses the 25 verified encounter flags.
use ds3_checks_extractor::boss_maps::{MapSet,Enemy,ENCOUNTERS};
use ds3_overlay_common::OverlayConfig;
use crate::{trackers::BossCatalog,game::Snapshot,reload_worker::Worker};
use std::{fs,path::{Path,PathBuf},time::{Duration,Instant,SystemTime}};

/// Exact model + NPCParam pairs from the supplied v0.4.1 seed, cross-checked
/// against the spoiler log. Phase suffixes are source labels, not kill states.
fn identity(enemy:&Enemy)->Option<(&'static str,&'static str)>{
    identity_label(enemy.model.as_str(),enemy.npc)
}
fn identity_label(model:&str,npc:u32)->Option<(&'static str,&'static str)>{
    Some(match (model,npc){
        ("c3160",316000)=>("Dragonslayer Armour","Armure de Tueur de Dragons"),
        ("c6020",602000)=>("Sister Friede","Soeur Friede"),
        ("c3040",304000)=>("Abyss Watchers","Veilleurs des Abysses"),
        ("c6200",620000)=>("Slave Knight Gael P2","Gael, le Chevalier-esclave P2"),
        ("c5140",514000)=>("Pontiff Sulyvahn","Grand maître Sulyvahn"),
        ("c5260",526000)=>("Yhorm the Giant","Yhorm le Géant"),
        ("c1320",132000)=>("Crystal Sage","Sage de cristal"),
        ("c5020",502001)=>("Demon in Pain & Demon from Below | Demon Prince","Démon abyssal & Démon blessé | Prince démoniaque"),
        ("c2240",224000)=>("Vordt of the Boreal Valley","Vordt de la Vallée boréale"),
        ("c5160",516000)=>("High Lord Wolnir","Chef suprême Wolnir"),
        ("c5280",528000)=>("Soul of Cinder","Âme des Cendres"),
        ("c5270",527000)=>("Dancer of the Boreal Valley","Danseuse de la Vallée boréale"),
        ("c5220",522000)=>("Deacons of the Deep","Diacres des Profondeurs"),
        ("c6201",620100)=>("Slave Knight Gael P1","Gael, le Chevalier-esclave P1"),
        ("c0000",21300)=>("Champion's Gravetender & Gravetender Greatwolf","Garde-stèle du Champion et Grand loup garde-stèle"),
        ("c3050",305000)=>("Old Demon King","Vieux Roi démoniaque"),
        ("c5110",511000)=>("Iudex Gundyr","Iudex Gundyr"),
        ("c2090",209000)=>("Oceiros, the Consumed King","Oceiros, le Roi illuminé"),
        ("c0000",21800)=>("Halflight, Spear of the Church","Aube, Lance de l'Église"),
        ("c5010",501000)=>("Nameless King","Roi sans nom"),
        ("c5250",525000)=>("Lorian, Elder Prince","Lorian, Prince aîné"),
        ("c5150",515000)=>("Aldrich, Devourer of Gods","Aldrich, le Dévoreur des Dieux"),
        ("c5250",525001)=>("Twin Princes Lothric and Lorian","Princes jumeaux Lothric et Lorian"),
        ("c3141",314100)=>("Ancient Wyvern","Vouivre ancienne"),
        ("c6211",621100)=>("Darkeater Midir","Midir, Fléau des Ténèbres"),
        ("c5180",518000)=>("Curse-rotted Greatwood","Arbre géant maudit"),
        ("c5110",511100)=>("Champion Gundyr","Gundyr le Champion"),
        ("c5030",503000)=>("King of the Storm","Roi de la Tempête"),
        ("c6020",602001)=>("Father Ariandel and Friede | Blackflame Friede","Père Ariandel et Friede | Friede, Flamme noire"),
        _=>return None,
    })
}
// Keep only the verified 25 vanilla encounters, using the active locale table.
// Remove only a leading numeric scaling prefix, not any other part of the name.
fn unscaled_name(name:&str)->&str{
    let name=name.trim();
    if let Some((prefix,rest))=name.strip_prefix('[').and_then(|s|s.split_once(']')){
        if !prefix.is_empty()&&prefix.bytes().all(|b|b.is_ascii_digit())&&!rest.trim().is_empty(){
            return rest.trim_start();
        }
    }
    name
}
fn vanilla_rows(catalog:&BossCatalog,fallback:&BossCatalog,mut complete:impl FnMut(u32)->Option<bool>)->Vec<BlindRow>{
    let mut rows=Vec::new();
    for encounter in ENCOUNTERS{
        let label=catalog.bosses.iter().find(|r|r.flag==encounter.flag)
            .or_else(||fallback.bosses.iter().find(|r|r.flag==encounter.flag))
            .map(|r|unscaled_name(&r.name).to_owned());
        let state=if label.is_some(){complete(encounter.flag)}else{None};
        rows.push(BlindRow{label,state});
    }
    sort_blind_rows(&mut rows);
    rows
}
fn sources_requested(cfg:&OverlayConfig)->bool{
    [cfg.data0_path.as_deref(),cfg.mapstudio_path.as_deref(),cfg.event_path.as_deref()]
        .into_iter().flatten().any(|s|!s.trim().is_empty())
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Paths{maps:PathBuf,events:PathBuf,data0:Option<PathBuf>,explicit:bool}
fn configured(base:&Path,value:Option<&str>)->Option<PathBuf>{
    value.map(str::trim).filter(|s|!s.is_empty()).map(|s|base.join(s))
}
fn paths(base:&Path,cfg:&OverlayConfig)->Option<Paths>{
    let data0=configured(base,cfg.data0_path.as_deref());
    let explicit_maps=configured(base,cfg.mapstudio_path.as_deref());
    let explicit_events=configured(base,cfg.event_path.as_deref());
    let explicit=explicit_maps.is_some()||explicit_events.is_some();
    let maps=match explicit_maps{
        Some(p)=>p,
        None=>data0.as_ref()?.parent()?.join("map").join("mapstudio"),
    };
    let events=explicit_events.unwrap_or_else(||maps.parent().and_then(Path::parent).unwrap_or(base).join("event"));
    // Missing automatic map/event sources stay unresolved; do not silently
    // substitute vanilla identities for a configured (possibly randomized) seed.
    // Explicit overrides are still supported for older configs.
    if !explicit && (!data0.as_ref().is_some_and(|p|p.is_file())||!maps.is_dir()||!events.is_dir()){return None;}
    Some(Paths{maps,events,data0,explicit})
}
type Stamp=Option<(u64,SystemTime)>;
fn stamp(p:&Path)->Stamp{
    let m=fs::metadata(p).ok()?;
    if !m.is_file(){return None;}
    Some((m.len(),m.modified().ok()?))
}
pub struct BlindRow{
    pub label:Option<String>,
    pub state:Option<bool>,
}
fn sort_blind_rows(rows:&mut [BlindRow]){
    rows.sort_by_cached_key(|r|(r.label.is_none(),r.label.as_deref().unwrap_or("").to_lowercase()));
}
// Keep a row for each of the 29 fixed randomizer anchors, even when a
// map or identity is unresolved. A two-phase encounter shares its kill flag.
fn phase_rows(mut label:impl FnMut(u32,u32)->Option<String>,mut complete:impl FnMut(u32)->Option<bool>)->Vec<BlindRow>{
    let mut rows=Vec::new();
    for encounter in ENCOUNTERS{
        let done=complete(encounter.flag);
        for &entity in encounter.entities{
            let label=label(encounter.flag,entity);
            let state=if label.is_some(){done}else{None};
            rows.push(BlindRow{label,state});
        }
    }
    sort_blind_rows(&mut rows);
    rows
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Request{
    vanilla:bool,
    paths:Option<Paths>,
    stamps:Vec<(PathBuf,Stamp)>,
}
impl Request{
    fn new(base:&Path,cfg:&OverlayConfig)->Self{
        let vanilla=!sources_requested(cfg);
        let paths=paths(base,cfg);
        let mut stamps=Vec::new();
        if let Some(p)=&paths{
            if let Some(data0)=&p.data0{stamps.push((data0.clone(),stamp(data0)));}
            let names:std::collections::BTreeSet<_>=ENCOUNTERS.iter().map(|e|e.map).collect();
            for name in names{
                for file in [p.maps.join(format!("{name}.msb.dcx")),p.events.join(format!("{name}.emevd.dcx"))]{
                    let mark=stamp(&file);stamps.push((file,mark));
                }
            }
        }
        Self{vanilla,paths,stamps}
    }
}
pub struct RealBosses{
    base:PathBuf,request:Request,maps:Option<MapSet>,last:Instant,
    loading:bool,error:Option<String>,worker:Option<Worker<(Request,MapSet)>>,
    en:BossCatalog,fr:BossCatalog,
}
impl RealBosses{
    pub fn new(base:&Path,cfg:&OverlayConfig)->Self{
        let request=Request::new(base,cfg);
        let loading=request.paths.is_some();
        let mut this=Self{base:base.to_owned(),request,maps:None,last:Instant::now(),loading,error:None,worker:None,
            en:BossCatalog::parse(include_str!("../../../tables/en/bosses.toml")).unwrap_or_default(),
            fr:BossCatalog::parse(include_str!("../../../tables/fr/bosses.toml")).unwrap_or_default()};
        this.start();
        this
    }
    fn start(&mut self){
        if !self.loading||self.worker.is_some(){return;}
        let request=self.request.clone();
        let Some(p)=request.paths.clone() else{self.loading=false;return;};
        match Worker::spawn("ds3-bosses-reload",move||{
            let maps=MapSet::load(&p.maps,&p.events);
            (request,maps)
        }){
            Ok(worker)=>self.worker=Some(worker),
            Err(e)=>{self.loading=false;self.error=Some(e);}
        }
    }
    pub fn poll(&mut self,cfg:&OverlayConfig){
        if self.last.elapsed()<Duration::from_secs(2){return;}
        self.last=Instant::now();
        let current=Request::new(&self.base,cfg);
        if current!=self.request{
            self.maps=None;
            self.loading=current.paths.is_some();
            self.error=None;
            self.request=current;
        }
        if self.worker.as_ref().is_some_and(|w|w.finished()){
            if let Some(worker)=self.worker.take(){
                match worker.finish(){
                    Ok((request,maps)) if request==self.request&&self.loading=>{
                        let latest=Request::new(&self.base,cfg);
                        if latest!=self.request{
                            self.loading=latest.paths.is_some();
                            self.request=latest;
                        }else if maps.unchanged(){
                            self.maps=Some(maps);
                            self.loading=false;
                        }else{
                            // A seed changed during parsing; retry with a fresh request.
                            self.maps=None;
                        }
                    }
                    Ok(_)=>{},
                    Err(e) if self.loading=>{self.loading=false;self.error=Some(e);}
                    Err(_)=>{},
                }
            }
        }
        self.start();
    }
    fn catalog(&self,fr:bool)->&BossCatalog{if fr{&self.fr}else{&self.en}}
    fn phase_label(&self,flag:u32,entity:u32,fr:bool)->Option<String>{
        let enemies=self.maps.as_ref()?.rows.get(&flag)?.as_ref().ok()?;
        let enemy=enemies.iter().find(|e|e.entity==entity)?;
        let names=identity(enemy)?;
        Some((if fr{names.1}else{names.0}).to_owned())
    }
    fn encounter_state(&self,flag:u32,fr:bool,s:&Snapshot)->Option<bool>{
        self.catalog(fr).bosses.iter().find(|r|r.flag==flag)?.state(s)
    }
    pub fn blind_rows(&self,fr:bool,s:&Snapshot,active:&BossCatalog)->Vec<BlindRow>{
        if self.request.vanilla{
            return vanilla_rows(active,self.catalog(fr),|flag|self.encounter_state(flag,fr,s));
        }
        phase_rows(|flag,entity|self.phase_label(flag,entity,fr),|flag|self.encounter_state(flag,fr,s))
    }
    pub fn mode_label(&self)->&'static str{
        if self.request.vanilla{"Vanilla Real-bosses"}else{"Randomizer Real-bosses"}
    }
    pub fn status(&self)->String{
        if self.request.vanilla{return self.mode_label().into();}
        if self.loading{return "Real-bosses (loading...)".into();}
        if let Some(e)=&self.error{return format!("Real-bosses unavailable: {e}");}
        if self.request.paths.is_none(){return "Real-bosses unavailable: seed map/event files not found".into();}
        let total:usize=ENCOUNTERS.iter().map(|e|e.entities.len()).sum();
        let mapped:usize=ENCOUNTERS.iter().map(|e|e.entities.iter().filter(|&&id|self.phase_label(e.flag,id,false).is_some()).count()).sum();
        format!("Real-bosses: {mapped}/{total} identities resolved")
    }
    #[cfg(feature="dev-tools")]
    pub fn report(&self,s:&Snapshot)->String{
        let mut out=format!("DS3 Real-bosses diagnostic V{}\n{}\n",env!("CARGO_PKG_VERSION"),self.status());
        if self.request.vanilla{
            out.push_str("Vanilla: one row per encounter flag.\n");
            for encounter in ENCOUNTERS{
                let state=self.encounter_state(encounter.flag,false,s);
                let label=self.en.bosses.iter().find(|r|r.flag==encounter.flag)
                    .map(|r|unscaled_name(&r.name)).unwrap_or("unknown");
                out.push_str(&format!("{} | {} | state {:?}\n",encounter.flag,label,state));
            }
            return out;
        }
        if let Some(p)=&self.request.paths{
            out.push_str(&format!("Discovery: {}\nData0: {:?}\nMapstudio: {}\nEvent: {}\n",
                if p.explicit{"explicit override"}else{"automatic from data0_path"},p.data0,p.maps.display(),p.events.display()));
        }
        if let Some(m)=&self.maps{out.push_str(&m.report());}
        out.push_str("Completion states are shared by all phases of an encounter.\n");
        for encounter in ENCOUNTERS{
            for &entity in encounter.entities{
                let label=self.phase_label(encounter.flag,entity,false);
                let state=if label.is_some(){self.encounter_state(encounter.flag,false,s)}else{None};
                out.push_str(&format!("{} | entity {} | {} | state {:?}\n",encounter.flag,entity,label.unwrap_or_else(||"unknown".into()),state));
            }
        }
        out
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn e(model:&str,npc:u32)->Enemy{Enemy{entity:4000800,model:model.into(),npc,think:npc}}
    #[test] fn mode_labels_follow_requested_source(){
        let base=std::env::temp_dir();
        let vanilla=OverlayConfig::default();
        let cfg=OverlayConfig{data0_path:Some("missing/Data0.bdt".into()),..Default::default()};
        let mut real=RealBosses::new(&base,&vanilla);
        assert_eq!(real.mode_label(),"Vanilla Real-bosses");
        real.last=Instant::now()-Duration::from_secs(3);
        real.poll(&cfg);
        assert_eq!(real.mode_label(),"Randomizer Real-bosses");
        real.last=Instant::now()-Duration::from_secs(3);
        real.poll(&vanilla);
        assert_eq!(real.mode_label(),"Vanilla Real-bosses");
    }
    #[test] fn vanilla_25_unscaled_encounters(){
        for table in [include_str!("../../../tables/en/bosses.toml"),include_str!("../../../tables/fr/bosses.toml")]{
            let catalog=BossCatalog::parse(table).unwrap();
            let rows=vanilla_rows(&catalog,&catalog,|flag|Some(flag==13410830));
            assert_eq!(rows.len(),25);
            assert!(rows.iter().all(|row|row.label.as_ref().is_some_and(|s|!s.starts_with('['))));
            assert_eq!(rows.iter().filter(|row|row.state==Some(true)).count(),1);
            let expected:std::collections::BTreeSet<_>=catalog.bosses.iter().map(|r|unscaled_name(&r.name)).collect();
            let actual:std::collections::BTreeSet<_>=rows.iter().filter_map(|row|row.label.as_deref()).collect();
            assert_eq!(actual,expected);
        }
        assert_eq!(unscaled_name("[16] Lorian | Lothric"),"Lorian | Lothric");
        assert_eq!(unscaled_name("[Boss] Name"),"[Boss] Name");
        assert_eq!(unscaled_name("[16]"),"[16]");
        assert!(!sources_requested(&OverlayConfig::default()));
        let cfg=OverlayConfig{data0_path:Some("missing/Data0.bdt".into()),..Default::default()};
        assert!(sources_requested(&cfg));
    }
    #[test] fn request_tracks_seed_map_changes(){
        let base=std::env::temp_dir().join(format!("ds3-boss-hot-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(base.join("map/mapstudio")).unwrap();
        fs::create_dir_all(base.join("event")).unwrap();
        let mut cfg=OverlayConfig::default();
        let vanilla=Request::new(&base,&cfg);
        assert!(vanilla.vanilla);
        cfg.data0_path=Some("Data0.bdt".into());
        fs::write(base.join("Data0.bdt"),b"seed").unwrap();
        let missing=Request::new(&base,&cfg);
        assert!(!missing.vanilla);
        fs::write(base.join("map/mapstudio/m40_00_00_00.msb.dcx"),b"map1").unwrap();
        let seed1=Request::new(&base,&cfg);
        assert_ne!(missing,seed1);
        fs::write(base.join("map/mapstudio/m40_00_00_00.msb.dcx"),b"map22").unwrap();
        assert_ne!(seed1,Request::new(&base,&cfg));
        cfg.data0_path=None;
        assert_eq!(Request::new(&base,&cfg),vanilla);
        fs::remove_dir_all(base).unwrap();
    }
    #[test] fn auto_discovery_and_overrides(){
        use std::{fs,time::{SystemTime,UNIX_EPOCH}};
        let id=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let base=std::env::temp_dir().join(format!("ds3-real-paths-{}-{id}",std::process::id()));
        fs::create_dir_all(base.join("seed")).unwrap();
        let mut cfg=OverlayConfig::default();
        assert!(paths(&base,&cfg).is_none());
        cfg.data0_path=Some("seed/Data0.bdt".into());
        fs::write(base.join("seed/Data0.bdt"),b"test").unwrap();
        assert!(paths(&base,&cfg).is_none()); // item-only
        fs::create_dir_all(base.join("seed/map/mapstudio")).unwrap();
        assert!(paths(&base,&cfg).is_none()); // incomplete automatic layout
        fs::create_dir_all(base.join("seed/event")).unwrap();
        let auto=paths(&base,&cfg).unwrap();
        assert_eq!(auto.maps,base.join("seed/map/mapstudio"));
        assert_eq!(auto.events,base.join("seed/event"));
        assert!(!auto.explicit);
        cfg.event_path=Some("custom-events".into());
        let custom_event=paths(&base,&cfg).unwrap();
        assert_eq!(custom_event.maps,auto.maps);
        assert_eq!(custom_event.events,base.join("custom-events"));
        assert!(custom_event.explicit);
        cfg.mapstudio_path=Some("other/map/mapstudio".into());
        assert_eq!(paths(&base,&cfg).unwrap().maps,base.join("other/map/mapstudio"));
        cfg.data0_path=None;
        cfg.event_path=None;
        let enemy_only=paths(&base,&cfg).unwrap();
        assert_eq!(enemy_only.events,base.join("other/event"));
        assert!(enemy_only.data0.is_none());
        cfg.mapstudio_path=Some("  ".into());
        assert!(paths(&base,&cfg).is_none());
        fs::remove_dir_all(&base).unwrap();
    }
    #[test] fn blind_sort_preserves_unknown_and_duplicate_encounters(){
        let mut rows=vec![
            BlindRow{label:None,state:None},
            BlindRow{label:Some("Z".into()),state:Some(false)},
            BlindRow{label:Some("a".into()),state:Some(true)},
            BlindRow{label:Some("a".into()),state:Some(false)},
        ];
        sort_blind_rows(&mut rows);
        assert_eq!(rows.iter().map(|r|r.label.as_deref()).collect::<Vec<_>>(),vec![Some("a"),Some("a"),Some("Z"),None]);
        assert_eq!(rows.iter().filter(|r|r.state==Some(true)).count(),1);
    }
    #[test] fn phase_rows_keep_29_anchors_and_share_only_encounter_completion(){
        let two=ENCOUNTERS.iter().find(|e|e.entities.len()==2).unwrap();
        let single=ENCOUNTERS.iter().find(|e|e.entities.len()==1).unwrap();
        let rows=phase_rows(|_,id|Some(format!("Boss {id}")),|flag|Some(flag==two.flag||flag==single.flag));
        assert_eq!(rows.len(),29);
        assert_eq!(rows.iter().filter(|r|r.state==Some(true)).count(),3);
        let rows=phase_rows(|_,id|if id==two.entities[0]{None}else{Some("Same boss".into())},|flag|Some(flag==two.flag));
        assert_eq!(rows.len(),29);
        assert_eq!(rows.iter().filter(|r|r.state==Some(true)).count(),1);
        assert_eq!(rows.iter().filter(|r|r.label.is_none()&&r.state.is_none()).count(),1);
        let rows=phase_rows(|_,_|None,|_|Some(true));
        assert_eq!(rows.len(),29);
        assert!(rows.iter().all(|r|r.state.is_none()));
    }
    #[test] fn requested_real_boss_labels(){
        assert_eq!(identity(&e("c5020",502001)).unwrap().0,"Demon in Pain & Demon from Below | Demon Prince");
        assert_eq!(identity(&e("c5020",502001)).unwrap().1,"Démon abyssal & Démon blessé | Prince démoniaque");
        assert_eq!(identity(&e("c6020",602001)).unwrap().0,"Father Ariandel and Friede | Blackflame Friede");
        assert_eq!(identity(&e("c6201",620100)).unwrap().0,"Slave Knight Gael P1");
        assert_eq!(identity(&e("c6200",620000)).unwrap().0,"Slave Knight Gael P2");
        assert_eq!(identity(&e("c6020",602000)).unwrap().0,"Sister Friede");
        assert_eq!(identity(&e("c5250",525001)).unwrap().0,"Twin Princes Lothric and Lorian");
        assert_eq!(identity(&e("c5250",525000)).unwrap().0,"Lorian, Elder Prince");
    }
    #[test] fn exact_identity_pairs(){
        assert_eq!(identity(&e("c3160",316000)).unwrap().0,"Dragonslayer Armour");
        assert!(identity(&e("c3160",511000)).is_none());
        assert_ne!(identity(&e("c0000",21300)),identity(&e("c0000",21800)));
        assert_ne!(identity(&e("c5110",511000)),identity(&e("c5110",511100)));
        assert!(identity(&e("c0000",99999)).is_none());
    }
}
