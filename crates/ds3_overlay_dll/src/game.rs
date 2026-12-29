//! Read-only DS3 1.15.2 reader. See README for provenance.
use std::ffi::c_void;
use windows::Win32::System::{Diagnostics::Debug::ReadProcessMemory, Threading::GetCurrentProcess, LibraryLoader::GetModuleHandleW};
use windows::core::w;

pub(crate) fn bytes<const N: usize>(addr: usize) -> Option<[u8; N]> {
    if !(0x10000..0x0000_8000_0000_0000usize).contains(&addr) { return None; }
    let mut b = [0u8; N];
    let mut n = 0usize;
    unsafe { ReadProcessMemory(GetCurrentProcess(), addr as *const c_void, b.as_mut_ptr().cast(), N, Some(&mut n)).ok()?; }
    (n == N).then_some(b)
}
pub(crate) fn ptr(a: usize) -> Option<usize> {
    let p = usize::from_le_bytes(bytes(a)?);
    (0x10000..0x0000_8000_0000_0000usize).contains(&p).then_some(p)
}
pub(crate) fn number(a: usize) -> Option<u32> { Some(u32::from_le_bytes(bytes(a)?)) }
#[derive(Default)]
pub struct Snapshot {
    pub(crate) player_ptr: Option<usize>,
    pub(crate) save_slot: Option<u8>,
    pub(crate) challenge_start: Option<bool>,
    pub ring_equipment: Option<crate::rings::Equipment>,
    pub(crate) map_raw: Option<u32>,
    pub(crate) play_region_id: Option<u32>,
    pub(crate) region_position: Option<[f32;3]>,
    pub key_events: [Option<bool>;crate::bosses::KEY_EVENT_COUNT], pub coals: [Option<bool>;4], pub cinders: [Option<bool>;4], pub estus_used: Option<u32>, pub bone_used: Option<u32>, pub bonfire_raw: Option<u8>, pub inventory: Option<crate::items::Inventory>, pub name: Option<String>, pub bosses: [Option<bool>; 25],
    pub custom_bosses: std::collections::BTreeMap<u32, Option<bool>>,
    pub extra_item_flags: std::collections::BTreeMap<u32, Option<bool>>,
    pub(crate) gesture_state: Option<bool>,
    pub pickup_flags: std::collections::BTreeMap<u32, Option<bool>>,
    pub pickup_native_status: &'static str,
    pub pickup_native_ids: std::collections::BTreeSet<u32>,
    pub deaths: Option<u32>, pub ng: Option<u32>, pub igt: Option<u32>,
    pub status: &'static str,
}
impl Snapshot {
    pub fn historical_item_flag(id:u32)->bool {
        [9213,9212,9214,9211,300,301,302,303].contains(&id)
            || crate::bosses::KEY_EVENTS.iter().any(|&(_,flag)|flag==id)
            || crate::bosses::BOSSES.iter().any(|&(_,_,flag)|flag==id)
    }
    pub fn item_flag(&self,id:u32)->Option<bool> {
        if let Some(i)=[9213,9212,9214,9211].iter().position(|&f|f==id) {return self.cinders[i];}
        if let Some(i)=[300,301,302,303].iter().position(|&f|f==id) {return self.coals[i];}
        if let Some(i)=crate::bosses::KEY_EVENTS.iter().position(|&(_,f)|f==id) {return self.key_events[i];}
        if let Some(i)=crate::bosses::BOSSES.iter().position(|&(_,_,f)|f==id) {return self.bosses[i];}
        self.extra_item_flags.get(&id).copied().flatten()
    }
}
// Locate the timer update in the executable's on-disk .text section, then
// require both RIP references to agree with the documented GameDataMan RVA.
fn timer_offset(base: usize) -> Option<usize> {
    let path = std::env::current_exe().ok()?;
    let file = std::fs::read(path).ok()?;
    let u16at = |i: usize| Some(u16::from_le_bytes(file.get(i..i+2)?.try_into().ok()?));
    let u32at = |i: usize| Some(u32::from_le_bytes(file.get(i..i+4)?.try_into().ok()?));
    let pe = u32at(0x3c)? as usize;
    if file.get(pe..pe+4)? != b"PE\0\0" { return None; }
    let table = pe+24+u16at(pe+20)? as usize;
    let pattern = "48 8B 0D ? ? ? ? 0F 28 C6 F3 0F 59 05 ? ? ? ? F3 48 0F 2C C0 01 81 ? ? ? ? 48 8B 05 ? ? ? ? 81 B8 ? ? ? ? 18 A0 93 D6";
    let pat: Vec<Option<u8>> = pattern.split_whitespace().map(|s| u8::from_str_radix(s,16).ok()).collect();
    let mut result = None;
    for i in 0..u16at(pe+6)? as usize {
        let s=table+i*40;
        if file.get(s..s+5)? != b".text" { continue; }
        let rva=u32at(s+12)? as usize;
        let start=u32at(s+20)? as usize;
        let end=start.checked_add(u32at(s+16)? as usize)?;
        for (j, b) in file.get(start..end)?.windows(pat.len()).enumerate() {
            if !pat.iter().zip(b).all(|(p,v)| p.map_or(true,|x|x==*v)) { continue; }
            let rel=|k:usize| i32::from_le_bytes(b[k..k+4].try_into().unwrap()) as i64;
            let a=(rva+j) as i64;
            if a+7+rel(3)!=0x47572b8 || a+36+rel(32)!=0x47572b8 || rel(25)!=rel(38) || !(0..0x1000).contains(&rel(25)) { continue; }
            // Confirm live bytes still match disk bytes.
            if bytes::<46>(base.checked_add(rva+j)?)?.as_slice()!=b { continue; }
            if result.is_some() { return None; }
            result=Some(rel(25) as usize);
        }
    }
    result
}
pub struct Reader { base: Option<usize>, timer: Option<usize>, game_man: Option<usize>, region: crate::region::Reader, flags: crate::bosses::Flags, custom_boss_ids: Vec<u32>, extra_item_ids: Vec<u32>, pickup_ids: Vec<u32>, grave_quantity_two:bool }
impl Reader {
    pub fn new(custom_boss_ids: Vec<u32>, extra_item_ids: Vec<u32>, pickup_ids: Vec<u32>, grave_quantity_two:bool) -> Self {
        let base=unsafe { GetModuleHandleW(w!("DarkSoulsIII.exe")).ok() }.map(|h|h.0 as usize);
        let timer=base.and_then(timer_offset);
        // TGA BaseC: MOV RAX,[RIP+disp32], MOV [RAX+28],ECX; require unique live match.
        let game_man=base.and_then(|b|crate::bosses::resolve(b,"48 8B 05 ? ? ? 04 89 48 28 C3",3,7));
        tracing::info!(?base, ?timer, ?game_man, "DS3 reader initialization");
        Self { base, timer, game_man, region: crate::region::Reader::new(base), flags: crate::bosses::Flags::new(base), custom_boss_ids, extra_item_ids, pickup_ids, grave_quantity_two }
    }
    pub(crate) fn update_table_flags(&mut self,custom_boss_ids:Vec<u32>,extra_item_ids:Vec<u32>,pickup_ids:Vec<u32>,grave_quantity_two:bool) {
        self.custom_boss_ids=custom_boss_ids; self.extra_item_ids=extra_item_ids; self.pickup_ids=pickup_ids;self.grave_quantity_two=grave_quantity_two;
    }
    pub(crate) fn region_resolved(&self)->bool { self.region.resolved() }
    pub fn diagnostic_globals(&self)->String { self.flags.diagnostic_globals() }
    // Called only by the explicit dev export button, not by normal sampling.
    pub fn diagnostic_shop_values(&self,ids:&[u32],s:&Snapshot)->String{
        let unavailable="Shop event value probe: no stable character; skipped.\n";
        let Some(p)=s.player_ptr else{return unavailable.into();};
        let Some(root)=self.base.and_then(|b|b.checked_add(0x47572b8)) else{return unavailable.into();};
        let Some(g)=ptr(root) else{return unavailable.into();};
        let stable=||ptr(root)==Some(g)&&ptr(g+0x10)==Some(p)&&self.save_slot()==s.save_slot;
        if !stable(){return unavailable.into();}
        let result=self.flags.diagnostic_shop_values(ids);
        if !stable(){return "Shop event value probe: character changed; discarded results.\n".into();}
        format!("Shop probe context: save slot {:?}, NG {:?}, IGT {:?}\n{result}",s.save_slot,s.ng,s.igt)
    }
    // TGA v3.4.0 entry 73681, GameDataMan -> +0x10 -> +0x7B8 -> +0x90.
    // The raw value is possession evidence only, not a location completion.
    #[cfg(feature="dev-tools")]
    pub fn diagnostic_gesture(&self,s:&Snapshot)->String {
        let unavailable="Gesture probe: no stable character/slot; skipped.\n";
        let Some(p)=s.player_ptr else{return unavailable.into();};
        let Some(slot)=s.save_slot else{return unavailable.into();};
        let Some(root)=self.base.and_then(|b|b.checked_add(0x47572b8)) else{return unavailable.into();};
        let Some(g)=ptr(root) else{return unavailable.into();};
        let stable=||ptr(root)==Some(g)&&ptr(g+0x10)==Some(p)&&self.save_slot()==Some(slot);
        if !stable(){return unavailable.into();}
        let gesture=||{
            let table=ptr(p+0x7b8)?;
            let raw=u16::from_le_bytes(bytes::<2>(table+0x90)?);
            (ptr(p+0x7b8)==Some(table)&&stable()).then_some((table,raw))
        };
        let first=gesture();
        let flags=self.flags.diagnostic_gesture_flag();
        let last=gesture();
        if !stable(){return "Gesture probe: character changed; discarded results.\n".into();}
        let raw=if first==last{first.map(|(_,v)|v)}else{None};
        format!("Gesture probe context: save slot {slot}, NG {:?}, IGT {:?}\nPath of the Dragon (diagnostic only):\n{flags}Gesture raw value: {raw:?}; owned: {:?}\n",s.ng,s.igt,gesture_owned(raw))
    }
    // Read the exact gesture flag for both the HUD and checklist. The
    // normal sampler does not invoke native code for this gesture.
    fn sample_gesture(&self,g:usize,p:usize,slot:Option<u8>)->Option<bool>{
        let slot=slot?;
        let root=self.base?.checked_add(0x47572b8)?;
        let stable=||ptr(root)==Some(g)&&ptr(g+0x10)==Some(p)&&self.save_slot()==Some(slot);
        if !stable(){return None;}
        let raw=||{
            let table=ptr(p+0x7b8)?;
            let value=u16::from_le_bytes(bytes::<2>(table+0x90)?);
            (ptr(p+0x7b8)==Some(table)&&stable()).then_some((table,value))
        };
        let first=raw()?;
        let a=self.flags.sample_item_flags(&[6000,6001,6079]);
        let b=self.flags.sample_item_flags(&[6000,6001,6079]);
        let last=raw()?;
        if first!=last||a!=b||!stable()||
           a.get(&6000).copied().flatten()!=Some(false)||
           a.get(&6001).copied().flatten()!=Some(true){return None;}
        gesture_consensus(a.get(&6079).copied().flatten(),Some(first.1))
    }
    pub fn diagnostic_key_blocks(&self)->Option<crate::key_diagnostic::Blocks> {
        self.flags.diagnostic_key_blocks()
    }
    fn save_slot(&self)->Option<u8> {
        let root=self.game_man?;let g=ptr(root)?;
        let slot=bytes::<1>(g.checked_add(0xA60)?)?[0];
        (slot<10&&ptr(root)==Some(g)&&bytes::<1>(g+0xA60)==Some([slot])).then_some(slot)
    }
    pub fn sample(&self, challenge_flag:Option<u32>, allow_native:bool) -> Snapshot {
        let mut s=Snapshot { status:"Data unavailable / no character", ..Default::default() };
        let Some(g)=self.base.and_then(|b|ptr(b+0x47572b8)) else { return s; };
        let Some(p)=ptr(g+0x10) else { return s; };
        
        let Some(raw)=bytes::<32>(p+0x88) else { return s; };
        let chars:Vec<u16>=raw.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).take_while(|v|*v!=0).collect();
        let Ok(name)=String::from_utf16(&chars) else { return s; };
        if name.is_empty() || name.chars().any(|c|c.is_control() || c=='\u{ffff}') { return s; }
        s.name=Some(name);
        s.save_slot=self.save_slot();
        if let Some(region)=self.region.sample() {
            s.map_raw=region.map_raw;
            s.play_region_id=region.play_region_id;
            s.region_position=region.position;
        }
        s.inventory=crate::items::sample(p);
        s.ring_equipment=crate::rings::sample(p,s.inventory.as_ref());
        s.estus_used=bytes::<2>(p+0x102).and_then(|b| {
            let total=u32::from(b[0])+u32::from(b[1]);
            (4..=15).contains(&total).then(||total-4)
        });
        // TGA 1337271245: flask IDs 150/151/190/191 + 2 * reinforcement.
        s.bone_used=s.inventory.as_ref().and_then(|inv|inv.bone_used());
        s.bonfire_raw=self.base.and_then(|b|bytes::<1>(b+0x454A228)).map(|b|b[0]);
        s.bosses=self.flags.sample();
        s.custom_bosses=self.flags.sample_custom(&self.custom_boss_ids);
        s.cinders=self.flags.cinders();
        s.coals=self.flags.coals();
        s.key_events=self.flags.key_events();
        s.extra_item_flags=self.flags.sample_item_flags(&self.extra_item_ids);
        s.gesture_state=self.sample_gesture(g,p,s.save_slot);
        (s.pickup_flags,s.pickup_native_status,s.pickup_native_ids)=self.flags.sample_checks(&self.pickup_ids,allow_native,self.grave_quantity_two);
        if let Some(flag)=challenge_flag.filter(|&f|f!=0) {
            s.challenge_start=if Snapshot::historical_item_flag(flag) {s.item_flag(flag)}
                else if crate::bosses::supported_item_flag(flag) { self.flags.sample_item_flags(&[flag]).get(&flag).copied().flatten() }
                else if crate::bosses::supported_pickup_flag(flag) { self.flags.sample_pickup_flags(&[flag]).get(&flag).copied().flatten() }
                else {None};
        }
        s.deaths=number(g+0x98).filter(|v|*v<10_000_000);
        s.ng=number(g+0x78).filter(|v|*v<10_000);
        s.igt=self.timer.and_then(|o|number(g+o));
        if ptr(g+0x10)!=Some(p) || self.base.and_then(|b|ptr(b+0x47572b8))!=Some(g) { return Snapshot {status:"Data changed during read",..Default::default()}; }
        if self.save_slot()!=s.save_slot {s.save_slot=None;s.gesture_state=None;}
        if self.grave_quantity_two&&s.save_slot.is_none(){
            if let Some(value)=s.pickup_flags.get_mut(&74001090){*value=None;}
            s.pickup_native_ids.remove(&74001090);
        }
        s.player_ptr=Some(p);
        s.status="Character data detected";
        s
    }
}


// Only two documented TGA values are interpreted. All others stay unknown.
fn gesture_owned(raw:Option<u16>)->Option<bool>{
    match raw{Some(66)=>Some(false),Some(67)=>Some(true),_=>None}
}

fn gesture_consensus(flag:Option<bool>,raw:Option<u16>)->Option<bool>{
    let owned=gesture_owned(raw)?;
    (flag==Some(owned)).then_some(owned)
}

#[cfg(test)]
mod gesture_tests {
    use super::{gesture_owned,gesture_consensus};
    #[test] fn agreement_only(){
        assert_eq!(gesture_consensus(Some(false),Some(66)),Some(false));
        assert_eq!(gesture_consensus(Some(true),Some(67)),Some(true));
        for (f,r) in [(Some(true),Some(66)),(Some(false),Some(67)),(None,Some(67)),(Some(true),None),(Some(true),Some(68))] {
            assert_eq!(gesture_consensus(f,r),None);
        }
    }
    #[test] fn only_documented_gesture_values(){
        assert_eq!(gesture_owned(Some(66)),Some(false));
        assert_eq!(gesture_owned(Some(67)),Some(true));
        for raw in [None,Some(0),Some(65),Some(68),Some(u16::MAX)] {
            assert_eq!(gesture_owned(raw),None);
        }
    }
}
