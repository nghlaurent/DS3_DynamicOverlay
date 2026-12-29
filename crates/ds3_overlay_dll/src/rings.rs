//! Read-only experimental equipment reader based on the user-provided TGA v3.4.0.
//! Hero > Equipped Gear > Ring 1..4 (records 1337078884..1337078887).
use crate::{game::{bytes,Snapshot},items::Inventory};

const ACCESSORY:u32=0x20000000;
const CATEGORY_MASK:u32=0xF0000000;
const ID_MASK:u32=0x0FFFFFFF;

pub const TRACKED:&[(u32,&str)]=&[
    (0x20005078,"Calamity Ring"),
    (0x20004FCE,"Skull Ring"),
    (0x200050FA,"Carthus Bloodring"),
    (0x20004F4C,"Dusk Crown Ring"),
    (0x20005046,"Prisoner's Chain"),
    (0x2000500A,"Magic Clutch Ring"),
    (0x2000501E,"Fire Clutch Ring"),
    (0x20005014,"Lightning Clutch Ring"),
    (0x20005028,"Dark Clutch Ring"),
];

#[derive(Debug,Clone,Copy)]
pub struct Equipment {
    pub raw:[u32;4],
    // Some(0) = documented empty sentinel; Some(id) = inventory-confirmed ring; None = unknown.
    pub slots:[Option<u32>;4],
}
fn candidate(raw:u32)->Option<u32> {
    // TGA ItemNamer:ring accepts tagged and untagged IDs; its empty caches
    // are 0x0FFFFFFF and 0x00FFFFFF after masking.
    if raw==u32::MAX {return Some(0);}
    let category=raw&CATEGORY_MASK;
    if category!=0 && category!=ACCESSORY {return None;}
    let id=raw&ID_MASK;
    if matches!(id,0x0FFFFFFF|0x00FFFFFF) {return Some(0);}
    if id==0 {return None;}
    Some(ACCESSORY|id)
}
impl Equipment {
    fn from_raw(raw:[u32;4],inv:Option<&Inventory>)->Self {
        let slots=raw.map(|v|candidate(v).and_then(|id| {
            if id==0 {Some(0)} else {
                inv.and_then(|i|i.quantity(id,false)).filter(|&n|n>0).map(|_|id)
            }
        }));
        Self{raw,slots}
    }
    fn equipped(&self,id:u32)->Option<bool> {
        if self.slots.contains(&Some(id)) {Some(true)}
        else if self.slots.iter().all(Option::is_some) {Some(false)}
        else {None}
    }
}
pub fn sample(player:usize,inv:Option<&Inventory>)->Option<Equipment> {
    // TGA Hero, Equipped Gear: [GameDataMan]+0x10 -> PlayerGameData;
    // 0x370, 0x374, 0x378, 0x37C are contiguous 4-byte records.
    let addr=player.checked_add(0x370)?;
    let before=bytes::<16>(addr)?;
    let raw=std::array::from_fn(|i|u32::from_le_bytes(before[i*4..i*4+4].try_into().unwrap()));
    if bytes::<16>(addr)?!=before {return None;}
    Some(Equipment::from_raw(raw,inv))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State { Missing,Owned,Equipped,OwnedUnknown,Unknown }
impl State {
    pub fn label(self)->&'static str {
        match self {Self::Missing=>"Missing",Self::Owned=>"Owned",Self::Equipped=>"Equipped",Self::OwnedUnknown=>"Owned (?)",Self::Unknown=>"---"}
    }
}
pub fn state(s:&Snapshot,id:u32)->State {
    let Some(q)=s.inventory.as_ref().and_then(|i|i.quantity(id,false)) else {return State::Unknown;};
    if q==0 {
        // If the raw slot appears to name a ring missing from the sampled
        // inventory, treat the contradictory observation as unknown.
        if s.ring_equipment.as_ref().is_some_and(|e|e.raw.iter().any(|&v|candidate(v)==Some(id))) {
            return State::Unknown;
        }
        return State::Missing;
    }
    match s.ring_equipment.as_ref().and_then(|e|e.equipped(id)) {
        Some(true)=>State::Equipped,
        Some(false)=>State::Owned,
        None=>State::OwnedUnknown,
    }
}
pub fn diagnostic(s:&Snapshot)->String {
    let mut report=String::from("DS3 Ring equipment diagnostic V1.0.0\n");
    report.push_str(&format!("Status: {}\n",s.status));
    if let Some(eq)=&s.ring_equipment {
        for (i,(raw,decoded)) in eq.raw.iter().zip(eq.slots.iter()).enumerate() {
            report.push_str(&format!("Slot {} +0x{:03X}: raw 0x{:08X}, normalized {:?}\n",i+1,0x370+i*4,raw,decoded.map(|v|format!("0x{v:08X}"))));
        }
    } else {report.push_str("Slots unavailable or unstable\n");}
    for &(id,name) in TRACKED {
        let held=s.inventory.as_ref().and_then(|i|i.quantity(id,false));
        report.push_str(&format!("{name} 0x{id:08X}: held {held:?}, {}\n",state(s,id).label()));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    const CALAMITY:u32=0x20005078;
    const SKULL:u32=0x20004FCE;
    fn snapshot(raw:[u32;4])->Snapshot {
        let inventory=Inventory{slots:2,entries:[(CALAMITY,1),(SKULL,1)].into_iter().collect(),secondary:None};
        let ring_equipment=Some(Equipment::from_raw(raw,Some(&inventory)));
        Snapshot{inventory:Some(inventory),ring_equipment,..Default::default()}
    }
    #[test] fn tagged_and_raw_ids_and_all_slots() {
        for index in 0..4 {
            for id in [CALAMITY,CALAMITY&ID_MASK] {
                let mut raw=[u32::MAX;4];raw[index]=id;
                let s=snapshot(raw);
                assert_eq!(state(&s,CALAMITY),State::Equipped);
                assert_eq!(state(&s,SKULL),State::Owned);
                assert_eq!(state(&s,0x200050FA),State::Missing);
            }
        }
        let s=snapshot([0x00FFFFFF,0x0FFFFFFF,0x20FFFFFF,0x2FFFFFFF]);
        assert_eq!(state(&s,CALAMITY),State::Owned);
    }
    #[test] fn unknown_and_conflict_do_not_report_equipped() {
        let mut s=snapshot([0x40005078,u32::MAX,u32::MAX,u32::MAX]);
        assert_eq!(state(&s,CALAMITY),State::OwnedUnknown);
        s.ring_equipment=None;assert_eq!(state(&s,CALAMITY),State::OwnedUnknown);
        let s=snapshot([0x200050FA,u32::MAX,u32::MAX,u32::MAX]);
        assert_eq!(state(&s,0x200050FA),State::Unknown);
        assert_eq!(state(&Snapshot::default(),CALAMITY),State::Unknown);
    }
}
