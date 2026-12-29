//! Experimental region diagnostics; no game writes; classification reused by presentation-only boss filtering.
//! TGA v3.4.0 (DS3 1.15.2): Hero > Chr Basic Info > Map, entry 1337097180.
//! WorldChrMan -> +0x80 (hero) -> +0x1FE0 (4 bytes).
//! The WorldChrMan AOB is commented out in TGA; use it only as a candidate,
//! requiring a unique live-matching RIP-relative reference in the executable.
use crate::game::{ptr, number, bytes};
use serde::Deserialize;
use std::{collections::BTreeSet};

#[derive(Default)]
pub(crate) struct Sample {
    pub map_raw: Option<u32>,
    pub play_region_id: Option<u32>,
    pub position: Option<[f32;3]>,
}

pub(crate) struct Reader { world: Option<usize> }

impl Reader {
    pub(crate) fn new(base: Option<usize>) -> Self {
        let world=base.and_then(|b|crate::bosses::resolve(b,
            "48 8B 1D ?? ?? ?? 04 48 8B F9 48 85 DB ?? ?? 8B 11 85 D2 ?? ?? 8D",3,7));
        tracing::info!(?world,"Experimental WorldChrMan signature");
        Self{world}
    }
    pub(crate) fn resolved(&self)->bool {self.world.is_some()}
    pub(crate) fn sample(&self)->Option<Sample> {
        let root=self.world?;
        let world=ptr(root)?;
        let hero=ptr(world.checked_add(0x80)?)?;
        let address=hero.checked_add(0x1FE0)?;
        let raw=number(address)?;
        // TGA 1337098019 and 1337097272 (Area for Online Activity):
        // same hero field, 4 bytes, +1ABC. Semantics must be verified offline.
        let play_address=hero.checked_add(0x1ABC)?;
        let mut play_region_id=number(play_address);
        // TGA 1337097184: igPos chain +18, +28, +80; three f32 values.
        let position=(|| {
            let a=ptr(hero.checked_add(0x18)?)?;
            let b=ptr(a.checked_add(0x28)?)?;
            let data=bytes::<12>(b.checked_add(0x80)?)?;
            let xyz=[0,4,8].map(|i|f32::from_le_bytes([data[i],data[i+1],data[i+2],data[i+3]]));
            if ptr(hero.checked_add(0x18)?)!=Some(a) || ptr(a.checked_add(0x28)?)!=Some(b)
                || !xyz.iter().all(|v|v.is_finite()) {return None;}
            Some(xyz)
        })();
        if number(play_address)!=play_region_id {play_region_id=None;}
        // Preserve the validated map read; a changing optional field is not a map failure.
        if ptr(root)!=Some(world) || ptr(world.checked_add(0x80)?)!=Some(hero)
            || number(address)!=Some(raw) {return None;}
        Some(Sample{map_raw:Some(raw),play_region_id,position})
    }
}

// TGA displays bytes +3,+2,+1,+0 in that order. Treat these as decimal
// components and keep the raw hex separately so this interpretation is testable.
pub(crate) fn map_id(raw:u32)->String {
    let [a,b,c,d]=raw.to_be_bytes();
    format!("m{a:02}_{b:02}_{c:02}_{d:02}")
}

// Exact IDs from Souls Modding Wiki, Map Names (DS3).
// https://soulsmodding.com/doku.php?id=ds3-refmat:map-name-list
// Shared maps are intentionally not split into in-game subregions.
pub(crate) fn map_group(raw:u32)->Option<&'static str> {
    Some(match raw.to_be_bytes() {
        [30,0,0,0]=>"High Wall of Lothric / Consumed King's Garden",
        [30,1,0,0]=>"Lothric Castle",
        [31,0,0,0]=>"Undead Settlement",
        [32,0,0,0]=>"Archdragon Peak",
        [33,0,0,0]=>"Road of Sacrifices / Farron Keep",
        [34,1,0,0]=>"Grand Archives",
        [35,0,0,0]=>"Cathedral of the Deep",
        [37,0,0,0]=>"Irithyll / Anor Londo",
        [38,0,0,0]=>"Catacombs of Carthus / Smouldering Lake",
        [39,0,0,0]=>"Irithyll Dungeon / Profaned Capital",
        [40,0,0,0]=>"Cemetery of Ash / Firelink Shrine / Untended Graves",
        [41,0,0,0]=>"Kiln of the First Flame / Flameless Shrine",
        [45,0,0,0]=>"Painted World of Ariandel",
        [50,0,0,0]=>"The Dreg Heap",
        [51,0,0,0]=>"The Ringed City",
        [51,1,0,0]=>"Filianore's Rest",
        _=>return None,
    })
}

// Each mapping is an opt-in experimental classification from TGA labels
// or a user-supplied correction. Exact map + ID required; never infer by range.
#[derive(Debug,Default,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Catalog { #[serde(default)] regions: Vec<RegionRow> }
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionRow { map: String, name: String, display_name: Option<String>, play_region_ids: Vec<u32> }

impl Catalog {
    pub(crate) fn parse(text:&str)->Result<Self,String> {
        let catalog:Self=toml::from_str(text).map_err(|e|e.to_string())?;
        let mut keys=BTreeSet::new();
        if catalog.regions.len()>256 {return Err("Too many region entries".into());}
        for row in &catalog.regions {
            if row.map.len()!=12 || !row.map.starts_with('m') ||
                !row.map.as_bytes()[1..].iter().enumerate().all(|(i,c)|
                    if [2,5,8].contains(&i) {*c==b'_'}else{c.is_ascii_digit()})
                || row.name.trim().is_empty() || row.name.len()>128
                || row.name.chars().any(|c|c.is_control()) || row.display_name.as_ref().is_some_and(|s|s.trim().is_empty()||s.len()>128||s.chars().any(|c|c.is_control())) || row.play_region_ids.is_empty() {
                return Err("Invalid region entry".into());
            }
            for &id in &row.play_region_ids {
                if id==0 || id==u32::MAX || !keys.insert((row.map.clone(),id)) || keys.len()>2048 {
                    return Err(format!("Invalid or duplicate region ID: {id}"));
                }
            }
        }
        Ok(catalog)
    }
    pub(crate) fn display_name<'a>(&'a self,name:&'a str)->&'a str {
        self.regions.iter().find(|row|row.name==name)
            .and_then(|row|row.display_name.as_deref()).unwrap_or(name)
    }
    pub(crate) fn subregion(&self,map:Option<u32>,play:Option<u32>)->Option<&str> {
        let map=map_id(map?);
        let id=play?;
        self.regions.iter().find(|row| row.map==map && row.play_region_ids.contains(&id))
            .map(|row|row.name.as_str())
    }
}

pub(crate) fn position_text(position:Option<[f32;3]>)->String {
    position.map(|[x,y,z]|format!("X={x:.3} Y={y:.3} Z={z:.3}")).unwrap_or_else(||"---".into())
}

pub(crate) fn report(resolved:bool,raw:Option<u32>,play:Option<u32>,position:Option<[f32;3]>,subregion:Option<&str>,status:&str)->String {
    format!("DS3 Dynamic Overlay V1.0.0 — subregion diagnostic\nSnapshot: {status}\nWorldChrMan signature resolved: {resolved}\nRaw map: {}\nDecoded map: {}\nMap group: {}\nPlayRegionID: {}\nMapNameID: --- (no verified runtime reader)\nPosition (igPos): {}\nSubregion candidate: {}\n",
        raw.map(|v|format!("0x{v:08X}")).unwrap_or_else(||"---".into()),
        raw.map(map_id).unwrap_or_else(||"---".into()),
        raw.and_then(map_group).unwrap_or("Unknown / unavailable"),
        play.map(|v|format!("{v} (0x{v:08X})")).unwrap_or_else(||"---".into()),
        position_text(position),subregion.unwrap_or("Unknown / unavailable"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn decode_components() {
        assert_eq!(map_id(0x1e000000),"m30_00_00_00");
        assert_eq!(map_id(0x33010000),"m51_01_00_00");
    }
    #[test] fn catalog_exact_pairs() {
        let c=Catalog::parse("[[regions]]\nmap='m40_00_00_00'\nname='Firelink Shrine'\nplay_region_ids=[400102]\n").unwrap();
        assert_eq!(c.subregion(Some(0x28000000),Some(400102)),Some("Firelink Shrine"));
        assert_eq!(c.subregion(Some(0x25000000),Some(400102)),None);
        assert_eq!(c.subregion(Some(0x28000000),Some(0)),None);
        assert_eq!(c.subregion(None,Some(400102)),None);
        assert!(Catalog::parse("[[regions]]\nmap='m40_00_00_00'\nname='x'\nplay_region_ids=[400102,400102]\n").is_err());
    }
    #[test] fn unknown_and_shared_maps() {
        assert!(map_group(0xffffffff).is_none());
        assert!(map_group(0x28000001).is_none());
        assert!(map_group(0x28000000).unwrap().contains("Firelink Shrine"));
        assert_eq!(map_group(0x33010000),Some("Filianore's Rest"));
    }
}
