//! Read-only flag lookup adapted from SoulSplitter, Frank van der Stam (2022), GPL-3.0.
//! https://github.com/FrankvdStam/SoulSplitter/blob/main/src/SoulMemory/DarkSouls3/DarkSouls3.cs
//! Boss IDs: same repository, Boss.cs. Distributed in this AGPL-3.0 combined project.
use crate::game::{bytes, ptr, number};
pub const BOSSES: [(&str,&str,u32);25] = [
    ("Cemetery of Ash", "Iudex Gundyr", 14000800),
    ("High Wall of Lothric", "Vordt of the Boreal Valley", 13000800),
    ("High Wall of Lothric", "Dancer of the Boreal Valley", 13000890),
    ("Undead Settlement", "Curse-rotted Greatwood", 13100800),
    ("Road of Sacrifices", "Crystal Sage", 13300850),
    ("Cathedral of the Deep", "Deacons of the Deep", 13500800),
    ("Farron Keep", "Abyss Watchers", 13300800),
    ("Catacombs of Carthus", "High Lord Wolnir", 13800800),
    ("Smouldering Lake", "Old Demon King", 13800830),
    ("Irithyll of the Boreal Valley", "Pontiff Sulyvahn", 13700850),
    ("Anor Londo", "Aldrich, Devourer of Gods", 13700800),
    ("Profaned Capital", "Yhorm the Giant", 13900800),
    ("Lothric Castle", "Dragonslayer Armour", 13010800),
    ("Consumed King's Garden", "Oceiros, the Consumed King", 13000830),
    ("Untended Graves", "Champion Gundyr", 14000830),
    ("Grand Archives", "Twin Princes", 13410830),
    ("Archdragon Peak", "Ancient Wyvern", 13200800),
    ("Archdragon Peak", "Nameless King", 13200850),
    ("Kiln of the First Flame", "Soul of Cinder", 14100800),
    ("Ashes of Ariandel", "Sister Friede", 14500800),
    ("Ashes of Ariandel", "Champion's Gravetender & Gravetender Greatwolf", 14500860),
    ("The Dreg Heap", "Demon Prince", 15000800),
    ("The Ringed City", "Halflight, Spear of the Church", 15100800),
    ("The Ringed City", "Darkeater Midir", 15100850),
    ("The Ringed City", "Slave Knight Gael", 15110800),
];
// Resolve a unique RIP-relative reference in the executable .text section.
pub(crate) fn resolve(base: usize, pattern: &str, displacement: usize, end: usize) -> Option<usize> {
    let file=std::fs::read(std::env::current_exe().ok()?).ok()?;
    let u16at=|i:usize| Some(u16::from_le_bytes(file.get(i..i+2)?.try_into().ok()?));
    let u32at=|i:usize| Some(u32::from_le_bytes(file.get(i..i+4)?.try_into().ok()?));
    let pe=u32at(0x3c)? as usize;
    if file.get(pe..pe+4)? != b"PE\0\0" {return None;}
    let table=pe+24+u16at(pe+20)? as usize;
    let pat:Vec<Option<u8>>=pattern.split_whitespace().map(|s|u8::from_str_radix(s,16).ok()).collect();
    let mut result=None;
    for i in 0..u16at(pe+6)? as usize {
        let s=table+i*40;
        if file.get(s..s+5)? != b".text" {continue;}
        let rva=u32at(s+12)? as usize;
        let start=u32at(s+20)? as usize;
        let stop=start.checked_add(u32at(s+16)? as usize)?;
        for (j,b) in file.get(start..stop)?.windows(pat.len()).enumerate() {
            if !pat.iter().zip(b).all(|(p,v)|p.map_or(true,|x|x==*v)){continue;}
            let live=base.checked_add(rva+j)?;
            if !b.iter().enumerate().all(|(k,v)| bytes::<1>(live+k)==Some([*v])) {continue;}
            let delta=i32::from_le_bytes(b.get(displacement..displacement+4)?.try_into().ok()?);
            let target=live.checked_add(end)?.checked_add_signed(delta as isize)?;
            if target < base || target-base >= u32at(pe+24+56)? as usize {continue;}
            if result.is_some(){return None;}
            result=Some(target);
        }
    }
    result
}
// TGA v3.4.0 ef.categories: named events, not proof of key acquisition.
pub const KEY_EVENT_COUNT: usize = 18;
pub const KEY_EVENTS:[(&str,u32);KEY_EVENT_COUNT]=[
    ("Coiled Sword embed",14000101),("Grand Archives Main Door",63410400),
    ("Firelink Tower #1",64000250),("Firelink Tower #2",64000252),
    ("Entrance to Irina",63100451),("Undead Settlement Sewers",63100470),
    ("Irithyll Dungeon #1",63900420),("Irithyll Dungeon #2",63900450),("Irithyll Dungeon #3",63900430),
    // Key mappings validated in the beta.3.4 regression checks.
    ("Old Cell Key",63900425),
    ("Jailer's Key Ring",63900550),
    ("Lift Chamber Key",63000155),
    ("Cell Key",63000156),
    ("Contraption Key",14500610),
    // Validated mappings and secondary diagnostic-only flags.
    ("Grave Key",63100450),
    ("Basin of Vows",13000885),
    ("Grave Key secondary (diagnostic)",13100440),
    ("Basin of Vows secondary (diagnostic)",13005880),
];
// Restricted to the already implemented global/region paths, not a proof of
// semantic meaning for any user-supplied flag.
pub fn supported_item_flag(id:u32)->bool {
    (1..10_000).contains(&id) || (70_000_000..70_010_000).contains(&id)
        || (10_000_000..20_000_000).contains(&id) || (60_000_000..70_000_000).contains(&id)
}
// Experimental pickup path, only for explicitly configured checks.
pub fn supported_pickup_flag(id:u32)->bool {
    (50_000_000..60_000_000).contains(&id)
}
// Exact group-7 purchase bits verified in alpha.5 vanilla and randomizer tests.
// These are deliberately separate from the generic regional/item lookup.
pub fn supported_shop_flag(id:u32)->bool {matches!(id,74001020|74001090)}
fn native_check_flag(id:u32)->bool {crate::native_pickup::reward_flag(id)||supported_shop_flag(id)}
pub struct Flags { manager: Option<usize>, field: Option<usize>, native:Option<crate::native_pickup::Getter> }
impl Flags {
    pub fn new(base: Option<usize>) -> Self {
        let manager=base.and_then(|b|resolve(b,"48 c7 05 ? ? ? ? 00 00 00 00 48 8b 7c 24 38 c7 46 54 ff ff ff ff 48 83 c4 20 5e c3",3,11));
        let field=base.and_then(|b|resolve(b,"4c 8b 3d ? ? ? ? 8b 45 87 83 f8 ff 74 69 48 8d 4d 8f 48 89 4d 9f 89 45 8f 48 8d 55 8f 49 8b 4f 10",3,7));
        tracing::info!(?manager,?field,"Boss flag roots");
        let native=base.and_then(crate::native_pickup::Getter::resolve);
        tracing::info!(resolved=native.is_some(),"Native pickup getter");
        Self{manager,field,native}
    }
    pub fn global_words(&self, group_id:u32, block:u32)->Option<[u32;32]> {
        let m=self.manager.and_then(ptr)?;
        if bytes::<1>(m+0x228)?[0]==0 {return None;}
        let table=ptr(m+0x218)?;
        let group=ptr(table+group_id as usize*0x18)?;
        let data=ptr(group+block as usize*16)?;
        let mut words=[0u32;32];
        for (i,w) in words.iter_mut().enumerate(){*w=number(data+i*4)?;}
        if self.manager.and_then(ptr)!=Some(m) || ptr(m+0x218)!=Some(table) || ptr(table+group_id as usize*0x18)!=Some(group) || ptr(group+block as usize*16)!=Some(data){return None;}
        Some(words)
    }
    pub fn cinders(&self)->[Option<bool>;4] {
        let Some(words)=self.global_words(0,9) else{return [None;4];};
        [9213u32,9212,9214,9211].map(|id| {let bit=id%1000; Some(words[(bit/32) as usize] & (1u32<<(31-bit%32)) != 0)})
    }
    pub fn coals(&self)->[Option<bool>;4] {
        let Some(words)=self.global_words(0,0) else{return [None;4];};
        [300u32,301,302,303].map(|bit| Some(words[(bit/32) as usize] & (1u32<<(31-bit%32)) != 0))
    }
    pub fn diagnostic_globals(&self)->String {
        let mut out=String::new();
        for group in [0u32,7] {for block in 0..10u32 {
            match self.global_words(group,block) {
                Some(words)=>{out.push_str(&format!("Global group {} block {}: OK\n",group,block));
                    for bit in 0..1000u32 {if words[(bit/32) as usize] & (1u32<<(31-bit%32)) !=0 {out.push_str(&format!("Flag {} = 1\n",group*10000000+block*1000+bit));}}},
                None=>out.push_str(&format!("Global group {} block {}: ---\n",group,block)),
            }
        }}
        out
    }
    // On-demand diagnostic only: same groups and map identifiers already used
    // by this project. A candidate range is not a verified key flag.
    pub fn diagnostic_key_blocks(&self)->Option<crate::key_diagnostic::Blocks> {
        use std::collections::{BTreeMap, BTreeSet};
        let m=self.manager.and_then(ptr)?;
        let f=self.field.and_then(ptr)?;
        if bytes::<1>(m+0x228)?[0]==0 {return None;}
        let mut out=BTreeMap::new();
        for group in [0u32,7] {
            for block in 0..10u32 {
                out.insert(group*10000000+block*1000,self.global_words(group,block));
            }
        }
        // Derive map prefixes from the existing 25 boss and 9 access IDs.
        // Probe group 1 and 6, sub-blocks 0..9, using the existing address resolver.
        let maps:BTreeSet<u32>=BOSSES.iter().map(|&(_,_,id)|(id%10000000)/10000)
            .chain(KEY_EVENTS.iter().map(|&(_,id)|(id%10000000)/10000)).collect();
        for group in [1u32,6] {
            for &map in &maps {
                let base=group*10000000+map*10000;
                let category=flag_category(f,base);
                let mut words_by_block=[None;10];
                if let Some(category)=category {
                    for block in 0..10u32 {
                        let id=base+block*1000;
                        words_by_block[block as usize]=(|| {
                            let data=regional_data(m,category,id)?;
                            let raw=bytes::<128>(data)?;
                            if regional_data(m,category,id)!=Some(data) {return None;}
                            let mut words=[0u32;32];
                            for (i,w) in words.iter_mut().enumerate() {
                                *w=u32::from_le_bytes(raw[i*4..i*4+4].try_into().ok()?);
                            }
                            Some(words)
                        })();
                    }
                }
                // A disappearing map is unknown, not a series of cleared flags.
                if flag_category(f,base)!=category {words_by_block=[None;10];}
                for (block,words) in words_by_block.into_iter().enumerate() {
                    out.insert(base+block as u32*1000,words);
                }
            }
        }
        if self.manager.and_then(ptr)!=Some(m) || self.field.and_then(ptr)!=Some(f)
            || bytes::<1>(m+0x228)?[0]==0 {return None;}
        Some(out)
    }
    pub fn key_events(&self)->[Option<bool>;KEY_EVENT_COUNT] {
        let mut out=[None;KEY_EVENT_COUNT];
        let Some((m,f))=self.manager.and_then(ptr).zip(self.field.and_then(ptr)) else{return out;};
        if bytes::<1>(m+0x228).map_or(true,|b|b[0]==0){return out;}
        for (i,(_,id)) in KEY_EVENTS.iter().enumerate(){out[i]=read_flag(m,f,*id);}
        if self.manager.and_then(ptr)!=Some(m)||self.field.and_then(ptr)!=Some(f){return [None;KEY_EVENT_COUNT];}
        out
    }
    // User-supplied regional group 1 flag IDs only. Unknown remains unknown.
    // The vanilla 25-flag sample and all diagnostic reads are unchanged.
    pub fn sample_custom(&self, ids: &[u32]) -> std::collections::BTreeMap<u32,Option<bool>> {
        let mut out:std::collections::BTreeMap<_,_>=ids.iter().map(|&id|(id,None)).collect();
        if ids.is_empty() { return out; }
        let Some((m,f))=self.manager.and_then(ptr).zip(self.field.and_then(ptr)) else{return out;};
        if bytes::<1>(m+0x228).map_or(true,|b|b[0]==0){return out;}
        for (&id,value) in &mut out {
            if (10_000_000..20_000_000).contains(&id) { *value=read_flag(m,f,id); }
        }
        if self.manager.and_then(ptr)!=Some(m)||self.field.and_then(ptr)!=Some(f)
            || bytes::<1>(m+0x228).map_or(true,|b|b[0]==0) {
            for value in out.values_mut() { *value=None; }
        }
        out
    }
    // Extra item flags only; historical flags use their original sample arrays.
    pub fn sample_item_flags(&self, ids:&[u32])->std::collections::BTreeMap<u32,Option<bool>> {
        use std::collections::BTreeMap;
        let mut out:BTreeMap<_,_>=ids.iter().map(|&id|(id,None)).collect();
        if ids.is_empty() { return out; }
        let Some(m)=self.manager.and_then(ptr) else{return out;};
        if bytes::<1>(m+0x228).map_or(true,|b|b[0]==0){return out;}
        let f=self.field.and_then(ptr);
        let mut blocks:BTreeMap<(u32,u32),Option<[u32;32]>>=BTreeMap::new();
        for (&id,value) in &mut out {
            if !supported_item_flag(id) {continue;}
            let group=id/10_000_000;
            if group==0 || group==7 {
                let block=(id%10_000_000)/1000;
                let words=blocks.entry((group,block)).or_insert_with(||self.global_words(group,block));
                let bit=id%1000;
                *value=words.as_ref().map(|w|w[(bit/32) as usize] & (1u32<<(31-bit%32)) != 0);
            } else if let Some(f)=f {
                *value=read_flag(m,f,id);
            }
        }
        if self.manager.and_then(ptr)!=Some(m) || bytes::<1>(m+0x228).map_or(true,|b|b[0]==0) {
            for value in out.values_mut() {*value=None;}
        } else if self.field.and_then(ptr)!=f {
            for (&id,value) in &mut out {
                if matches!(id/10_000_000,1|6) {*value=None;}
            }
        }
        out
    }
    // Group 5 uses the same candidate regional addressing as group 1/6.
    // Read-only, no memory writes, and no changes to the existing goods reader.
    pub fn sample_pickup_flags(&self,ids:&[u32])->std::collections::BTreeMap<u32,Option<bool>> {
        let mut out:std::collections::BTreeMap<_,_>=ids.iter().copied().map(|id|(id,None)).collect();
        if ids.is_empty(){return out;}
        let Some((m,f))=self.manager.and_then(ptr).zip(self.field.and_then(ptr)) else{return out;};
        if bytes::<1>(m+0x228).map_or(true,|b|b[0]==0){return out;}
        for (&id,value) in &mut out {
            if supported_pickup_flag(id) {*value=read_flag(m,f,id);}
        }
        if self.manager.and_then(ptr)!=Some(m)||self.field.and_then(ptr)!=Some(f)
            || bytes::<1>(m+0x228).map_or(true,|b|b[0]==0) {
            for value in out.values_mut(){*value=None;}
        }
        out
    }
    // Independent global controls from the validated gesture diagnostic.
    // These are not tied to character progression or boss completion.
    fn validate_native_controls(&self,m:usize,f:usize,getter:&crate::native_pickup::Getter)->Result<(),&'static str>{
        let stable=||self.manager.and_then(ptr)==Some(m)&&self.field.and_then(ptr)==Some(f)&&
            bytes::<1>(m+0x228).is_some_and(|b|b[0]!=0)&&getter.live_matches();
        let direct=||{
            if !stable(){return None;}
            let words=self.global_words(0,6)?;
            stable().then_some(fixed_control_bits(words[0]))
        };
        if direct()!=Some((false,true)){return Err("global controls 6000/6001 unavailable or unexpected");}
        if !stable()||unsafe{getter.read(m,6000)}!=Some(false)||!stable()||
            unsafe{getter.read(m,6001)}!=Some(true)||!stable(){
            return Err("native control flags 6000/6001 did not match");
        }
        if direct()!=Some((false,true)){return Err("global controls 6000/6001 changed during native read");}
        Ok(())
    }
    // Keep the existing regional reader. Guarded native fallback is limited to
    // resolved area-zero reward flags or the two validated finite-shop bases.
    // Check independent false/true global controls before and after the batch.
    pub fn sample_checks(&self,ids:&[u32],allow_native:bool,grave_quantity_two:bool)
        ->(std::collections::BTreeMap<u32,Option<bool>>,&'static str,std::collections::BTreeSet<u32>){
        use std::collections::BTreeSet;
        let mut out=self.sample_pickup_flags(ids);
        let mut native_ids=BTreeSet::new();
        let Some(getter)=&self.native else{return (out,"signature unresolved or guard mismatch",native_ids);};
        if !allow_native{return (out,"not enabled for this sample",native_ids);}
        if !out.iter().any(|(&id,v)|native_check_flag(id)&&v.is_none()){
            return (out,"no unresolved native check flags",native_ids);
        }
        let Some((m,f))=self.manager.and_then(ptr).zip(self.field.and_then(ptr)) else{return (out,"manager unavailable",native_ids);};
        let stable=||self.manager.and_then(ptr)==Some(m)&&self.field.and_then(ptr)==Some(f)&&
            bytes::<1>(m+0x228).is_some_and(|b|b[0]!=0)&&getter.live_matches();
        if !stable(){return (out,"manager or signature changed",native_ids);}
        if let Err(reason)=self.validate_native_controls(m,f,getter){
            return (out,reason,native_ids);
        }
        for (&id,value) in &mut out{
            if native_check_flag(id)&&value.is_none(){
                if !stable(){break;}
                *value=if id==74001090&&grave_quantity_two{
                    // Two complete native reads of the existing audited eight-bit
                    // window. No new standalone flag or generic shop decoder.
                    let read=||->Option<[Option<bool>;8]>{
                        let mut bits=[None;8];
                        for (offset,bit) in bits.iter_mut().enumerate(){
                            if !stable(){return None;}
                            *bit=unsafe{getter.read(m,id+offset as u32)};
                        }
                        stable().then_some(bits)
                    };
                    grave_counter_complete(read(),read())
                }else if supported_shop_flag(id){
                    let first=unsafe{getter.read(m,id)};
                    // Two stable readings of the confirmed base bit, never the
                    // arbitrary surrounding bits or another group-7 flag.
                    if !stable(){None}else{
                        let second=unsafe{getter.read(m,id)};
                        if first==second{first}else{None}
                    }
                }else{unsafe{getter.read(m,id)}};
                if value.is_some(){native_ids.insert(id);}
            }
        }
        if !stable(){
            for value in out.values_mut(){*value=None;}
            native_ids.clear();return (out,"manager changed during native read",native_ids);
        }
        if let Err(reason)=self.validate_native_controls(m,f,getter){
            // Preserve no sampled values if the roots/controls changed mid-batch.
            for value in out.values_mut(){*value=None;}
            native_ids.clear();return (out,reason,native_ids);
        }
        (out,"native controls 6000/6001 matched",native_ids)
    }
    // On-demand developer diagnostic, never part of completion state.
    // Probe only the two audited shop bases, not arbitrary event IDs.
    // The width/order are diagnostic hypotheses; both candidate byte orders
    // are emitted and must be compared before/after a real purchase.
    pub fn diagnostic_shop_values(&self,ids:&[u32])->String{
        let mut out=String::from("Shop event value probe (experimental; raw bits only):\n");
        let ids:std::collections::BTreeSet<u32>=ids.iter().copied()
            .filter(|&id|matches!(id,74001020|74001090)).collect();
        if ids.is_empty(){out.push_str("No eligible shop groups.\n");return out;}
        let Some(getter)=&self.native else{out.push_str("Native signature unavailable.\n");return out;};
        let Some((m,f))=self.manager.and_then(ptr).zip(self.field.and_then(ptr)) else{
            out.push_str("Flag manager unavailable.\n");return out;
        };
        let stable=||self.manager.and_then(ptr)==Some(m)&&self.field.and_then(ptr)==Some(f)&&
            bytes::<1>(m+0x228).is_some_and(|b|b[0]!=0)&&getter.live_matches();
        if let Err(reason)=self.validate_native_controls(m,f,getter){
            out.push_str(&format!("{reason}.\n"));return out;
        }
        let read_bits=|id:u32|->Option<[Option<bool>;8]>{
            let mut bits=[None;8];
            for (offset,bit) in bits.iter_mut().enumerate(){
                if !stable(){return None;}
                *bit=unsafe{getter.read(m,id+offset as u32)};
            }
            stable().then_some(bits)
        };
        let mut result=String::new();
        for id in ids{
            let (a,b)=(read_bits(id),read_bits(id));
            if a.is_some()&&a==b{
                let bits=a.unwrap();
                let (lsb,msb)=shop_bit_values(bits);
                result.push_str(&format!("base {id}: ascending bits {:?} | LSB-first {:?} | MSB-first {:?}\n",bits,lsb,msb));
            }else{
                result.push_str(&format!("base {id}: unstable or unavailable\n"));
            }
        }
        if let Err(reason)=self.validate_native_controls(m,f,getter){out.push_str(&format!("{reason}; discarded results.\n"));return out;}
        out.push_str("Native controls 6000/6001 matched; two samples compared.\n");
        out.push_str(&result);
        out
    }
    // Developer export only: the Souls Modding Wiki lists 6079 as a gesture
    // pickup candidate. It is not part of the completion state.
    #[cfg(feature="dev-tools")]
    pub fn diagnostic_gesture_flag(&self)->String {
        let Some(m)=self.manager.and_then(ptr) else{return "Gesture flag probe: manager unavailable.\n".into();};
        let stable=||self.manager.and_then(ptr)==Some(m)&&
            bytes::<1>(m+0x228).is_some_and(|b|b[0]!=0);
        let sample=||{
            if !stable(){return None;}
            let words=self.global_words(0,6)?;
            let bit=|id:u32|{let b=id%1000;words[(b/32) as usize] & (1u32<<(31-b%32)) != 0};
            stable().then_some([bit(6000),bit(6001),bit(6079)])
        };
        let direct=sample();
        if direct.is_none()||direct!=sample(){
            return "Gesture flag probe: global block 6 unstable or unavailable.\n".into();
        }
        let [off,on,candidate]=direct.unwrap();
        let mut out=format!("Global control 6000: {off}; 6001: {on}\nGlobal candidate 6079: {candidate}\n");
        if off||!on{out.push_str("Native candidate 6079: skipped (global controls unexpected).\n");return out;}
        let Some(getter)=&self.native else{out.push_str("Native candidate 6079: signature unavailable.\n");return out;};
        let Some(f)=self.field.and_then(ptr) else{out.push_str("Native candidate 6079: flag field unavailable.\n");return out;};
        let native_stable=||stable()&&self.field.and_then(ptr)==Some(f)&&getter.live_matches();
        let controls=||native_stable()&&unsafe{getter.read(m,6000)}==Some(false)&&
            native_stable()&&unsafe{getter.read(m,6001)}==Some(true)&&native_stable();
        if !controls(){out.push_str("Native candidate 6079: controls unavailable or mismatched.\n");return out;}
        let a=unsafe{getter.read(m,6079)};
        let b=if native_stable(){unsafe{getter.read(m,6079)}}else{None};
        if !controls()||sample()!=direct||a.is_none()||a!=b{
            out.push_str("Native candidate 6079: unstable or unavailable.\n");
        }else{
            out.push_str(&format!("Native candidate 6079: {a:?}; matches global: {}\n",a==Some(candidate)));
        }
        out
    }
    pub fn sample(&self)->[Option<bool>;25] {
        let mut out=[None;25];
        let Some((m,f))=self.manager.and_then(ptr).zip(self.field.and_then(ptr)) else{return out;};
        if bytes::<1>(m+0x228).map_or(true,|b|b[0]==0){return out;}
        for (i,(_,_,id)) in BOSSES.iter().enumerate(){out[i]=read_flag(m,f,*id);}
        if self.manager.and_then(ptr)!=Some(m)||self.field.and_then(ptr)!=Some(f){return [None;25];}
        out
    }
}
// Group 0 block 6 starts at flag 6000, MSB-first in the first word.
fn fixed_control_bits(word:u32)->(bool,bool){
    (word & (1u32<<31)!=0,word & (1u32<<30)!=0)
}
fn shop_bit_values(bits:[Option<bool>;8])->(Option<u8>,Option<u8>){
    let (mut lsb,mut msb)=(0u8,0u8);
    for (i,b) in bits.into_iter().enumerate(){
        match b{
            Some(true)=>{lsb|=1u8<<i;msb|=1u8<<(7-i);},
            Some(false)=>{},
            None=>return (None,None),
        }
    }
    (Some(lsb),Some(msb))
}
// User's alpha.3 exports: stable LSB-first values 0 -> 1 -> 2 -> 2.
// Treat a purchase as one completed location. Unknown, unstable or
// out-of-stock-range values stay unknown (never guess or latch state).
fn grave_counter_complete(a:Option<[Option<bool>;8]>,b:Option<[Option<bool>;8]>)->Option<bool>{
    let a=a?;
    if Some(a)!=b{return None;}
    match shop_bit_values(a).0?{
        0=>Some(false),
        1|2=>Some(true),
        _=>None,
    }
}
#[cfg(test)]
mod shop_probe_tests{
    use super::*;
    #[test] fn fixed_controls_ignore_unrelated_progression_bits(){
        assert_eq!(fixed_control_bits(0x40000000),(false,true));
        assert_eq!(fixed_control_bits(0x7fffffff),(false,true));
        assert_ne!(fixed_control_bits(0),(false,true));
        assert_ne!(fixed_control_bits(0x80000000),(false,true));
        assert_ne!(fixed_control_bits(0xffffffff),(false,true));
    }
    #[test] fn only_confirmed_shop_bits_are_native_candidates(){
        for flag in [74001020,74001090]{assert!(supported_shop_flag(flag)&&native_check_flag(flag));}
        for flag in [74001021,74001091,74001027,70000100]{assert!(!supported_shop_flag(flag)&&!native_check_flag(flag));}
    }
    #[test] fn grave_counter_first_and_second_purchase_count_once(){
        let zero=[Some(false);8];
        let mut one=zero;one[0]=Some(true);
        let mut two=zero;two[1]=Some(true);
        assert_eq!(grave_counter_complete(Some(zero),Some(zero)),Some(false));
        assert_eq!(grave_counter_complete(Some(one),Some(one)),Some(true));
        assert_eq!(grave_counter_complete(Some(two),Some(two)),Some(true));
        assert_eq!(grave_counter_complete(Some(one),Some(two)),None);
        assert_eq!(grave_counter_complete(None,Some(two)),None);
        let mut missing=two;missing[0]=None;
        assert_eq!(grave_counter_complete(Some(missing),Some(missing)),None);
        let mut three=two;three[0]=Some(true);
        assert_eq!(grave_counter_complete(Some(three),Some(three)),None);
        let mut high=zero;high[7]=Some(true);
        assert_eq!(grave_counter_complete(Some(high),Some(high)),None);
    }
    #[test] fn diagnostic_decodes_both_orders_without_assuming_semantics(){
        assert_eq!(shop_bit_values([Some(false);8]),(Some(0),Some(0)));
        let mut a=[Some(false);8];a[0]=Some(true);
        assert_eq!(shop_bit_values(a),(Some(1),Some(128)));
        a[0]=Some(false);a[7]=Some(true);
        assert_eq!(shop_bit_values(a),(Some(128),Some(1)));
        a[1]=None;assert_eq!(shop_bit_values(a),(None,None));
    }
}
fn flag_category(f:usize,id:u32)->Option<u32>{
    let area=(id/100000)%100; let block=(id/10000)%10;
    let owner=ptr(f+0x10)?;
    let size=number(owner+8)? as usize;
    if size>1024{return None;}
    let vector=ptr(owner+0x10)?;
    let mut category=None;
    for i in 0..size {
        let entry=vector+i*0x38;
        if bytes::<1>(entry+0xb)?[0] as u32 != area {continue;}
        let count=bytes::<1>(entry+0x20)?[0] as usize;
        let blocks=ptr(entry+0x28)?;
        for j in 0..count {
            let e=blocks+j*0x70; let code=number(e+8)?;
            if (code>>16)&255==block && code>>24==area {
                category=number(e+0x20)?.checked_add(1).filter(|x|*x<=1024); break;
            }
        }
        if category.is_some(){break;}
    }
    category
}
fn regional_data(m:usize,category:u32,id:u32)->Option<usize>{
    let table=ptr(m+0x218)?;
    let group=ptr(table+((id/10000000)%10) as usize*0x18)?;
    ptr(group+category as usize*0xa8+((id/1000)%10) as usize*16)
}
fn flag_data(m:usize,f:usize,id:u32)->Option<usize>{
    regional_data(m,flag_category(f,id)?,id)
}
fn read_flag(m:usize,f:usize,id:u32)->Option<bool>{
    let data=flag_data(m,f,id)?;
    let bit=id%1000;
    Some(number(data+(bit/32) as usize*4)? & (1u32<<(31-bit%32)) != 0)
}
