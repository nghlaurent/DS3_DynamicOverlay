//! DS3-specific view model/metric registry. All values are derived from sampled state.
use crate::{game::Snapshot,trackers::{BossCatalog,ItemCatalog,ItemRow,Kind},plugins::Manager};
use ds3_overlay_common::MetricMax;
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Action { Items,Bosses,Plugins,Checklist(String) }

pub struct Reading {
    pub label:String,pub value:Option<String>,pub max:Option<String>,pub unknown:usize,
    pub complete:bool,pub action:Option<Action>,
}
impl Reading {
    fn text(label:&str,value:Option<String>,action:Option<Action>)->Self {
        Self{label:label.into(),value,max:None,unknown:0,complete:false,action}
    }
    fn count(label:&str,value:Option<u32>,max:Option<u32>,unknown:usize,action:Option<Action>)->Self {
        Self{label:label.into(),value:value.map(|v|v.to_string()),max:max.map(|v|v.to_string()),unknown,
            complete:unknown==0&&value.zip(max).is_some_and(|(v,m)|m>0&&v>=m),action}
    }
    pub fn display(&self,show_max:bool,cap:MetricMax)->(String,bool) {
        self.display_with_placeholder(show_max,cap,"---",true)
    }
    // HUD-only formatting: never change the underlying sampled values.
    pub fn display_metric(&self,id:&str,has_character:bool,show_max:bool,cap:MetricMax)->(String,bool) {
        if matches!(id,"pb"|"nbtries"|"tries"|"challenge_pb"|"challenge_tries") && self.value.is_none() {
            return ("---".into(),false);
        }
        if !has_character && matches!(id,"cinders"|"coals"|"keys") {
            return ("---".into(),false);
        }
        let placeholder=match id {"igt"=>"00:00:00","ng_cycle"|"ng_plus"=>"NG+0",_=>"0"};
        // Suppress the uncertainty suffix only for the KEYS HUD metric.
        self.display_with_placeholder(show_max,cap,placeholder,id!="keys")
    }
    pub fn display_item(&self,hide_unavailable:bool)->(String,bool) {
        if hide_unavailable && matches!(self.value.as_deref(),None|Some("N/A")|Some("---")) {
            return (String::new(),false);
        }
        self.display(true,MetricMax::Auto)
    }
    fn display_with_placeholder(&self,show_max:bool,cap:MetricMax,placeholder:&str,show_unknown:bool)->(String,bool) {
        let max=match cap {MetricMax::Auto=>self.max.clone(),MetricMax::Manual(v)=>Some(v.to_string())};
        let completion=match cap {MetricMax::Auto=>self.complete,MetricMax::Manual(v)=>self.unknown==0&&self.value.as_deref().and_then(|s|s.parse::<u32>().ok()).is_some_and(|n|n>=v)};
        let mut text=match self.value.as_deref() {None|Some("N/A")|Some("---")=>placeholder,Some(v)=>v}.to_owned();
        if show_max {if let Some(max)=max {text.push('/');text.push_str(&max);}}
        if show_unknown && self.unknown>0 && self.value.is_some() {text.push_str(" ?");}
        (text,completion)
    }
}
pub struct View<'a> {
    pub snapshot:&'a Snapshot,pub bosses:&'a BossCatalog,pub items:&'a ItemCatalog,
    pub plugins:&'a Manager,pub plugins_visible:bool,pub challenge:crate::challenge::Display,
}
fn sum_states(rows:impl Iterator<Item=Option<bool>>)->(Option<u32>,u32,usize) {
    let (mut done,mut total,mut unknown)=(0u32,0u32,0usize);
    for state in rows {total+=1;match state {Some(true)=>done+=1,None=>unknown+=1,_=>{}}}
    (if total>0&&unknown==total as usize{None}else{Some(done)},total,unknown)
}
// A gesture is not an inventory good: no fabricated item ID, and no effect
// on the KEYS metric. Reuse the validated flag/ownership consensus.
pub(crate) const GESTURE_KEY:&str="path_of_the_dragon";
fn gesture_reading(state:Option<bool>)->Reading{
    let mut reading=Reading::text("Path of the Dragon",state.map(|owned|if owned{"Owned".into()}else{"Missing".into()}),Some(Action::Items));
    reading.complete=state==Some(true);
    reading
}
impl View<'_> {
    fn boss_count(&self,label:&str,dlc:Option<bool>)->Reading {
        let (done,total,unknown)=sum_states(self.bosses.bosses.iter().filter(|r|dlc.map_or(true,|v|v==r.dlc)).map(|r|r.state(self.snapshot)));
        Reading::count(label,done,Some(total),unknown,Some(Action::Bosses))
    }
    fn item_count(&self,label:&str,kind:Kind)->Reading {
        let (done,total,unknown)=sum_states(self.items.groups.iter().filter(|g|g.kind==kind).flat_map(|g|&g.items)
            .filter(|r|kind!=Kind::Keys||r.flag.is_some()).map(|r|{
                let inv=self.snapshot.inventory.as_ref()?;
                let state=crate::key_tracking::state(inv.quantity(r.id,r.combined()),r.flag_state(self.snapshot));
                match state {crate::key_tracking::KeyState::Unknown=>None,crate::key_tracking::KeyState::Missing=>Some(false),_=>Some(true)}
            }));
        Reading::count(label,done,Some(total),unknown,Some(Action::Items))
    }
    fn upgrade(&self,id:u32,label:&str)->Reading {
        let Some(row)=self.items.groups.iter().flat_map(|g|&g.items).find(|r|r.id==id) else{return Reading::text(label,None,Some(Action::Items));};
        let held=self.snapshot.inventory.as_ref().and_then(|i|i.quantity(id,row.combined()));
        let used=if id==0x4000085D{self.snapshot.estus_used}else{self.snapshot.bone_used};
        Reading::count(label,held.zip(used).map(|(h,u)|h.saturating_add(u)),Some(row.upgrade_target()),0,Some(Action::Items))
    }
    fn lookup(&self,key:&str)->Option<(Kind,&ItemRow)> {self.items.lookup(key)}
    pub fn hide_unavailable_item(&self,key:&str)->bool {
        key==GESTURE_KEY||self.lookup(key).is_some_and(|(kind,_)|matches!(kind,Kind::Cinders|Kind::Coals|Kind::Keys|Kind::Rings))
    }
    pub fn item(&self,key:&str)->Reading {
        if key==GESTURE_KEY{return gesture_reading(self.snapshot.gesture_state);}
        if let Some(raw)=key.strip_prefix("boss:") {
            if let Ok(id)=raw.parse::<u32>() {
                if let Some(row)=self.bosses.bosses.iter().find(|r|r.flag==id){
                    let state=row.state(self.snapshot);
                    let mut r=Reading::text(&row.name,state.map(|v|if v{"Defeated".into()}else{"Pending".into()}),Some(Action::Bosses));
                    r.complete=state==Some(true);return r;
                }
            }
        }
        let Some((kind,row))=self.lookup(key) else{return Reading::text(key,None,Some(Action::Items));};
        if kind==Kind::Upgrades {return self.upgrade(row.id,&row.name);}
        if kind==Kind::Rings {
            let state=crate::rings::state(self.snapshot,row.id);
            let mut r=Reading::text(&row.name,(state!=crate::rings::State::Unknown).then(||state.label().into()),Some(Action::Items));
            r.complete=state==crate::rings::State::Equipped;
            return r;
        }
        let held=self.snapshot.inventory.as_ref().and_then(|i|i.quantity(row.id,row.combined()));
        if matches!(kind,Kind::Keys|Kind::Cinders|Kind::Coals)||row.flag.is_some() {
            if self.snapshot.inventory.is_none(){return Reading::text(&row.name,None,Some(Action::Items));}
            let flag=row.flag_state(self.snapshot);
            let state=crate::key_tracking::state(held,flag);
            let label=if flag==Some(true)&&kind==Kind::Cinders{"Placed"}else if flag==Some(true)&&kind==Kind::Coals{"Given"}else{state.label()};
            let mut r=Reading::text(&row.name,if state==crate::key_tracking::KeyState::Unknown{None}else{Some(label.into())},Some(Action::Items));
            r.complete=state.is_confirmed();r
        } else {Reading::count(&row.name,held,row.target,0,Some(Action::Items))}
    }
    pub fn metric(&self,id:&str)->Reading {
        let s=self.snapshot;
        match id {

            "status"=>Reading::text("STATUS",Some(s.status.into()),None),

            "igt"=>Reading::text("IGT",s.igt.map(|ms|{let v=ms/1000;format!("{:02}:{:02}:{:02}",v/3600,v/60%60,v%60)}),None),
            "deaths"=>Reading::count("DEATHS",s.deaths,None,0,None),
            "ng_cycle"|"ng_plus"=>Reading::text("NG+",s.ng.map(|n|format!("NG+{n}")),None),
            "bosses"=>self.boss_count("BOSSES",None),
            "bosses_base"=>self.boss_count("BASE",Some(false)),
            "bosses_dlc"=>self.boss_count("DLC",Some(true)),
            "estus_shards"=>self.upgrade(0x4000085D,"ESTUS"),
            "bone_shards"=>self.upgrade(0x4000085F,"BONE"),
            "cinders"=>self.item_count("CINDERS",Kind::Cinders),
            "coals"=>self.item_count("COALS",Kind::Coals),
            "keys"=>self.item_count("KEYS",Kind::Keys),
            "pb"|"challenge_pb"=>Reading::count("PB",self.challenge.pb,None,0,None),
            "nbtries"|"tries"|"challenge_tries"=>Reading::count("TRIES",self.challenge.tries,None,0,None),
            _=>{
                if let Some(key)=id.strip_prefix("checklist:") {
                    if self.plugins_visible {
                        if let Some(c)=self.plugins.checklist(key){
                            let (done,total,unknown)=sum_states(c.rows.iter().map(|r|r.done));
                            return Reading::count(&c.title,done,Some(total),unknown,Some(Action::Checklist(key.into())));
                        }
                    }
                    return Reading::text(key,None,Some(Action::Checklist(key.into())));
                }
                if id.contains('.') {
                    if self.plugins_visible {
                        if let Some(m)=self.plugins.metric(id){
                            let mut r=Reading::text(&m.label,m.value.clone(),Some(Action::Plugins));
                            r.max=m.max.clone();return r;
                        }
                    }
                    return Reading::text(id,None,Some(Action::Plugins));
                }
                self.item(id)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn gesture_tile_uses_consensus_and_no_count(){
        let r=gesture_reading(Some(true));assert!(r.complete);assert_eq!(r.value.as_deref(),Some("Owned"));assert!(r.max.is_none());
        let r=gesture_reading(Some(false));assert!(!r.complete);assert_eq!(r.value.as_deref(),Some("Missing"));
        let r=gesture_reading(None);assert!(!r.complete);assert_eq!(r.display_item(true),("".into(),false));
    }
    #[test] fn unknown_does_not_count_as_defeated() {
        assert_eq!(sum_states([None,None].into_iter()),(None,2,2));
        assert_eq!(sum_states([Some(true),None,Some(false)].into_iter()),(Some(1),3,1));
    }
    #[test] fn unavailable_display_uses_dashes() {
        let missing=Reading::text("IGT",None,None);
        assert_eq!(missing.display(false,MetricMax::Auto),("---".into(),false));
        let legacy=Reading::text("Plugin",Some("N/A".into()),None);
        assert_eq!(legacy.display(false,MetricMax::Auto),("---".into(),false));
        let missing_count=Reading::count("Bosses",None,Some(25),25,None);
        assert_eq!(missing_count.display(true,MetricMax::Auto),("---/25".into(),false));
    }
    #[test] fn metric_placeholders_and_item_separation() {
        let missing=Reading::text("IGT",None,None);
        assert_eq!(missing.display_metric("igt",false,false,MetricMax::Auto),("00:00:00".into(),false));
        assert_eq!(missing.display_metric("ng_cycle",false,false,MetricMax::Auto),("NG+0".into(),false));
        assert_eq!(missing.display_metric("ng_plus",false,false,MetricMax::Auto),("NG+0".into(),false));
        assert_eq!(missing.display_metric("deaths",false,false,MetricMax::Auto),("0".into(),false));
        assert_eq!(missing.display_item(false),("---".into(),false));
        assert_eq!(missing.display_item(true),("".into(),false));
        let count=Reading::count("Bosses",None,Some(25),25,None);
        assert_eq!(count.display_metric("bosses",false,true,MetricMax::Auto),("0/25".into(),false));
        assert_eq!(count.display(true,MetricMax::Auto),("---/25".into(),false));
        assert!(count.value.is_none());
        for id in ["cinders","coals","keys"] {
            let count=Reading::count(id,None,Some(4),4,None);
            assert_eq!(count.display_metric(id,false,true,MetricMax::Auto),("---".into(),false));
            assert_eq!(count.display_metric(id,true,true,MetricMax::Auto),("0/4".into(),false));
            let known=Reading::count(id,Some(2),Some(4),0,None);
            assert_eq!(known.display_metric(id,true,true,MetricMax::Auto),("2/4".into(),false));
        }
        for v in ["N/A","---"] {
            let legacy=Reading::text("Plugin",Some(v.into()),None);
            assert_eq!(legacy.display_metric("plugin.metric",false,false,MetricMax::Auto),("0".into(),false));
            assert_eq!(legacy.display(false,MetricMax::Auto),("---".into(),false));
        }
        let known=Reading::count("Bosses",Some(3),Some(25),1,None);
        assert_eq!(known.display_metric("bosses",true,true,MetricMax::Auto),("3/25 ?".into(),false));
        let complete=Reading::count("Bosses",Some(25),Some(25),0,None);
        assert_eq!(complete.display_metric("bosses",true,true,MetricMax::Auto),("25/25".into(),true));
        let held=Reading::text("Key",Some("Held".into()),None);
        assert_eq!(held.display_item(true),("Held".into(),false));
        let ng=Reading::text("NG+",Some("NG+2".into()),None);
        assert_eq!(ng.display_metric("ng_cycle",true,false,MetricMax::Auto),("NG+2".into(),false));
    }
    #[test] fn keys_hud_hides_uncertainty_suffix_only() {
        let r=Reading::count("KEYS",Some(8),Some(11),1,Some(Action::Items));
        assert_eq!(r.display_metric("keys",true,true,MetricMax::Auto),("8/11".into(),false));
        assert_eq!(r.display_metric("keys",true,false,MetricMax::Auto),("8".into(),false));
        assert_eq!(r.display_metric("keys",true,true,MetricMax::Manual(8)),("8/8".into(),false));
        assert_eq!(r.display_metric("keys",false,true,MetricMax::Auto),("---".into(),false));
        assert_eq!(r.display(true,MetricMax::Auto),("8/11 ?".into(),false));
        assert_eq!(r.display_metric("coals",true,true,MetricMax::Auto),("8/11 ?".into(),false));
        assert_eq!(r.unknown,1);
        let full=Reading::count("KEYS",Some(11),Some(11),0,None);
        assert_eq!(full.display_metric("keys",true,true,MetricMax::Auto),("11/11".into(),true));
    }
    #[test] fn max_override_is_display_only() {
        let r=Reading::count("Bosses",Some(3),Some(25),1,None);
        assert_eq!(r.display(true,MetricMax::Manual(3)),("3/3 ?".into(),false));
    }
}
