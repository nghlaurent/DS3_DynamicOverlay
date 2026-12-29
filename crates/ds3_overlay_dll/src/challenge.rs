//! DS3 challenge runtime. PB/cap/goal semantics from the supplied Sully ER
//! DynamicOverlay reference; save identity and readiness are DS3-specific.
use crate::{game::Snapshot,trackers::BossCatalog};
use ds3_overlay_common::{ChallengeConfig,PbDirection};
use serde::{Deserialize,Serialize};
use std::{fs,path::PathBuf};

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
struct Rules {
    source:String, mode:PbDirection, budget:String, max:u32, start_flag:u32, boss_flags:Vec<u32>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
struct Run {
    slot:u8, name:String, last_igt:u32, last_deaths:u32, last_bosses:u32,
    baseline:Option<u32>, armed:bool, ended:bool,
}
#[derive(Clone,Debug,Default,Serialize,Deserialize)]
struct Saved {
    rules:Option<Rules>, pb:Option<u32>, tries:u32, runs:Vec<Run>,
}
#[derive(Clone,Copy,Debug,Default)]
pub struct Display {
    pub enabled:bool, pub pb:Option<u32>, pub tries:Option<u32>, pub status:&'static str,
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Frame {
    slot:u8,name:String,igt:u32,deaths:u32,bosses:u32,base:u32,dlc:u32,start:Option<bool>,
}
fn metric_valid(s:&str)->bool {matches!(s,"deaths"|"bosses"|"bosses_base"|"bosses_dlc"|"igt")}
impl Frame {
    fn value(&self,s:&str)->u32 {
        match s {"deaths"=>self.deaths,"bosses"=>self.bosses,"bosses_base"=>self.base,
            "bosses_dlc"=>self.dlc,"igt"=>self.igt/1000,_=>0}
    }
    fn sample(s:&Snapshot,catalog:&BossCatalog)->Option<Self> {
        if s.player_ptr.is_none() || s.ng!=Some(0) || s.map_raw.is_none() || catalog.bosses.is_empty() {return None;}
        let mut base=0;let mut dlc=0;
        for row in &catalog.bosses {
            if row.state(s)? {if row.dlc{dlc+=1;}else{base+=1;}}
        }
        Some(Self{slot:s.save_slot?,name:s.name.clone()?,igt:s.igt?,deaths:s.deaths?,
            bosses:base+dlc,base,dlc,start:s.challenge_start})
    }
}
pub struct Tracker {
    path:PathBuf, saved:Saved, last:Option<Frame>, dirty:bool, display:Display,
}
impl Tracker {
    pub fn new(path:PathBuf)->Self {
        let saved=match fs::metadata(&path) {
            Ok(m) if m.len()<=256*1024=>fs::read_to_string(&path).ok().and_then(|v|toml::from_str::<Saved>(&v).ok())
                .filter(|s|s.runs.len()<=10&&s.runs.iter().all(|r|r.slot<10)).unwrap_or_default(),
            _=>Saved::default(),
        };
        Self{path,saved,last:None,dirty:false,display:Display::default()}
    }
    pub fn display(&self)->Display {self.display}
    // The persistent counter remains the number of failed/completed runs.
    // HUD TRIES is the one-based attempt number, including the first attempt.
    fn show(&mut self, status:&'static str) {
        self.display=Display{enabled:true,pb:self.saved.pb,tries:Some(self.saved.tries.saturating_add(1)),status};
    }
    pub fn update(&mut self,cfg:&ChallengeConfig,source:&str,mode:PbDirection,s:&Snapshot,catalog:&BossCatalog) {
        if !cfg.enabled {
            self.last=None;self.display=Display{status:"Disabled",..Default::default()};return;
        }
        let flag_valid=cfg.start_flag==0||crate::bosses::supported_item_flag(cfg.start_flag)||crate::bosses::supported_pickup_flag(cfg.start_flag);
        if !flag_valid||!metric_valid(source)||!metric_valid(&cfg.budget_metric)||(mode==PbDirection::Min&&cfg.budget_max==0) {
            self.last=None;self.display=Display{enabled:true,status:"Invalid rules",..Default::default()};return;
        }
        let mut boss_flags:Vec<u32>=catalog.bosses.iter().map(|b|b.flag).collect();boss_flags.sort_unstable();
        let rules=Rules{source:source.into(),mode,budget:cfg.budget_metric.clone(),max:cfg.budget_max,start_flag:cfg.start_flag,boss_flags};
        if self.saved.rules.as_ref()!=Some(&rules) {
            self.saved=Saved{rules:Some(rules.clone()),pb:(mode==PbDirection::Max).then_some(0),..Default::default()};
            self.last=None;self.dirty=true;
        }
        let Some(frame)=Frame::sample(s,catalog) else {
            self.last=None;
            self.show(if s.ng.is_some_and(|ng|ng>0) {"NG+ unsupported"} else {"Waiting for game"});
            self.flush();return;
        };
        // Require successive in-game samples with advancing IGT for the same save.
        let ready=self.last.as_ref().is_some_and(|prev|prev.slot==frame.slot&&prev.name==frame.name&&frame.igt>prev.igt);
        self.last=Some(frame.clone());
        if !ready {self.show("Paused");self.flush();return;}
        self.apply(&rules,&frame);
        self.flush();
    }
    fn apply(&mut self,rules:&Rules,f:&Frame) {
        let existing=self.saved.runs.iter().position(|r|r.slot==f.slot);
        let same=existing.is_some_and(|i|self.saved.runs[i].name==f.name);
        // Same-name replacement is accepted only with reset counters + lower IGT.
        let fresh=same&&existing.is_some_and(|i| {
            let r=&self.saved.runs[i];
            f.igt<r.last_igt&&f.deaths==0&&f.bosses==0
        });
        let index=if !same||fresh {
            let run=Run{slot:f.slot,name:f.name.clone(),last_igt:f.igt,last_deaths:f.deaths,last_bosses:f.bosses,
                baseline:(rules.start_flag==0).then_some(0),armed:false,ended:false};
            self.dirty=true;
            if let Some(i)=existing {self.saved.runs[i]=run;i}
            else {self.saved.runs.push(run);self.saved.runs.len()-1}
        } else {existing.unwrap()};
        let r=&mut self.saved.runs[index];
        // Non-fresh rollbacks or inconsistent snapshots never re-arm a failed run.
        if f.igt<r.last_igt||f.deaths<r.last_deaths||f.bosses<r.last_bosses {
            self.show("Counter rollback");return;
        }
        if f.deaths!=r.last_deaths||f.bosses!=r.last_bosses {self.dirty=true;}
        r.last_igt=f.igt;r.last_deaths=f.deaths;r.last_bosses=f.bosses;
        if r.ended {self.show(if rules.mode==PbDirection::Max {"Failed"}else{"Completed"});return;}
        let budget=f.value(&rules.budget);
        if rules.start_flag!=0 {
            match f.start {
                Some(false)=>{if !r.armed {r.armed=true;self.dirty=true;} self.show("Waiting for start flag");return;}
                Some(true) if r.baseline.is_none()&&r.armed=>{r.baseline=Some(budget);self.dirty=true;}
                Some(true)=>{}
                None=>{self.show("Start flag unavailable");return;}
            }
        }
        let Some(baseline)=r.baseline else {self.show("Waiting for start flag");return;};
        let relative=budget.saturating_sub(baseline);
        let observed=f.value(&rules.source);
        match rules.mode {
            PbDirection::Max if relative>rules.max=>{
                r.ended=true;self.saved.tries=self.saved.tries.saturating_add(1);self.dirty=true;
                self.show("Failed");
            }
            PbDirection::Max=>{
                if self.saved.pb.is_none_or(|old|observed>old) {self.saved.pb=Some(observed);self.dirty=true;}
                self.show("Running");
            }
            PbDirection::Min if relative>=rules.max=>{
                r.ended=true;self.saved.tries=self.saved.tries.saturating_add(1);self.dirty=true;
                if self.saved.pb.is_none_or(|old|observed<old) {self.saved.pb=Some(observed);}
                self.show("Completed");
            }
            PbDirection::Min=>self.show("Running"),
        }
    }
    fn flush(&mut self) {
        if !self.dirty {return;}
        let result=toml::to_string_pretty(&self.saved).map_err(|e|e.to_string()).and_then(|raw|{
            let temporary=self.path.with_extension("toml.tmp");
            fs::write(&temporary,raw).map_err(|e|e.to_string())?;
            fs::rename(&temporary,&self.path).map_err(|e|e.to_string())
        });
        match result {Ok(())=>self.dirty=false,Err(e)=>tracing::warn!(%e,"Challenge state could not be saved")}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn rules(mode:PbDirection)->Rules {
        Rules{source:(if mode==PbDirection::Max {"bosses"}else{"deaths"}).into(),mode,
            budget:(if mode==PbDirection::Max{"deaths"}else{"bosses"}).into(),max:if mode==PbDirection::Max{0}else{2},start_flag:0,boss_flags:vec![]}
    }
    fn f(slot:u8,igt:u32,deaths:u32,bosses:u32)->Frame {Frame{slot,name:"Test".into(),igt,deaths,bosses,base:bosses,dlc:0,start:None}}
    fn tracker()->Tracker {Tracker{path:"unused".into(),saved:Saved::default(),last:None,dirty:false,display:Display::default()}}
    #[test] fn tries_display_is_one_based_without_migrating_saved_count() {
        let mut t=tracker();
        t.show("Running");assert_eq!(t.display().tries,Some(1));assert_eq!(t.saved.tries,0);
        let r=rules(PbDirection::Max);
        t.apply(&r,&f(0,100,1,0));assert_eq!(t.saved.tries,1);assert_eq!(t.display().tries,Some(2));
        let raw=toml::to_string_pretty(&t.saved).unwrap();
        t.saved=toml::from_str(&raw).unwrap();
        t.apply(&r,&f(0,200,1,1));assert_eq!(t.display().tries,Some(2));
        assert_eq!(t.saved.tries,1);
    }
    #[test] fn max_once_and_separate_slots() {
        let mut t=tracker();let r=rules(PbDirection::Max);
        t.apply(&r,&f(0,100,0,2));assert_eq!(t.saved.pb,Some(2));
        t.apply(&r,&f(0,200,2,2));assert_eq!(t.saved.tries,1);
        t.apply(&r,&f(0,300,3,5));assert_eq!(t.saved.pb,Some(2));assert_eq!(t.saved.tries,1);
        t.apply(&r,&f(1,100,0,3));assert_eq!(t.saved.pb,Some(3));
        t.apply(&r,&f(0,400,4,6));assert_eq!(t.saved.tries,1);
        t.apply(&r,&f(0,10,0,0));t.apply(&r,&f(0,20,1,0));assert_eq!(t.saved.tries,2);
    }
    #[test] fn min_once_and_lower_is_better() {
        let mut t=tracker();let r=rules(PbDirection::Min);
        t.apply(&r,&f(0,100,3,1));assert_eq!(t.saved.pb,None);
        t.apply(&r,&f(0,200,4,2));assert_eq!(t.saved.pb,Some(4));
        t.apply(&r,&f(0,300,6,3));assert_eq!(t.saved.tries,1);
        t.apply(&r,&f(1,100,1,2));assert_eq!(t.saved.pb,Some(1));assert_eq!(t.saved.tries,2);
    }
    #[test] fn flag_requires_false_then_true() {
        let mut t=tracker();let mut r=rules(PbDirection::Max);r.start_flag=14000101;
        let mut v=f(0,100,2,1);v.start=Some(true);t.apply(&r,&v);assert_eq!(t.saved.pb,None);
        v.igt=200;v.start=Some(false);t.apply(&r,&v);
        v.igt=300;v.start=Some(true);t.apply(&r,&v);assert_eq!(t.saved.pb,Some(1));
        v.igt=400;v.deaths=3;t.apply(&r,&v);assert_eq!(t.saved.tries,1);
    }
    #[test] fn serialized_run_remains_ended() {
        let mut t=tracker();let r=rules(PbDirection::Max);
        t.apply(&r,&f(0,100,1,0));
        let raw=toml::to_string_pretty(&t.saved).unwrap();
        t.saved=toml::from_str(&raw).unwrap();
        t.apply(&r,&f(0,200,1,1));assert_eq!(t.saved.tries,1);
    }
}
