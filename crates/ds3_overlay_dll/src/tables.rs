//! Runtime data tables: bounded reads, fallback and last-valid hot reload.
//! All game-memory policies remain in the existing Reader and trackers.
use crate::{region::Catalog, checks, locale, randomizer::{Randomizer,Mode}, trackers::{BossCatalog,ItemCatalog}};
use std::{io::{self, Read},path::{Path,PathBuf},time::{Duration,Instant}};

const BOSSES_EN:&str=include_str!("../../../tables/en/bosses.toml");
const REGIONS_EN:&str=include_str!("../../../tables/en/regions.toml");
const CHECKS_EN:&str=include_str!("../../../tables/en/checks.toml");
const GOODS:&str=include_str!("../../../tables/goods.toml");
const MAX_BYTES:u64=1024*1024;
type Source=(String,Result<String,String>);

fn read_source(paths:&[PathBuf],fallback:&str)->Source {
    for path in paths {
        match std::fs::File::open(path) {
            Ok(f)=>{
                let mut bytes=Vec::new();
                let result=f.take(MAX_BYTES+1).read_to_end(&mut bytes).map_err(|e|e.to_string())
                    .and_then(|_|if bytes.len() as u64>MAX_BYTES {Err("Table exceeds 1 MiB".into())}
                    else {String::from_utf8(bytes).map_err(|e|e.to_string())});
                return (path.display().to_string(),result);
            }
            Err(e) if e.kind()==io::ErrorKind::NotFound=>continue,
            Err(e)=>return (path.display().to_string(),Err(e.to_string())),
        }
    }
    ("embedded English/default".into(),Ok(fallback.into()))
}
fn localized(base:&Path,lang:&str,name:&str)->Vec<PathBuf> {
    let mut paths=Vec::new();
    if lang=="fr" {paths.push(base.join("tables/fr").join(name));}
    paths.push(base.join("tables/en").join(name));
    paths.push(base.join(name)); // legacy path, only if new tables are missing
    paths
}
fn goods_paths(base:&Path)->Vec<PathBuf> {vec![base.join("tables/goods.toml"),base.join("items.toml")]}

struct Table<T> {
    value:T,
    seen:Option<Source>,
    parse:fn(&str)->Result<T,String>,
    fallback:&'static str,
}
impl<T:Default> Table<T> {
    fn new(parse:fn(&str)->Result<T,String>,fallback:&'static str)->Self {
        let value=parse(fallback).unwrap_or_else(|e|{tracing::error!(%e,"Embedded table invalid");T::default()});
        Self{value,seen:None,parse,fallback}
    }
    fn poll(&mut self,paths:&[PathBuf])->bool {
        let source=read_source(paths,self.fallback);
        if self.seen.as_ref()==Some(&source) {return false;}
        let result=source.1.as_ref().map_err(|e|e.clone()).and_then(|text|(self.parse)(text));
        let changed=match result {
            Ok(value)=>{self.value=value;tracing::info!(path=%source.0,"Data table loaded");true}
            Err(e)=>{tracing::warn!(path=%source.0,%e,"Invalid data table; preserving last valid table");false}
        };
        self.seen=Some(source);
        changed
    }
}
pub(crate) struct Tables {
    base:PathBuf,
    bosses:Table<BossCatalog>,
    regions:Table<Catalog>,
    goods:Table<ItemCatalog>,
    checks:Table<checks::Catalog>,
    randomizer:Option<Randomizer>,
    last:Instant,
    locale:locale::Selection,
    requested:Option<String>,
}
impl Tables {
    pub fn new(base:PathBuf,requested:Option<&str>)->Self {
        let mut t=Self{base,bosses:Table::new(BossCatalog::parse,BOSSES_EN),
            regions:Table::new(Catalog::parse,REGIONS_EN),goods:Table::new(ItemCatalog::parse,GOODS),
            checks:Table::new(checks::Catalog::parse,CHECKS_EN),
            randomizer:None,last:Instant::now(),locale:locale::resolve(requested,false),requested:requested.map(str::to_owned)};
        tracing::info!(language=t.locale.language,source=t.locale.source,"Table language selected");
        t.refresh();t
    }
    pub fn configure_randomizer(&mut self,cfg:&ds3_overlay_common::OverlayConfig){
        let randomizer=Randomizer::new(&self.base,cfg);
        self.checks.value.resolve(randomizer.mode());
        self.randomizer=Some(randomizer);
    }
    pub fn randomizer_status(&self)->String{
        self.randomizer.as_ref().map(|r|r.mode().status()).unwrap_or_else(||Mode::Vanilla.status())
    }
    pub fn language(&self)->&'static str {self.locale.language}
    pub fn bosses(&self)->&BossCatalog {&self.bosses.value}
    pub fn regions(&self)->&Catalog {&self.regions.value}
    pub fn goods(&self)->&ItemCatalog {&self.goods.value}
    pub fn checks(&self)->&checks::Catalog {&self.checks.value}
    pub fn extra_flag_ids(&self)->Vec<u32> {
        let mut ids=self.goods().extra_flag_ids();
        ids.extend(self.checks().extra_flag_ids());
        ids.sort_unstable();ids.dedup();ids
    }
    fn refresh(&mut self)->bool {
        let b=self.bosses.poll(&localized(&self.base,self.locale.language,"bosses.toml"));
        let r=self.regions.poll(&localized(&self.base,self.locale.language,"regions.toml"));
        let g=self.goods.poll(&goods_paths(&self.base));
        let c=self.checks.poll(&localized(&self.base,self.locale.language,"checks.toml"));
        if c {if let Some(randomizer)=&self.randomizer {self.checks.value.resolve(randomizer.mode());}}
        b||r||g||c
    }
    pub fn poll(&mut self,requested:Option<&str>,cfg:&ds3_overlay_common::OverlayConfig)->bool {
        if self.requested.as_deref()==requested && self.last.elapsed()<Duration::from_secs(2) {return false;}
        self.requested=requested.map(str::to_owned);
        let selected=locale::resolve(requested,true);
        let language_changed=self.locale.language!=selected.language;
        if self.locale!=selected {
            tracing::info!(language=selected.language,source=selected.source,"Table language selected");
        }
        self.locale=selected;self.last=Instant::now();
        let changed=if let Some(r)=&mut self.randomizer {r.poll(&self.base,cfg)}else{false};
        let refreshed=self.refresh();
        if changed {if let Some(r)=&self.randomizer{self.checks.value.resolve(r.mode());}}
        refreshed||changed||language_changed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_goods_catalog_when_external_files_absent() {
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir=std::env::temp_dir().join(format!("ds3-embedded-goods-{}-{stamp}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let tables=Tables::new(dir.clone(),Some("en"));
        let embedded=ItemCatalog::parse(GOODS).unwrap();
        let ids=|catalog:&ItemCatalog|catalog.groups.iter().flat_map(|g|g.items.iter().map(|r|(r.id,r.flag))).collect::<Vec<_>>();
        assert_eq!(ids(tables.goods()),ids(&embedded));
        assert_eq!(ids(tables.goods()).len(),55);
        std::fs::remove_dir(&dir).unwrap();
    }
    #[test] fn locales_preserve_flag_and_region_identity() {
        let en=BossCatalog::parse(BOSSES_EN).unwrap();
        let fr=BossCatalog::parse(include_str!("../../../tables/fr/bosses.toml")).unwrap();
        assert_eq!(en.bosses.len(),25);
        assert_eq!(en.bosses.iter().map(|r|(r.flag,r.region.as_str(),r.dlc)).collect::<Vec<_>>(),
            fr.bosses.iter().map(|r|(r.flag,r.region.as_str(),r.dlc)).collect::<Vec<_>>());
        assert_ne!(en.bosses[1].name,fr.bosses[1].name);
        assert_ne!(fr.bosses[1].region,fr.bosses[1].display_region());
        let fr_regions=Catalog::parse(include_str!("../../../tables/fr/regions.toml")).unwrap();
        let name=fr_regions.subregion(Some(0x28000000),Some(400102));
        let en_regions=Catalog::parse(REGIONS_EN).unwrap();
        assert_eq!(name,en_regions.subregion(Some(0x28000000),Some(400102)));
    }
    #[test] fn invalid_update_keeps_last_valid_and_missing_uses_embedded() {
        let dir=std::env::temp_dir().join(format!("ds3-table-test-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file=dir.join("boss-test.toml");
        let mut t=Table::new(BossCatalog::parse,BOSSES_EN);
        std::fs::write(&file,"bosses = []").unwrap();
        assert!(t.poll(&[file.clone()]));assert!(t.value.bosses.is_empty());
        std::fs::write(&file,"invalid = [").unwrap();
        assert!(!t.poll(&[file.clone()]));assert!(t.value.bosses.is_empty());
        std::fs::remove_file(&file).unwrap();
        assert!(t.poll(&[file]));assert_eq!(t.value.bosses.len(),25);
        let _=std::fs::remove_dir(&dir);
    }
}
