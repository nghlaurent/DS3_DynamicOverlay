//! Experimental opt-in reward flag reader, based on the user-supplied TGA v3.4.0
//! Event Flags script (sfix and Dasaav): ef.get_call / ef.getFlag.
//! Only reads; no patching, allocation in the game, flag writes or setter.
//! Native invocation is NOT validated on DS3 1.15.2 by this delivery.
use crate::game::bytes;

const PREFIX_LEN:usize=15;
const TGA_PREFIX:[Option<u8>;PREFIX_LEN]=[
    Some(0x40),Some(0x53),Some(0x48),Some(0x83),Some(0xec),None,
    Some(0x80),Some(0xb9),None,None,None,None,Some(0x00),Some(0x8b),Some(0xda),
];
fn candidate(prefix:&[u8])->bool {
    prefix.len()==PREFIX_LEN &&
        TGA_PREFIX.iter().zip(prefix).all(|(p,b)|p.map_or(true,|v|v==*b))
}
pub(crate) fn reward_flag(id:u32)->bool {(50_000_000..50_100_000).contains(&id)}

pub(crate) struct Getter {address:usize,prefix:[u8;PREFIX_LEN]}
impl Getter {
    pub fn resolve(base:usize)->Option<Self>{
        let file=std::fs::read(std::env::current_exe().ok()?).ok()?;
        let u16at=|i:usize|Some(u16::from_le_bytes(file.get(i..i.checked_add(2)?)?.try_into().ok()?));
        let u32at=|i:usize|Some(u32::from_le_bytes(file.get(i..i.checked_add(4)?)?.try_into().ok()?));
        let pe=u32at(0x3c)? as usize;
        if file.get(pe..pe.checked_add(4)?)?!=b"PE\0\0"||u16at(pe+4)?!=0x8664||u16at(pe+24)?!=0x20b{return None;}
        let sections=u16at(pe+6)? as usize;
        if sections==0||sections>96{return None;}
        let table=pe.checked_add(24+u16at(pe+20)? as usize)?;
        let mut found=None;
        for i in 0..sections{
            let s=table.checked_add(i*40)?;
            if file.get(s..s.checked_add(8)?)?!=b".text\0\0\0"{continue;}
            if u32at(s+36)? & 0x20000000==0{return None;}
            let rva=u32at(s+12)? as usize;
            let start=u32at(s+20)? as usize;
            let raw=u32at(s+16)? as usize;
            let virtual_len=u32at(s+8)? as usize;
            let max=raw.min(virtual_len);
            let section=file.get(start..start.checked_add(max)?)?;
            for (j,p) in section.windows(PREFIX_LEN).enumerate(){
                if !candidate(p){continue;}
                // Reject ambiguous *disk* matches even if another is patched live.
                if found.is_some(){return None;}
                let address=base.checked_add(rva.checked_add(j)?)?;
                let prefix:[u8;PREFIX_LEN]=p.try_into().ok()?;
                found=Some(Self{address,prefix});
            }
        }
        let getter=found?;
        // Current reader already uses manager+0x228 as its readiness guard.
        // If the native prologue points elsewhere, fail closed instead of guessing.
        if u32::from_le_bytes(getter.prefix[8..12].try_into().ok()?)!=0x228
            || !getter.live_matches(){return None;}
        Some(getter)
    }
    pub fn live_matches(&self)->bool {bytes::<PREFIX_LEN>(self.address)==Some(self.prefix)}
    // SAFETY: caller must supply a live, initialized DS3 flag manager and
    // verify stable roots before/after. The function ABI (RCX manager,
    // EDX flag ID, AL result) is inferred from TGA's supplied call wrapper.
    // Even with these checks, native calls in an injected process are experimental.
    pub unsafe fn read(&self,manager:usize,id:u32)->Option<bool>{
        if !self.live_matches()||id==0||id>i32::MAX as u32{return None;}
        let f:unsafe extern "system" fn(usize,u32)->u8=unsafe{std::mem::transmute(self.address)};
        match unsafe{f(manager,id)} {0=>Some(false),1=>Some(true),_=>None}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn scope_only_reward_area_zero(){
        for n in [50002180,50002110,50006520,50006232]{assert!(reward_flag(n));}
        for n in [53900040,53000210,54000050,14000800,9213]{assert!(!reward_flag(n));}
    }
    #[test] fn pattern_guard(){
        // Synthetic instruction bytes, not a dump of the game executable.
        let mut p=[0x40,0x53,0x48,0x83,0xec,0x20,0x80,0xb9,0x28,2,0,0,0,0x8b,0xda];
        assert!(candidate(&p));p[14]=0xdb;assert!(!candidate(&p));
    }
}
