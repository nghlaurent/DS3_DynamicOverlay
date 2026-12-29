//! Manual read-only before/after capture. Candidate changes never affect the tracker.
use crate::{bosses::{KEY_EVENTS, KEY_EVENT_COUNT}, game::{Reader, Snapshot}, items::GROUPS};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Blocks = BTreeMap<u32, Option<[u32;32]>>;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Identity {
    player: usize,
    name: String,
    ng: u32,
}
impl Identity {
    fn from_snapshot(s: &Snapshot) -> Option<Self> {
        Some(Self { player:s.player_ptr?, name:s.name.clone()?, ng:s.ng? })
    }
}

struct Capture {
    identity: Identity,
    keys: Vec<(u32, &'static str, Option<u32>)>,
    events: [Option<bool>;KEY_EVENT_COUNT],
    blocks: Blocks,
    igt: Option<u32>,
}
fn quantities(s:&Snapshot)->Option<Vec<(u32,&'static str,Option<u32>)>> {
    let inv=s.inventory.as_ref()?;
    // Require both lists for valid possession quantities.
    inv.secondary.as_ref()?;
    let (_,items)=GROUPS.iter().find(|&&(group,_)|group=="Keys and access")?;
    Some(items.iter().map(|&(id,name)|(id,name,inv.quantity(id,true))).collect())
}
fn bit(words:&[u32;32], n:u32)->bool {
    words[(n/32) as usize] & (1u32<<(31-n%32)) != 0
}
fn block_changes(before:&Blocks,after:&Blocks)->(Vec<u32>,Vec<u32>,usize,usize) {
    let mut set=Vec::new(); let mut cleared=Vec::new();
    let mut compared=0; let mut unavailable=0;
    for (&base,old) in before {
        if let (Some(a),Some(Some(b)))=(old,after.get(&base)) {
            compared+=1;
            for n in 0..1000u32 {
                match (bit(a,n),bit(b,n)) {
                    (false,true)=>set.push(base+n),
                    (true,false)=>cleared.push(base+n),
                    _=>{}
                }
            }
        } else {unavailable+=1;}
    }
    unavailable+=after.keys().filter(|id|!before.contains_key(*id)).count();
    (set,cleared,compared,unavailable)
}
fn capture(reader:&Reader)->Result<Capture,&'static str> {
    let first=reader.sample(None,false);
    let identity=Identity::from_snapshot(&first).ok_or("Character / NG unavailable")?;
    let keys=quantities(&first).ok_or("Inventory unavailable")?;
    let blocks=reader.diagnostic_key_blocks().ok_or("Flag manager unavailable")?;
    let last=reader.sample(None,false);
    if Identity::from_snapshot(&last).as_ref()!=Some(&identity)
        || quantities(&last).as_ref()!=Some(&keys)
        || last.key_events!=first.key_events {
        return Err("Data changed during capture; retry while idle");
    }
    // A readable candidate block must agree with the existing named reader
    // wherever a named flag is also readable. Discard inconsistent captures.
    for (i,&(_,id)) in KEY_EVENTS.iter().enumerate() {
        if let (Some(expected),Some(Some(words)))=(last.key_events[i],blocks.get(&(id/1000*1000))) {
            if bit(words,id%1000)!=expected {return Err("Flag sample changed; retry while idle");}
        }
    }
    if !blocks.values().any(|b|b.is_some()) {return Err("No readable flag blocks");}
    Ok(Capture {identity,keys,events:last.key_events,blocks,igt:last.igt})
}
fn report(before:&Capture,after:&Capture)->String {
    let (set,cleared,compared,unavailable)=block_changes(&before.blocks,&after.blocks);
    let mut out=String::new();
    let _=writeln!(out,concat!("DS3 key diagnostic V", env!("CARGO_PKG_VERSION"), "\nFlag differences are diagnostic; they do not enable new key mappings.\nCharacter: {:?}\nNG: {}\nIGT before/after (ms): {:?} -> {:?}\nCompared blocks: {}\nUnavailable blocks: {}"),
        before.identity.name,before.identity.ng,before.igt,after.igt,compared,unavailable);
    let _=writeln!(out,"\nKey inventory before -> after:");
    for ((id,name,a),(_,_,b)) in before.keys.iter().zip(&after.keys) {
        let _=writeln!(out,"0x{id:08X} {name}: {a:?} -> {b:?}");
    }
    let _=writeln!(out,"\nNamed access events before -> after:");
    for (i,(name,id)) in KEY_EVENTS.iter().enumerate() {
        let _=writeln!(out,"{id} {name}: {:?} -> {:?}",before.events[i],after.events[i]);
    }
    let _=writeln!(out,"\nNewly set candidates: {}",set.len());
    for id in set {let _=writeln!(out,"+ {id}");}
    let _=writeln!(out,"\nNewly cleared candidates: {}",cleared.len());
    for id in cleared {let _=writeln!(out,"- {id}");}
    let _=writeln!(out,"\nBlock availability (1000 IDs per base):");
    for (&base,a) in &before.blocks {
        let b=after.blocks.get(&base).and_then(|v|v.as_ref());
        let _=writeln!(out,"{base}: {} -> {}",if a.is_some(){"OK"}else{"---"},if b.is_some(){"OK"}else{"---"});
    }
    out
}
fn save_report(text:&str)->std::io::Result<PathBuf> {
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let path=std::env::temp_dir().join(format!("ds3_key_diff_{stamp}.txt"));
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    file.write_all(text.as_bytes())?;
    Ok(path)
}

#[derive(Default)]
pub struct Session {
    before: Option<Capture>,
    status: String,
}
impl Session {
    pub fn observe(&mut self,s:&Snapshot) {
        if let Some(before)=&self.before {
            if Identity::from_snapshot(s).as_ref()!=Some(&before.identity)
                || matches!((before.igt,s.igt),(Some(a),Some(b)) if b<a) {
                self.before=None;
                self.status="Baseline cleared: character / cycle / timer changed".into();
            }
        }
    }
    pub fn render(&mut self,ui:&imgui::Ui,reader:&Reader) {
        ui.text_wrapped("Capture BEFORE, perform exactly one action, then capture AFTER. Results are diagnostic only.");
        if ui.button("Capture BEFORE") {
            match capture(reader) {
                Ok(c)=>{self.before=Some(c); self.status="BEFORE captured. Perform one action.".into();}
                Err(e)=>{self.before=None;self.status=format!("BEFORE failed: {e}");}
            }
        }
        if ui.button("Capture AFTER + export") {
            self.status=match &self.before {
                Some(before)=>match capture(reader) {
                    Ok(after) if after.identity==before.identity
                        && !matches!((before.igt,after.igt),(Some(a),Some(b)) if b<a)=>{
                        let (_,_,compared,_)=block_changes(&before.blocks,&after.blocks);
                        if compared==0 {"No comparable blocks; capture again.".into()}
                        else {match save_report(&report(before,&after)) {
                            Ok(path)=>format!("Exported: {}",path.display()),
                            Err(e)=>format!("Export failed: {e}"),
                        }}
                    }
                    Ok(_)=>"Character / cycle / timer changed. Capture BEFORE again.".into(),
                    Err(e)=>format!("AFTER failed: {e}"),
                },
                None=>"Capture BEFORE first.".into(),
            };
            // One comparison per baseline, including failed attempts.
            self.before=None;
        }
        if ui.button("Clear baseline") {
            self.before=None; self.status="Baseline cleared.".into();
        }
        if !self.status.is_empty() {ui.text_wrapped(&self.status);}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diff_only_compares_readable_blocks_and_excludes_padding() {
        let mut a=[0u32;32]; a[0]=1<<31;
        let mut b=[0u32;32]; b[0]=1<<30; b[31]=1; // padding bit 1023
        let before=Blocks::from([(1000,Some(a)),(2000,None),(3000,Some(a))]);
        let after=Blocks::from([(1000,Some(b)),(2000,Some(b)),(3000,None)]);
        assert_eq!(block_changes(&before,&after),(vec![1001],vec![1000],1,2));
    }
}
