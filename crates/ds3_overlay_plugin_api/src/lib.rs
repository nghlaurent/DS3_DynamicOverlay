//! Versioned C ABI with UTF-8 JSON wire data. No Rust objects cross DLL boundaries.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const API_VERSION:u32=1;
pub const MAX_INPUT:usize=1024*1024;
pub const MAX_CONFIG:usize=64*1024;
pub const MAX_OUTPUT:usize=64*1024;
pub type VersionFn=unsafe extern "C" fn()->u32;
pub type UpdateFn=unsafe extern "C" fn(*const u8,u32,*const u8,u32,*mut u8,u32)->u32;

#[derive(Debug,Default,Serialize,Deserialize)]
pub struct Input {
    pub api_version:u32,
    pub character:Option<String>,
    pub deaths:Option<u32>,
    pub ng_plus:Option<u32>,
    pub igt_ms:Option<u32>,
    pub estus_used:Option<u32>,
    pub bone_used:Option<u32>,
    pub inventory_available:bool,
    pub secondary_available:bool,
    pub bosses:Vec<Boss>,
    pub event_flags:Vec<EventFlag>,
    pub inventory:Vec<Item>,
}
impl Input {
    pub fn flag(&self,id:u32)->Option<bool> {
        self.event_flags.iter().find(|f|f.id==id).and_then(|f|f.active)
    }
}
#[derive(Debug,Serialize,Deserialize)]
pub struct Boss {pub flag:u32,pub name:String,pub region:String,pub dlc:bool,pub defeated:Option<bool>}
#[derive(Debug,Serialize,Deserialize)]
pub struct EventFlag {pub id:u32,pub active:Option<bool>}
#[derive(Debug,Serialize,Deserialize)]
pub struct Item {pub id:u32,pub primary:u32,pub secondary:Option<u32>}

#[derive(Debug,Default,Serialize,Deserialize)]
#[serde(default,deny_unknown_fields)]
pub struct Output {pub metrics:Vec<Metric>,pub checklists:Vec<Checklist>}
#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metric {pub id:String,pub label:String,pub value:Option<String>,pub max:Option<String>}
#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checklist {pub id:String,pub title:String,pub rows:Vec<Check>}
#[derive(Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {pub id:String,pub label:String,pub done:Option<bool>}

pub fn valid_id(s:&str)->bool {
    !s.is_empty() && s.len()<=64 && s.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||b==b'_')
}
fn valid_text(s:&str)->bool {
    !s.trim().is_empty() && s.len()<=256 && !s.chars().any(|c|c.is_control()) && !s.contains("##")
}
impl Output {
    pub fn validate(&self)->Result<(), &'static str> {
        if self.metrics.len()>64 || self.checklists.len()>16 {return Err("too many metrics/checklists");}
        let mut ids=BTreeSet::new();
        for m in &self.metrics {
            if !valid_id(&m.id)||!ids.insert(&m.id)||!valid_text(&m.label)
                || m.value.as_ref().is_some_and(|s|!valid_text(s))
                || m.max.as_ref().is_some_and(|s|!valid_text(s)) {return Err("invalid/duplicate metric");}
        }
        let mut checks=BTreeSet::new();
        let mut total=0usize;
        for c in &self.checklists {
            if !valid_id(&c.id)||!checks.insert(&c.id)||!valid_text(&c.title){return Err("invalid/duplicate checklist");}
            total+=c.rows.len();
            if total>512{return Err("too many checklist rows");}
            let mut rows=BTreeSet::new();
            for r in &c.rows {
                if !valid_id(&r.id)||!rows.insert(&r.id)||!valid_text(&r.label){return Err("invalid/duplicate checklist row");}
            }
        }
        Ok(())
    }
}

/// Encode an output into a caller-owned buffer. # Safety: the pointer must
/// designate cap writable bytes, not overlap output, and be valid for the call.
/// Returns 0 on invalid output or insufficient capacity.
pub unsafe fn write_output(output:&Output,ptr:*mut u8,cap:u32)->u32 {
    if ptr.is_null() || cap as usize>MAX_OUTPUT || output.validate().is_err(){return 0;}
    let Ok(data)=serde_json::to_vec(output) else{return 0;};
    if data.is_empty()||data.len()>cap as usize{return 0;}
    unsafe {std::ptr::copy_nonoverlapping(data.as_ptr(),ptr,data.len());}
    data.len() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wire_roundtrip_and_unknown() {
        let input=Input {api_version:API_VERSION,event_flags:vec![EventFlag{id:14000800,active:None}],..Default::default()};
        let decoded:Input=serde_json::from_slice(&serde_json::to_vec(&input).unwrap()).unwrap();
        assert_eq!(decoded.flag(14000800),None);
    }
    #[test] fn reject_duplicate_and_invalid_ids() {
        assert!(!valid_id("../bad")); assert!(!valid_id("bad.dll"));
        let output=Output {metrics:vec![Metric{id:"x".into(),label:"Label".into(),value:None,max:None},Metric{id:"x".into(),label:"Other".into(),value:None,max:None}],checklists:vec![]};
        assert!(output.validate().is_err());
    }
}
