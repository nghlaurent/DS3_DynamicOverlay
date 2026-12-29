//! Read-only inventory diagnostic. Offsets from TGA v3.4.0, Print Inventory.
use crate::game::{ptr,number,bytes};
use std::collections::BTreeMap;
pub struct Inventory { pub slots:u32, pub entries:BTreeMap<u32,u32>, pub secondary:Option<(u32,BTreeMap<u32,u32>)> }
fn read_list(data:usize, off:usize)->Option<(u32,BTreeMap<u32,u32>)>{
    let count=number(data+off+8)?;
    if count>4096 {return None;}
    let mut entries=BTreeMap::<u32,u32>::new();
    if count==0 {return (number(data+off+8)==Some(0)).then_some((0,entries));}
    let list=ptr(data+off)?;
    for i in 0..count as usize {
        let raw=bytes::<16>(list.checked_add(i*16)?)?;
        let id=u32::from_le_bytes(raw[4..8].try_into().ok()?);
        let qty=u32::from_le_bytes(raw[8..12].try_into().ok()?);
        if id==0 || id==u32::MAX || qty==0 || qty>100000 {continue;}
        let q=entries.entry(id).or_default(); *q=q.saturating_add(qty);
    }
    if ptr(data+off)!=Some(list) || number(data+off+8)!=Some(count){return None;}
    Some((count,entries))
}
impl Inventory {
    pub fn flask_levels(&self)->Vec<(u32,u32)> {
        self.entries.keys().filter_map(|&id| {
            let raw=id.checked_sub(0x40000000)?;
            let level=match raw {150..=171 => (raw-150)/2, 190..=211 => (raw-190)/2, _ => return None};
            Some((id,level))
        }).collect()
    }
    pub fn bone_used(&self)->Option<u32> {
        let levels=self.flask_levels();
        let level=levels.first()?.1;
        levels.iter().all(|&(_,v)|v==level).then_some(level)
    }
    pub fn quantity(&self,id:u32,key:bool)->Option<u32>{
        let primary=self.entries.get(&id).copied().unwrap_or(0);
        if !key {return Some(primary);}
        let (_,secondary)=self.secondary.as_ref()?;
        // Avoid double-counting mirrored entries across descriptors.
        Some(primary.max(secondary.get(&id).copied().unwrap_or(0)))
    }
}
pub fn sample(player:usize)->Option<Inventory>{
    let data=player.checked_add(0x3D0)?;
    let (slots,entries)=read_list(data,0x18)?;
    let secondary=if ptr(data+0x18).is_some() && ptr(data+0x18)==ptr(data+0x28) && number(data+0x30)!=Some(0) {None} else {read_list(data,0x28)};
    Some(Inventory{slots,entries,secondary})
}
pub const GROUPS:&[(&str,&[(u32,&str)])]=&[
    ("Upgrade progress",&[(0x4000085D,"Estus Shard"),(0x4000085F,"Undead Bone Shard")]), 
    ("Cinders of a Lord",&[(0x4000084B,"Abyss Watchers"),(0x4000084C,"Aldrich"),(0x4000084D,"Yhorm the Giant"),(0x4000084E,"Lothric")]), 
    ("Coals",&[(0x40000837,"Farron Coal"),(0x40000838,"Sage's Coal"),(0x40000839,"Giant's Coal"),(0x4000083A,"Profaned Coal")]), 
    ("Keys and access",&[(0x400007D1,"Lift Chamber Key"),(0x400007D5,"Small Doll"),(0x400007D7,"Jailbreaker's Key"),(0x400007D8,"Jailer's Key Ring"),(0x400007D9,"Grave Key"),(0x400007DA,"Cell Key"),(0x400007DC,"Old Cell Key"),(0x400007DD,"Tower Key"),(0x400007DE,"Grand Archives Key"),(0x40000836,"Small Lothric Banner"),(0x40000845,"Basin of Vows"),(0x40000859,"Coiled Sword"),(0x4000086B,"Contraption Key"),(0x4000086C,"Small Envoy Banner")]), 
    ("Materials",&[(0x400003E8,"Titanite Shard"),(0x400003E9,"Large Titanite Shard"),(0x400003EA,"Titanite Chunk"),(0x400003EB,"Titanite Slab"),(0x400003FC,"Titanite Scale"),(0x40000406,"Twinkling Titanite")]), 
    ("Infusions",&[
        (0x4000044C,"Heavy Gem"),
        (0x40000456,"Sharp Gem"),
        (0x40000460,"Refined Gem"),
        (0x4000046A,"Crystal Gem"),
        (0x40000474,"Simple Gem"),
        (0x4000047E,"Fire Gem"),
        (0x40000488,"Chaos Gem"),
        (0x40000492,"Lightning Gem"),
        (0x4000049C,"Deep Gem"),
        (0x400004A6,"Dark Gem"),
        (0x400004B0,"Poison Gem"),
        (0x400004BA,"Blood Gem"),
        (0x400004C4,"Raw Gem"),
        (0x400004CE,"Blessed Gem"),
        (0x400004D8,"Hollow Gem"),
        (0x400004E2,"Shriving Stone"),
    ]),
    ("Malus rings",crate::rings::TRACKED),
];
