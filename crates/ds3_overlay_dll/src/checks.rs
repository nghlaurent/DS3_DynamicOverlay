//! Read-only check locations; vanilla flags and conservative dynamic resolution.
use crate::{game::Snapshot, bosses::{supported_item_flag,supported_pickup_flag,supported_shop_flag}, regional_bosses::Scope, randomizer::Mode};
use serde::Deserialize;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Default,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Catalog {
    #[serde(default)]
    pub check:Vec<Row>,
    #[serde(skip)]
    shop_diagnostic:String,
    #[serde(skip)]
    shop_probe_ids:Vec<u32>,
    #[serde(skip)]
    grave_quantity_two:bool,
    #[serde(skip)]
    shop_diagnostic_ids:Vec<u32>,
}
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Row {
    pub region:String,
    pub name:String,
    pub region_name:Option<String>,
    pub place:Option<String>,
    #[serde(default)]
    pub dlc:bool,
    #[serde(default)]
    pub dynamic:bool,
    pub flag:Option<u32>,
    pub vanilla_flag:Option<u32>,
    pub lot_id:Option<u32>,
    pub shop_flag:Option<u32>,
    pub gesture_flag:Option<u32>,
    #[serde(default)]
    pub related_lot_ids:Vec<u32>,
    #[serde(default)]
    pub randomizer_lot_groups:Vec<Vec<u32>>,
    pub continuation_end:Option<u32>,
    #[serde(skip)]
    diagnostic:String,
    #[serde(default)]
    pub unresolved:bool,
    #[serde(skip)]
    effective:Option<u32>,
    #[serde(skip)]
    resolution:&'static str,
}
fn label(s:&str)->bool {!s.trim().is_empty() && s.len()<=256 && !s.chars().any(|c|c.is_control())}
impl Row {
    pub fn effective_flag(&self)->Option<u32>{self.effective}
    pub fn resolution(&self)->&'static str{self.resolution}
    pub fn state(&self,s:&Snapshot)->Option<bool> {
        if self.gesture_flag.is_some(){return self.effective.and(s.gesture_state);}
        self.effective.and_then(|id|if supported_pickup_flag(id)||supported_shop_flag(id) {s.pickup_flags.get(&id).copied().flatten()} else {s.item_flag(id)})
    }
}
impl Catalog {
    pub fn parse(raw:&str)->Result<Self,String> {
        let mut c:Self=toml::from_str(raw).map_err(|e|e.to_string())?;
        if c.check.len()>512 {return Err("Maximum 512 check rows".into());}
        let mut flags=BTreeSet::new();
        let mut identities=BTreeSet::new();
        for r in &c.check {
            if !label(&r.region)||!label(&r.name)||r.region_name.as_deref().is_some_and(|s|!label(s))||
                r.place.as_deref().is_some_and(|s|!label(s)) {return Err("Invalid check name, region or place".into());}
            if !identities.insert((r.region.as_str(),r.name.as_str(),r.place.as_deref())) {return Err(format!("Duplicate check: {}",r.name));}
            if let Some(flag)=r.gesture_flag {
                if flag!=6079||!r.dynamic||r.shop_flag.is_some()||r.flag.is_some()||r.vanilla_flag.is_some()||
                    r.lot_id.is_some()||r.unresolved||!r.related_lot_ids.is_empty()||
                    !r.randomizer_lot_groups.is_empty()||r.continuation_end.is_some(){
                    return Err(format!("Invalid gesture check: {}",r.name));
                }
            } else if let Some(flag)=r.shop_flag {
                if !r.dynamic||!supported_shop_flag(flag)||r.flag.is_some()||r.vanilla_flag.is_some()||
                    r.lot_id.is_some()||r.unresolved||!r.related_lot_ids.is_empty()||
                    !r.randomizer_lot_groups.is_empty()||r.continuation_end.is_some(){
                    return Err(format!("Invalid shop check: {}",r.name));
                }
            } else if r.dynamic {
                if r.flag.is_some() || r.lot_id==Some(0) ||
                    r.vanilla_flag.is_some_and(|x|!supported_pickup_flag(x)) ||
                    (r.unresolved && (r.lot_id.is_some()||r.vanilla_flag.is_some()||!r.related_lot_ids.is_empty()||!r.randomizer_lot_groups.is_empty()||r.continuation_end.is_some())) ||
                    (!r.unresolved && r.lot_id.is_none()&&r.vanilla_flag.is_none()) ||
                    r.related_lot_ids.len()>16 || (!r.related_lot_ids.is_empty()&&r.lot_id.is_none()) ||
                    r.related_lot_ids.iter().any(|&x|x==0||Some(x)==r.lot_id) ||
                    r.related_lot_ids.iter().collect::<BTreeSet<_>>().len()!=r.related_lot_ids.len() ||
                    r.randomizer_lot_groups.len()>16 ||
                    r.continuation_end.is_some_and(|end|{
                        let Some(lot)=r.lot_id else{return true;};
                        let mut group=vec![lot];group.extend_from_slice(&r.related_lot_ids);group.sort_unstable();
                        r.vanilla_flag.is_none()||end<=*group.last().unwrap()||
                            end.checked_sub(group[0]).is_none_or(|n|n>7)||
                            !group.windows(2).all(|p|p[0].checked_add(1)==Some(p[1]))
                    }) ||
                    (!r.randomizer_lot_groups.is_empty() && (r.lot_id.is_none() || r.vanilla_flag.is_none())) ||
                    r.randomizer_lot_groups.iter().any(|g|g.is_empty()||g.len()>17||g.contains(&0)||
                        g.iter().collect::<BTreeSet<_>>().len()!=g.len()||
                        !g.iter().any(|&id|Some(id)==r.lot_id||r.related_lot_ids.contains(&id))) {
                    return Err(format!("Invalid dynamic check: {}",r.name));
                }
            } else {
                let Some(flag)=r.flag else {return Err(format!("Missing static flag: {}",r.name));};
                if !(supported_item_flag(flag)||supported_pickup_flag(flag))||r.lot_id==Some(0)||r.vanilla_flag.is_some()||
                    r.unresolved||!r.related_lot_ids.is_empty()||!r.randomizer_lot_groups.is_empty()||r.continuation_end.is_some()||!flags.insert(flag) {
                    return Err(format!("Unsupported or duplicate static flag: {flag}"));
                }
            }
        }
        c.resolve(&Mode::Vanilla);Ok(c)
    }
    pub fn resolve(&mut self,mode:&Mode){
        self.shop_diagnostic=match mode{
            Mode::Ready(map)=>map.describe_shops(),
            _=>String::new(),
        };
        self.grave_quantity_two=matches!(mode,Mode::Ready(map) if map.grave_quantity_two());
        self.shop_probe_ids=match mode{
            Mode::Vanilla=>vec![74001020,74001090],
            Mode::Ready(map)=>map.shop_probe_ids(),
            Mode::Loading|Mode::Unavailable(_)=>Vec::new(),
        };
        self.shop_diagnostic_ids=match mode{
            Mode::Vanilla=>self.shop_probe_ids.clone(),
            Mode::Ready(map)=>map.shop_diagnostic_ids(),
            Mode::Loading|Mode::Unavailable(_)=>Vec::new(),
        };
        // Only sample shop groups referenced by the active checklist.
        let configured_shops:BTreeSet<_>=self.check.iter().filter_map(|row|row.shop_flag).collect();
        self.shop_probe_ids.retain(|id|configured_shops.contains(id));
        self.shop_diagnostic_ids.retain(|id|configured_shops.contains(id));
        let mut counts=BTreeMap::new();
        for r in &mut self.check {
            r.diagnostic=match (mode,r.lot_id) {
                (Mode::Ready(map),Some(lot))=>map.describe(lot,r.vanilla_flag),
                _=>String::new(),
            };
            let mut continuation=false;
            let result=if let Some(flag)=r.gesture_flag{
                    if matches!(mode,Mode::Loading|Mode::Unavailable(_)){Err("randomizer map unavailable")}else{Ok(flag)}
                }else if let Some(flag)=r.shop_flag{
                    if self.shop_probe_ids.contains(&flag){Ok(flag)}
                    else if self.shop_diagnostic_ids.contains(&flag){Err("shop quantity not validated (diagnostic only)")}
                    else{Err("shop rows unavailable or mismatched")}
                }else if !r.dynamic {r.flag.ok_or("missing static flag")}
                else if r.unresolved {Err("no verified ItemLotParam acquisition")}
                else {match mode {
                    Mode::Vanilla=>r.vanilla_flag.ok_or("no vanilla pickup flag"),
                    Mode::Ready(map)=>r.lot_id.ok_or("no lot ID").and_then(|lot|{
                        if let Some(flag)=map.resolve_continuation(lot,&r.related_lot_ids,r.vanilla_flag,r.continuation_end){
                            continuation=true;
                            Ok(flag)
                        }else{map.resolve(lot,&r.related_lot_ids,r.vanilla_flag,&r.randomizer_lot_groups)}
                    }),
                    Mode::Loading|Mode::Unavailable(_)=>Err("randomizer map unavailable"),
                }};
            match result {
                Ok(flag)=>{r.effective=Some(flag);r.resolution=if r.gesture_flag.is_some(){"gesture acquisition (ownership)"}else if r.shop_flag==Some(74001090)&&self.grave_quantity_two{"validated shop counter (stock 2)"}else if r.shop_flag.is_some(){"validated shop flag"}else if !r.dynamic{"static"}else if matches!(mode,Mode::Vanilla){"vanilla candidate"}else if continuation{"dynamic contiguous candidate"}else{"randomized candidate"};*counts.entry(flag).or_insert(0usize)+=1;}
                Err(e)=>{r.effective=None;r.resolution=e;}
            }
        }
        for r in &mut self.check {
            if r.effective.is_some_and(|flag|counts.get(&flag).copied().unwrap_or(0)>1){
                r.effective=None;r.resolution="duplicate check flag";
            }
        }
    }
    pub fn extra_flag_ids(&self)->Vec<u32> {
        self.check.iter().filter_map(Row::effective_flag)
            .filter(|&id|!supported_pickup_flag(id)&&!supported_shop_flag(id)&&!Snapshot::historical_item_flag(id)).collect()
    }
    pub fn pickup_flag_ids(&self)->Vec<u32> {
        self.check.iter().filter_map(Row::effective_flag).filter(|&id|supported_pickup_flag(id)||supported_shop_flag(id)).collect()
    }
    pub fn grave_quantity_two(&self)->bool{self.grave_quantity_two&&self.check.iter().any(|r|r.effective_flag()==Some(74001090))}
    pub fn shop_diagnostic_ids(&self)->&[u32]{&self.shop_diagnostic_ids}
    pub fn report(&self,s:&Snapshot)->String {
        let mut out=format!("DS3 Check diagnostic V1.0.0\nStatus: {}\nMap: {:?}\nPlayRegionID: {:?}\n",s.status,s.map_raw,s.play_region_id);
        out.push_str(&format!("Native pickup reader: {}\nNative flags: {:?}\n",s.pickup_native_status,s.pickup_native_ids));
        for r in &self.check {
            out.push_str(&format!("{} | {} | lot {:?} | related {:?} | vanilla {:?} | effective {:?} | {} | state {:?} | audited groups {:?} | continuation end {:?} | {}\n",
                r.region,r.name,r.lot_id,r.related_lot_ids,r.vanilla_flag,r.effective_flag(),r.resolution(),r.state(s),r.randomizer_lot_groups,r.continuation_end,r.diagnostic));
        }
        if !self.shop_diagnostic.is_empty(){out.push_str(&self.shop_diagnostic);}
        out.push_str(&format!("Eligible shop probe bases: {:?}\nDiagnostic shop probe bases: {:?}\n",self.shop_probe_ids,self.shop_diagnostic_ids));
        out
    }
    pub fn counts(&self,s:&Snapshot)->(usize,usize) {
        (self.check.iter().filter(|r|r.state(s)==Some(true)).count(),self.check.len())
    }
    pub fn visible_rows(&self,scope:Scope<'_>)->Vec<&Row> {
        self.check.iter().filter(|r|scope.matches_region(&r.region)).collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::randomizer::LotMap;
    #[test] fn static_dynamic_and_failure(){
        let mut c=Catalog::parse("[[check]]\nregion='Test'\nname='Static'\nflag=14000800\n[[check]]\nregion='Test'\nname='Dynamic'\ndynamic=true\nlot_id=1\nvanilla_flag=54000050").unwrap();
        let mut s=Snapshot::default();s.bosses[0]=Some(true);
        s.pickup_flags.insert(54000050,Some(true));
        assert_eq!(c.counts(&s),(2,2));
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n1=54000030").unwrap()));
        assert_eq!(c.pickup_flag_ids(),vec![54000030]);assert_eq!(c.counts(&s),(1,2));
        c.resolve(&Mode::Unavailable("test".into()));
        assert!(c.pickup_flag_ids().is_empty());assert_eq!(c.counts(&s),(1,2));
    }
    #[test] fn dynamic_continuation_catalog(){
        let mut c=Catalog::parse("[[check]]\nregion='Test'\nname='A'\ndynamic=true\nlot_id=10\nvanilla_flag=54000050\ncontinuation_end=17").unwrap();
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n10=54000050\n11=54000050").unwrap()));
        assert_eq!(c.pickup_flag_ids(),vec![54000050]);
        assert_eq!(c.check[0].resolution(),"dynamic contiguous candidate");
        assert!(Catalog::parse("[[check]]\nregion='Test'\nname='A'\ndynamic=true\nlot_id=10\nvanilla_flag=54000050\ncontinuation_end=18").is_err());
    }
    #[test] fn default_languages(){
        let en=Catalog::parse(include_str!("../../../tables/en/checks.toml")).unwrap();
        let fr=Catalog::parse(include_str!("../../../tables/fr/checks.toml")).unwrap();
        assert_eq!(en.check.len(),17);
        assert_eq!(fr.check.len(),17);
        assert!(en.check.iter().all(|r|r.gesture_flag.is_none()));
        assert!(fr.check.iter().all(|r|r.gesture_flag.is_none()));
        assert_eq!(en.pickup_flag_ids(),fr.pickup_flag_ids());
        assert_eq!(en.pickup_flag_ids().len(),17);
        assert_eq!(en.shop_diagnostic_ids(),&[74001020]);
        assert_eq!(fr.shop_diagnostic_ids(),&[74001020]);
        assert!(en.extra_flag_ids().is_empty());
        assert_eq!(en.extra_flag_ids(),fr.extra_flag_ids());
    }
    #[test] fn gesture_requires_ownership_consensus_and_available_mode(){
        let mut c=Catalog::parse("[[check]]\nregion='Test'\nname='Gesture'\ndynamic=true\ngesture_flag=6079").unwrap();
        let mut s=Snapshot::default();
        assert_eq!(c.extra_flag_ids(),vec![6079]);
        assert_eq!(c.check[0].state(&s),None);
        s.gesture_state=Some(false);
        assert_eq!(c.check[0].state(&s),Some(false));
        s.gesture_state=Some(true);
        assert_eq!(c.counts(&s),(1,1));
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n1=54000050").unwrap()));
        assert_eq!(c.counts(&s),(1,1));
        c.resolve(&Mode::Unavailable("test".into()));
        assert_eq!(c.counts(&s),(0,1));
        assert!(c.extra_flag_ids().is_empty());
        assert!(Catalog::parse("[[check]]\nregion='Test'\nname='Bad'\ndynamic=true\ngesture_flag=6080").is_err());
    }
    #[test] fn observed_npc_lot_variants_require_exact_peers(){
        let mut c=Catalog::parse(include_str!("../../../tables/en/checks.toml")).unwrap();
        let data="[item_lots]\n52302=50006232\n62300=50006232\n52300=50006230\n52301=50006230\n62320=50006230\n62321=50006230\n55200=50006520\n55201=50006520";
        let names=["Small Lothric Banner","Basin of Vows","Contraption Key"];
        let expected=[50006232,50006230,50006520];
        let flag=|c:&Catalog,name:&str|c.check.iter().find(|r|r.name==name).unwrap().effective_flag();
        c.resolve(&Mode::Ready(LotMap::parse(data).unwrap()));
        let mut s=Snapshot::default();
        for (name,id) in names.iter().zip(expected){
            assert_eq!(flag(&c,name),Some(id));
            s.pickup_flags.insert(id,Some(false));
        }
        assert_eq!(c.counts(&s),(0,17));
        for (i,id) in expected.iter().enumerate(){
            s.pickup_flags.insert(*id,Some(true));
            assert_eq!(c.counts(&s),(i+1,17));
        }
        for (name,id) in names.iter().zip(expected){
            let changed=format!("{data}\n999999={id}");
            c.resolve(&Mode::Ready(LotMap::parse(&changed).unwrap()));
            assert_eq!(flag(&c,name),None);
        }
        // Previously observed variants still work.
        let old="[item_lots]\n52301=50006232\n62300=50006232\n52300=50006230\n62320=50006230\n55200=50006520";
        c.resolve(&Mode::Ready(LotMap::parse(old).unwrap()));
        for (name,id) in names.iter().zip(expected){assert_eq!(flag(&c,name),Some(id));}
    }
    #[test] fn lift_group_requires_exact_audited_peers(){
        let mut c=Catalog::parse(include_str!("../../../tables/en/checks.toml")).unwrap();
        let lift=|c:&Catalog|c.check.iter().find(|r|r.name=="Lift Chamber Key").unwrap().effective_flag();
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n50902=50006091\n50903=50006091\n60910=50006091\n60911=50006091").unwrap()));
        assert_eq!(lift(&c),Some(50006091));
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n50902=50006091\n50903=50006091\n60910=50006091\n60911=50006091\n60912=50006091").unwrap()));
        assert_eq!(lift(&c),None);
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n50901=50006091\n50902=50006091\n60910=50006091\n60911=50006091").unwrap()));
        assert_eq!(lift(&c),Some(50006091));
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n50901=50006091\n50902=50006091\n60910=50006091\n60911=50006091\n60912=50006091").unwrap()));
        assert_eq!(lift(&c),None);
    }
    #[test] fn shop_checks_resolve_only_with_verified_metadata(){
        let mut c=Catalog::parse("[[check]]\nregion='Test'\nname='Shop'\ndynamic=true\nshop_flag=74001090").unwrap();
        let mut s=Snapshot::default();
        s.pickup_flags.insert(74001090,Some(true));
        assert_eq!(c.pickup_flag_ids(),vec![74001090]);
        assert_eq!(c.counts(&s),(1,1));
        assert!(c.extra_flag_ids().is_empty());
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n1=54000050").unwrap()));
        assert!(c.pickup_flag_ids().is_empty());assert_eq!(c.counts(&s),(0,1));
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n1=54000050\n[[shop_rows]]\nid=110055\nequip_id=2155\nevent_flag=74001090\nsell_quantity=1\nshop_type=0\nequip_type=3\nvalue=5000\nmtrl_id=-1\nqwc_id=70000100").unwrap()));
        assert_eq!(c.counts(&s),(1,1));
        c.resolve(&Mode::Unavailable("test".into()));
        assert_eq!(c.counts(&s),(0,1));assert!(c.pickup_flag_ids().is_empty());
        assert!(Catalog::parse("[[check]]\nregion='Test'\nname='Bad'\ndynamic=true\nshop_flag=74001091").is_err());
    }
    #[test] fn quantity_two_probe_counts_one_location(){
        let mut c=Catalog::parse("[[check]]\nregion='Test'\nname='Shop'\ndynamic=true\nshop_flag=74001090").unwrap();
        c.resolve(&Mode::Ready(LotMap::parse("[item_lots]\n1=54000050\n[[shop_rows]]\nid=110055\nequip_id=294\nevent_flag=74001090\nsell_quantity=2\nshop_type=0\nequip_type=3\nvalue=1500\nmtrl_id=-1\nqwc_id=70000100").unwrap()));
        assert_eq!(c.shop_diagnostic_ids(),&[74001090]);
        assert_eq!(c.pickup_flag_ids(),vec![74001090]);
        assert!(c.grave_quantity_two());
        assert_eq!(c.check[0].resolution(),"validated shop counter (stock 2)");
        let mut s=Snapshot::default();
        for (state,count) in [(Some(false),0),(Some(true),1),(Some(true),1),(None,0)]{
            s.pickup_flags.insert(74001090,state);
            assert_eq!(c.check[0].state(&s),state);
            assert_eq!(c.counts(&s),(count,1));
        }
        c.resolve(&Mode::Unavailable("test".into()));
        assert!(c.shop_diagnostic_ids().is_empty());
        assert!(!c.grave_quantity_two());
    }
    #[test] fn duplicate_shop_flags_unknown(){
        let c=Catalog::parse("[[check]]\nregion='Test'\nname='A'\ndynamic=true\nshop_flag=74001020\n[[check]]\nregion='Test'\nname='B'\ndynamic=true\nshop_flag=74001020").unwrap();
        assert!(c.pickup_flag_ids().is_empty());
    }
    #[test] fn duplicate_effective_flags_unknown(){
        let c=Catalog::parse("[[check]]\nregion='Test'\nname='A'\nflag=54000050\n[[check]]\nregion='Test'\nname='B'\ndynamic=true\nlot_id=1\nvanilla_flag=54000050").unwrap();
        assert!(c.pickup_flag_ids().is_empty());
    }
    #[test] fn empty_and_invalid_tables(){
        assert_eq!(Catalog::parse("").unwrap().check.len(),0);
        assert!(Catalog::parse("[[check]]\nregion='Test'\nname='Missing flag'").is_err());
        assert!(Catalog::parse("[[check]]\nregion='Test'\nname='Dynamic missing metadata'\ndynamic=true").is_err());
    }
}
