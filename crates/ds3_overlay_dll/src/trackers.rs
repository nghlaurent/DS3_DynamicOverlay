//! Configurable catalog, independent of the validated tracking algorithms.
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BossCatalog { pub bosses: Vec<BossRow> }
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BossRow {
    pub name: String, pub region: String, pub region_name: Option<String>, pub place: Option<String>, pub flag: u32, pub dlc: bool,
}
impl Default for BossCatalog {
    fn default() -> Self {
        Self { bosses: crate::bosses::BOSSES.iter().enumerate().map(|(i, &(region,name,flag))|
            BossRow { name: name.into(), region: region.into(), region_name:None, place:None, flag, dlc: i>=19 }).collect() }
    }
}
impl BossRow {
    pub fn display_region(&self)->&str {self.region_name.as_deref().unwrap_or(&self.region)}
    pub fn display_place(&self)->&str {self.place.as_deref().unwrap_or_else(||self.display_region())}
    pub fn vanilla_index(&self) -> Option<usize> {
        crate::bosses::BOSSES.iter().position(|&(_,_,id)| id==self.flag)
    }
    pub fn state(&self, s: &crate::game::Snapshot) -> Option<bool> {
        if let Some(i)=self.vanilla_index() { s.bosses[i] }
        else { s.custom_bosses.get(&self.flag).copied().flatten() }
    }
}
fn valid_label(s: &str) -> bool {
    !s.trim().is_empty() && s.len()<=256 && !s.chars().any(|c| c.is_control())
}
impl BossCatalog {
    fn validate(&self) -> Result<(), String> {
        if self.bosses.len()>128 { return Err("Maximum 128 boss rows".into()); }
        let mut ids=BTreeSet::new();
        for row in &self.bosses {
            if !valid_label(&row.name) || !valid_label(&row.region) || row.region_name.as_ref().is_some_and(|s|!valid_label(s)) || row.place.as_ref().is_some_and(|s|!valid_label(s)) { return Err("Invalid boss name/region/place".into()); }
            // Only the already implemented regional group 1 lookup, not global flags.
            if !(10_000_000..20_000_000).contains(&row.flag) || !ids.insert(row.flag) {
                return Err(format!("Unsupported or duplicate boss flag: {}",row.flag));
            }
        }
        Ok(())
    }
    pub fn custom_ids(&self) -> Vec<u32> {
        self.bosses.iter().filter(|r| r.vanilla_index().is_none()).map(|r|r.flag).collect()
    }
    pub fn counts(&self, s: &crate::game::Snapshot, dlc: Option<bool>) -> String {
        let (mut done,mut unknown,mut total)=(0,0,0);
        for row in self.bosses.iter().filter(|r| dlc.map_or(true,|v| v==r.dlc)) {
            total+=1;
            match row.state(s) { Some(true)=>done+=1, None=>unknown+=1, _=>{} }
        }
        if unknown==0 { format!("{done}/{total}") } else { format!("{done}/{total} ({unknown} unknown)") }
    }
    pub(crate) fn parse(text:&str)->Result<Self,String> {
        let c:Self=toml::from_str(text).map_err(|e|e.to_string())?; c.validate()?; Ok(c)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Kind { Upgrades, Cinders, Coals, Keys, Materials, Custom, Rings }
impl Kind {
    pub fn index(self) -> usize {
        match self { Self::Upgrades=>0, Self::Cinders=>1, Self::Coals=>2, Self::Keys=>3, Self::Materials=>4, Self::Custom=>5, Self::Rings=>6 }
    }
    fn vanilla(index: usize) -> Self {
        // Infusions share the material quantity/storage/visibility policy.
        [Self::Upgrades,Self::Cinders,Self::Coals,Self::Keys,Self::Materials,Self::Materials,Self::Rings][index]
    }
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Storage { Primary, Combined }
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemRow {
    pub id: u32, pub name: String, pub key: Option<String>, pub file: Option<String>,
    pub target: Option<u32>, pub storage: Option<Storage>,
    pub flag: Option<u32>,
}
impl ItemRow {
    /// Registry file is an optional PNG filename (not a path).
    pub fn icon_key(&self)->Option<&str> {
        self.file.as_deref().and_then(|f|f.strip_suffix(".png")).or(self.key.as_deref())
    }

    pub fn vanilla(&self) -> Option<(Kind,usize)> {
        crate::items::GROUPS.iter().enumerate().find_map(|(g,(_,rows))|
            rows.iter().position(|&(id,_)|id==self.id).map(|i|(Kind::vanilla(g),i)))
    }
    pub fn combined(&self) -> bool {
        if let Some((kind,_))=self.vanilla() { matches!(kind,Kind::Cinders|Kind::Coals|Kind::Keys) }
        else { matches!(self.storage,Some(Storage::Combined)) }
    }
    pub fn flag_state(&self, s: &crate::game::Snapshot) -> Option<bool> {
        self.flag.and_then(|id| s.item_flag(id))
    }
    pub fn custom_mapping(&self) -> bool {
        self.flag.is_some() && self.flag != historical_flag(self.id)
    }
    pub fn upgrade_target(&self) -> u32 {
        self.target.unwrap_or(if self.id==0x4000085D {11} else {10})
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemGroup { pub kind: Kind, pub name: String, pub items: Vec<ItemRow> }
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemCatalog { pub groups: Vec<ItemGroup>, pub schema_version: Option<u32> }

// Historical fallback and provenance only. At runtime the row flag is authoritative.
fn historical_flag(id:u32)->Option<u32> {
    match id {
        0x4000084B=>Some(9213), 0x4000084C=>Some(9212), 0x4000084D=>Some(9214), 0x4000084E=>Some(9211),
        0x40000837=>Some(300), 0x40000838=>Some(301), 0x40000839=>Some(302), 0x4000083A=>Some(303),
        _=>crate::key_tracking::mappings().find(|&(key,_)|key==id).map(|(_,flag)|flag),
    }
}
impl Default for ItemCatalog {
    fn default() -> Self {
        let mut catalog=Self { schema_version: Some(2), groups: crate::items::GROUPS.iter().enumerate().map(|(g,&(name,rows))|
            ItemGroup { kind: Kind::vanilla(g), name:name.into(), items:rows.iter().map(|&(id,name)|
                ItemRow { id,name:name.into(),key:None,file:None,target:None,storage:None,flag:historical_flag(id) }).collect() }).collect() };
        catalog.normalize(); catalog
    }
}
fn valid_key(s:&str)->bool {
    s.len()<=120 && s.as_bytes().first().is_some_and(|c|c.is_ascii_lowercase())
        && s.bytes().all(|c|c.is_ascii_lowercase()||c.is_ascii_digit()||matches!(c,b'_'|b'-'))
}
fn valid_icon_file(s:&str)->bool {
    s.strip_suffix(".png").is_some_and(|stem|!stem.is_empty()&&stem.len()<=120&&stem!="."&&stem!=".."
        && stem.bytes().all(|c|c.is_ascii_alphanumeric()||matches!(c,b'_'|b'-'|b'.')))
}
fn normalize_name(s:&str)->String {
    s.chars().filter(|c|c.is_ascii_alphanumeric()).map(|c|c.to_ascii_lowercase()).collect()
}
impl ItemCatalog {
    pub fn lookup(&self,key:&str)->Option<(Kind,&ItemRow)> {
        let rows=||self.groups.iter().flat_map(|g|g.items.iter().map(move|r|(g.kind,r)));
        let id=key.strip_prefix("0x").or_else(||key.strip_prefix("0X"))
            .and_then(|v|u32::from_str_radix(v,16).ok()).or_else(||key.parse::<u32>().ok());
        if let Some(id)=id { return rows().find(|(_,r)|r.id==id); }
        if let Some(row)=rows().find(|(_,r)|r.key.as_deref().is_some_and(|k|k.eq_ignore_ascii_case(key))) {return Some(row);}
        let norm=normalize_name(key);
        if norm.is_empty() {return None;}
        let mut matches=rows().filter(|(_,r)|normalize_name(&r.name)==norm);
        let first=matches.next()?;
        if matches.next().is_some() {None} else {Some(first)}
    }
    /// Registry PNG basenames and legacy raw-ID basenames, loaded at injection.
    pub fn icon_keys(&self)->Vec<String> {
        let mut out=BTreeSet::new();
        for row in self.groups.iter().flat_map(|g|&g.items) {
            if let Some(k)=row.icon_key() {out.insert(k.to_owned());}
            out.insert(format!("0x{:08X}",row.id));
        }
        out.into_iter().collect()
    }
    fn validate(&self) -> Result<(),String> {
        if self.groups.len()>32 { return Err("Maximum 32 item groups".into()); }
        if !matches!(self.schema_version,None|Some(1)|Some(2)) { return Err("Unsupported item schema version".into()); }
        let mut ids=BTreeSet::new();
        let mut flags=BTreeSet::new();
        let mut keys=BTreeSet::new();
        for group in &self.groups {
            if !valid_label(&group.name) { return Err("Invalid category name".into()); }
            for row in &group.items {
                if !valid_label(&row.name) || row.id==0 || row.id==u32::MAX || !ids.insert(row.id) || ids.len()>512 {
                    return Err(format!("Invalid or duplicate item ID: 0x{:08X}",row.id));
                }
                if let Some(key)=&row.key {
                    if !valid_key(key)||!keys.insert(key.as_str()) {return Err(format!("Invalid or duplicate goods key: {key}"));}
                }
                if row.file.as_deref().is_some_and(|file|!valid_icon_file(file)) {
                    return Err(format!("Invalid PNG filename for 0x{:08X}",row.id));
                }
                if group.kind==Kind::Rings && (row.id&0xF0000000!=0x20000000 || row.flag.is_some() || row.target.is_some() || matches!(row.storage,Some(Storage::Combined))) {
                    return Err(format!("Invalid ring registry entry 0x{:08X}",row.id));
                }
                if let Some((kind,_))=row.vanilla() {
                    if group.kind!=kind || row.storage.is_some() {
                        return Err(format!("Validated item 0x{:08X} must retain its tracking kind/storage",row.id));
                    }
                } else if !matches!(group.kind,Kind::Custom|Kind::Keys|Kind::Cinders|Kind::Coals|Kind::Rings) || row.storage.is_none() {
                    return Err(format!("New item 0x{:08X} requires custom/keys/cinders/coals/rings group and explicit storage",row.id));
                }
                if let Some(flag)=row.flag {
                    if !matches!(group.kind,Kind::Cinders|Kind::Coals|Kind::Keys|Kind::Custom) ||
                        !crate::bosses::supported_item_flag(flag) || !flags.insert(flag) || flags.len()>128 {
                        return Err(format!("Unsupported/duplicate item flag {} for 0x{:08X}",flag,row.id));
                    }
                }
                if let Some(target)=row.target {
                    if target==0 || target>100_000 || !matches!(group.kind,Kind::Upgrades|Kind::Materials|Kind::Custom) {
                        return Err(format!("Invalid target for 0x{:08X}",row.id));
                    }
                }
            }
        }
        Ok(())
    }
    /// Legacy V0.6 files contain no flags. Restore their previously implicit
    /// mappings in memory, without changing the user file. Schema 2 is explicit.
    fn normalize(&mut self) {
        // A V0.8.15 or older goods/items file may not contain the new keys.
        // Derive only missing keys by ID from the embedded shipped table; keep
        // all user tracking parameters, names and flags authoritative.
        if let Ok(reference)=toml::from_str::<Self>(include_str!("../../../tables/goods.toml")) {
            for row in self.groups.iter_mut().flat_map(|g|&mut g.items) {
                if row.key.is_none() {
                    row.key=reference.groups.iter().flat_map(|g|&g.items)
                        .find(|r|r.id==row.id).and_then(|r|r.key.clone());
                }
            }
        }
        if self.schema_version != Some(2) {
            for group in &mut self.groups {
                for row in &mut group.items {
                    if row.flag.is_none() {row.flag=historical_flag(row.id);}
                }
            }
        }
    }
    pub fn extra_flag_ids(&self) -> Vec<u32> {
        self.groups.iter().flat_map(|g| &g.items).filter_map(|r|r.flag)
            .filter(|&id|!crate::game::Snapshot::historical_item_flag(id)).collect()
    }
    pub(crate) fn parse(text:&str)->Result<Self,String> {
        let mut catalog:Self=toml::from_str(text).map_err(|e|e.to_string())?;
        catalog.normalize();
        catalog.validate()?;
        Ok(catalog)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn registry_resolves_text_raw_decimal_and_names() {
        let c=ItemCatalog::parse(include_str!("../../../tables/goods.toml")).unwrap();
        let rows:Vec<_>=c.groups.iter().flat_map(|g|&g.items).collect();
        assert_eq!(rows.len(),55);
        for r in rows {
            let key=r.key.as_deref().unwrap();
            assert_eq!(c.lookup(key).unwrap().1.id,r.id);
            assert_eq!(c.lookup(&key.to_ascii_uppercase()).unwrap().1.id,r.id);
            assert_eq!(c.lookup(&format!("0x{:08X}",r.id)).unwrap().1.id,r.id);
            assert_eq!(c.lookup(&r.id.to_string()).unwrap().1.id,r.id);
            assert_eq!(c.lookup(&r.name).unwrap().1.id,r.id);
            assert_eq!(r.icon_key(),Some(key));
        }
        assert!(c.lookup("unknown_item_xyz").is_none());
    }
    #[test] fn ring_catalog_uses_accessory_ids_without_flags() {
        let c=ItemCatalog::parse(include_str!("../../../tables/goods.toml")).unwrap();
        let g=c.groups.iter().find(|g|g.kind==Kind::Rings).unwrap();
        assert_eq!(g.items.len(),9);
        assert_eq!(g.items.iter().map(|r|r.id).collect::<Vec<_>>(),crate::rings::TRACKED.iter().map(|(id,_)|*id).collect::<Vec<_>>());
        assert!(g.items.iter().all(|r| r.flag.is_none() && r.target.is_none() && !r.combined()));
    }
    #[test] fn legacy_keys_and_file_override() {
        let legacy="schema_version=2\n[[groups]]\nkind='materials'\nname='Materials'\n[[groups.items]]\nid=0x40000460\nname='Renamed'\n";
        let c=ItemCatalog::parse(legacy).unwrap();
        let r=c.lookup("refined_gem").unwrap().1;
        assert_eq!(r.name,"Renamed");assert_eq!(r.icon_key(),Some("refined_gem"));assert!(r.flag.is_none());
        let custom=format!("{legacy}key='my_refined'\nfile='my_icon.png'\n");
        let c=ItemCatalog::parse(&custom).unwrap();
        assert_eq!(c.lookup("my_refined").unwrap().1.icon_key(),Some("my_icon"));
        assert!(c.icon_keys().contains(&"my_icon".into()));
        assert!(c.icon_keys().contains(&"0x40000460".into()));
        assert!(ItemCatalog::parse(&format!("{legacy}file='../icon.png'")).is_err());
        assert!(ItemCatalog::parse(&format!("{legacy}key='0x40000460'")).is_err());
        let duplicate=format!("{legacy}key='same'\n[[groups.items]]\nid=0x4000044C\nname='Heavy'\nkey='same'");
        assert!(ItemCatalog::parse(&duplicate).is_err());
    }
    #[test] fn default_catalogs_valid() {
        let b=BossCatalog::default(); let i=ItemCatalog::default();
        assert!(b.validate().is_ok()); assert!(i.validate().is_ok());
        assert_eq!(b.bosses.len(),25); assert_eq!(b.bosses.iter().filter(|x|x.dlc).count(),6);
        assert!(b.custom_ids().is_empty()); assert_eq!(i.groups[3].items.len(),14);
    }
    #[test] fn infusion_quantities_use_primary_inventory() {
        let c=ItemCatalog::default();
        let g=c.groups.iter().find(|g|g.name=="Infusions").unwrap();
        assert_eq!(g.kind,Kind::Materials);
        assert_eq!(g.items.len(),16);
        let mut inv=crate::items::Inventory{slots:2,entries:Default::default(),secondary:Some((1,Default::default()))};
        let refined=g.items.iter().find(|r|r.id==0x40000460).unwrap();
        assert!(!refined.combined());
        assert!(g.items.iter().all(|r|r.flag.is_none()&&!r.combined()));
        inv.entries.insert(refined.id,3);
        inv.secondary.as_mut().unwrap().1.insert(refined.id,99);
        assert_eq!(inv.quantity(refined.id,refined.combined()),Some(3));
        inv.entries.insert(refined.id,2);
        assert_eq!(inv.quantity(refined.id,refined.combined()),Some(2));
        inv.entries.remove(&refined.id);
        assert_eq!(inv.quantity(refined.id,refined.combined()),Some(0));
    }
    #[test] fn duplicate_ids_rejected() {
        let mut b=BossCatalog::default(); b.bosses[1].flag=b.bosses[0].flag;
        assert!(b.validate().is_err());
        let mut i=ItemCatalog::default(); i.groups[0].items[1].id=i.groups[0].items[0].id;
        assert!(i.validate().is_err());
    }
    #[test] fn reorder_preserves_id_mapping() {
        let mut b=BossCatalog::default(); b.bosses.reverse();
        assert_eq!(b.bosses[0].vanilla_index(),Some(24)); assert!(b.validate().is_ok());
        let mut i=ItemCatalog::default(); i.groups[1].items.reverse();
        assert_eq!(i.groups[1].items[0].vanilla(),Some((Kind::Cinders,3)));
        assert!(i.validate().is_ok());
    }
    #[test] fn custom_rows_and_targets() {
        // 14000101 is the existing Coiled Sword event, used here only as a
        // synthetic custom checklist row; not a new boss mapping.
        let b:BossCatalog=toml::from_str("[[bosses]]\nname='Test'\nregion='Test'\nflag=14000101\ndlc=false").unwrap();
        assert!(b.validate().is_ok());
        assert_eq!(b.custom_ids(),vec![14000101]);
        let mut s=crate::game::Snapshot::default();
        assert_eq!(b.counts(&s,None),"0/1 (1 unknown)");
        s.custom_bosses.insert(14000101,Some(true));
        assert_eq!(b.counts(&s,None),"1/1");
        // ID observed in user inventory diagnostic; no semantic item name asserted.
        let i:ItemCatalog=toml::from_str("[[groups]]\nkind='custom'\nname='Test'\n[[groups.items]]\nid=0x4000005E\nname='Raw ID'\nstorage='primary'\ntarget=2").unwrap();
        assert!(i.validate().is_ok());
        assert!(!i.groups[0].items[0].combined());
    }
    #[test] fn external_flags_and_legacy_migration() {
        let legacy="[[groups]]\nkind='keys'\nname='Keys'\n[[groups.items]]\nid=0x400007DD\nname='Tower Key'";
        let old=ItemCatalog::parse(legacy).unwrap();
        assert_eq!(old.groups[0].items[0].flag,Some(64000250));
        let explicit=ItemCatalog::parse(&format!("schema_version=2\n{legacy}")).unwrap();
        assert_eq!(explicit.groups[0].items[0].flag,None);
        // Existing diagnostic-only flag, not a confirmed new mapping.
        let edited=ItemCatalog::parse(&format!("schema_version=2\n{legacy}\nflag=64000252")).unwrap();
        let row=&edited.groups[0].items[0];
        let mut s=crate::game::Snapshot::default();
        for (i,&(_,flag)) in crate::bosses::KEY_EVENTS.iter().enumerate() {
            if flag==64000250 {s.key_events[i]=Some(true);}
            if flag==64000252 {s.key_events[i]=Some(false);}
        }
        assert!(row.custom_mapping());
        assert_eq!(row.flag_state(&s),Some(false));
        assert_eq!(key_tracking_state(row,&s),crate::key_tracking::KeyState::Held);
        assert!(edited.extra_flag_ids().is_empty());
    }
    fn key_tracking_state(row:&ItemRow,s:&crate::game::Snapshot)->crate::key_tracking::KeyState {
        crate::key_tracking::state(Some(1),row.flag_state(s))
    }
    #[test] fn extra_global_flag_and_duplicate_rejection() {
        // Flag 50 was observed in the user diagnostic, not established as
        // an item mapping. It is just a synthetic test of dispatch.
        let text="schema_version=2\n[[groups]]\nkind='custom'\nname='Test'\n[[groups.items]]\nid=0x4000005E\nname='Raw ID'\nstorage='primary'\nflag=50";
        let cfg=ItemCatalog::parse(text).unwrap();
        assert_eq!(cfg.extra_flag_ids(),vec![50]);
        let mut s=crate::game::Snapshot::default();
        let row=&cfg.groups[0].items[0];
        assert_eq!(row.flag_state(&s),None);
        s.extra_item_flags.insert(50,Some(true));
        assert_eq!(row.flag_state(&s),Some(true));
        assert!(ItemCatalog::parse(&format!("{text}\n[[groups.items]]\nid=0x40000067\nname='Other'\nstorage='primary'\nflag=50")).is_err());
        assert!(!crate::bosses::supported_item_flag(0));
        assert!(!crate::bosses::supported_item_flag(20_000_000));
        assert!(crate::bosses::supported_item_flag(64000250));
        let defaults=ItemCatalog::default();
        assert!(defaults.extra_flag_ids().is_empty());
        assert_eq!(defaults.groups.iter().flat_map(|g| &g.items).filter(|r|r.flag.is_some()).count(),19);
    }
    #[test] fn empty_catalogs_valid() {
        assert!(BossCatalog {bosses:vec![]}.validate().is_ok());
        assert!(ItemCatalog {groups:vec![],schema_version:Some(2)}.validate().is_ok());
    }
    #[test] fn shipped_templates_match_defaults() {
        let b:BossCatalog=toml::from_str(include_str!("../../../tables/en/bosses.toml")).unwrap();
        let i:ItemCatalog=toml::from_str(include_str!("../../../tables/goods.toml")).unwrap();
        assert!(b.validate().is_ok()); assert!(i.validate().is_ok());
        assert_eq!(b.bosses.iter().map(|r|r.flag).collect::<Vec<_>>(),BossCatalog::default().bosses.iter().map(|r|r.flag).collect::<Vec<_>>());
        assert_eq!(i.groups.iter().flat_map(|g|g.items.iter().map(|r|(r.id,r.flag))).collect::<Vec<_>>(),ItemCatalog::default().groups.iter().flat_map(|g|g.items.iter().map(|r|(r.id,r.flag))).collect::<Vec<_>>());
    }
}

#[cfg(test)]
mod boss_place_tests {
    use super::*;
    #[test]
    fn boss_place_optional_and_localized() {
        let en=BossCatalog::parse(include_str!("../../../tables/en/bosses.toml")).unwrap();
        let fr=BossCatalog::parse(include_str!("../../../tables/fr/bosses.toml")).unwrap();
        assert_eq!(en.bosses.len(),25);
        assert_eq!(fr.bosses.len(),25);
        assert_eq!(en.bosses[0].display_place(),en.bosses[0].display_region());
        assert_eq!(fr.bosses[0].display_place(),fr.bosses[0].display_region());
        let custom=BossCatalog::parse("[[bosses]]\nname='Iudex Gundyr'\nregion='Cemetery of Ash'\nflag=14000800\ndlc=false\nplace='Custom location'").unwrap();
        assert_eq!(custom.bosses[0].display_place(),"Custom location");
        assert!(BossCatalog::parse("[[bosses]]\nname='Iudex Gundyr'\nregion='Cemetery of Ash'\nflag=14000800\ndlc=false\nplace=''").is_err());
    }
}
