//! Presentation-only boss filtering. No modification of game state, flags, or HUD counters.
//! Map/region labels are from the existing V0.8.8 reader and validated boss catalog.
//! No new memory reads are required.
use crate::trackers::BossRow;
#[cfg(test)]
use crate::game::Snapshot;

use ds3_overlay_common::BossPanelScope;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Scope<'a> {
    All,
    UnknownMap,
    Subregion(&'a str),
    Map(u32),
}
impl<'a> Scope<'a> {
    pub(crate) fn new(mode:BossPanelScope, map:Option<u32>, subregion:Option<&'a str>)->Self {
        if mode==BossPanelScope::AllRegions {return Self::All;}
        let Some(map)=map.filter(|m|crate::region::map_group(*m).is_some()) else{return Self::UnknownMap;};
        if let Some(name)=subregion {Self::Subregion(name)} else {Self::Map(map)}
    }
    pub(crate) fn matches_region(self,region:&str)->bool {
        match self {
            Self::All|Self::UnknownMap=>true,
            Self::Subregion(name)=>region==name,
            Self::Map(map)=>regions_for_map(map).contains(&region),
        }
    }
    pub(crate) fn matches(self,row:&BossRow)->bool {
        match self {
            Self::All|Self::UnknownMap=>true,
            Self::Subregion(name)=>row.region==name,
            Self::Map(map)=>{
                // Gael is in m51_01, although the original boss catalog groups
                // him with the two m51_00 bosses under "The Ringed City".
                // The existing 15110800 flag identifies this row irrespective
                // of a renamed display name. No new flag is introduced.
                if map==0x33010000 {
                    return (row.region=="The Ringed City" && row.flag==15110800)
                        || row.region=="Filianore's Rest";
                }
                if map==0x33000000 && row.flag==15110800 {return false;}
                regions_for_map(map).contains(&row.region.as_str())
            }
        }
    }
}

// Explicit labels, not a string split: names for Ariandel and Irithyll
// differ between the map display and the boss catalog.
fn regions_for_map(map:u32)->&'static [&'static str] {
    match map.to_be_bytes() {
        [30,0,0,0]=>&["High Wall of Lothric","Consumed King's Garden"],
        [30,1,0,0]=>&["Lothric Castle"],
        [31,0,0,0]=>&["Undead Settlement"],
        [32,0,0,0]=>&["Archdragon Peak"],
        [33,0,0,0]=>&["Road of Sacrifices","Farron Keep"],
        [34,1,0,0]=>&["Grand Archives"],
        [35,0,0,0]=>&["Cathedral of the Deep"],
        [37,0,0,0]=>&["Irithyll of the Boreal Valley","Anor Londo"],
        [38,0,0,0]=>&["Catacombs of Carthus","Smouldering Lake"],
        [39,0,0,0]=>&["Irithyll Dungeon","Profaned Capital"],
        [40,0,0,0]=>&["Cemetery of Ash","Firelink Shrine","Untended Graves"],
        [41,0,0,0]=>&["Kiln of the First Flame","Flameless Shrine"],
        [45,0,0,0]=>&["Ashes of Ariandel","Painted World of Ariandel"],
        [50,0,0,0]=>&["The Dreg Heap"],
        [51,0,0,0]=>&["The Ringed City"],
        [51,1,0,0]=>&["Filianore's Rest"],
        _=>&[],
    }
}

#[cfg(test)]
pub(crate) fn counts(rows:&[&BossRow],s:&Snapshot)->String {
    let (mut done,mut unknown)=(0,0);
    for row in rows {
        match row.state(s) {Some(true)=>done+=1,None=>unknown+=1,Some(false)=>{}}
    }
    let total=rows.len();
    if unknown==0 {format!("{done}/{total}")} else {format!("{done}/{total} ({unknown} unknown)")}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trackers::BossCatalog;
    fn flags(map:Option<u32>,sub:Option<&str>)->Vec<u32> {
        let c=BossCatalog::default();
        let scope=Scope::new(BossPanelScope::CurrentRegion,map,sub);
        c.bosses.iter().filter(|row|scope.matches(row)).map(|r|r.flag).collect()
    }
    #[test] fn shared_maps_and_bossless_regions() {
        assert_eq!(flags(Some(0x28000000),Some("Cemetery of Ash")),vec![14000800]);
        assert_eq!(flags(Some(0x28000000),Some("Untended Graves")),vec![14000830]);
        assert!(flags(Some(0x28000000),Some("Firelink Shrine")).is_empty());
        assert_eq!(flags(Some(0x28000000),None),vec![14000800,14000830]);
        assert_eq!(flags(Some(0x21000000),Some("Farron Keep")),vec![13300800]);
        assert!(flags(Some(0x27000000),Some("Irithyll Dungeon")).is_empty());
    }
    #[test] fn dlc_and_fallback() {
        assert_eq!(flags(Some(0x2d000000),None),vec![14500800,14500860]);
        assert_eq!(flags(Some(0x33000000),None),vec![15100800,15100850]);
        assert_eq!(flags(Some(0x33010000),None),vec![15110800]);
        assert_eq!(flags(None,None).len(),25);
        assert_eq!(flags(Some(u32::MAX),None).len(),25);
        assert_eq!(Scope::new(BossPanelScope::AllRegions,Some(0x28000000),Some("Firelink Shrine")),Scope::All);
    }
    #[test] fn all_vanilla_bosses_have_exactly_one_map() {
        let c=BossCatalog::default();
        let maps=[0x1e000000,0x1e010000,0x1f000000,0x20000000,0x21000000,0x22010000,
            0x23000000,0x25000000,0x26000000,0x27000000,0x28000000,0x29000000,
            0x2d000000,0x32000000,0x33000000,0x33010000];
        for row in &c.bosses {
            assert_eq!(maps.iter().filter(|&&m|Scope::Map(m).matches(row)).count(),1,"{}",row.name);
        }
    }
    #[test] fn local_counter_does_not_change_global() {
        let c=BossCatalog::default();
        let mut s=Snapshot::default();
        s.bosses=[Some(false);25];
        s.bosses[0]=Some(true);
        s.bosses[1]=None;
        let scope=Scope::new(BossPanelScope::CurrentRegion,Some(0x28000000),Some("Cemetery of Ash"));
        let rows:Vec<_>=c.bosses.iter().filter(|r|scope.matches(r)).collect();
        assert_eq!(counts(&rows,&s),"1/1");
        assert_eq!(c.counts(&s,None),"1/25 (1 unknown)");
        assert_eq!(counts(&[],&s),"0/0");
    }
}
