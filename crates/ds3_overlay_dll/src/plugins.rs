//! Native opt-in plugins. Loaded once, only from an explicit allowlist.
//! The C ABI uses caller-owned buffers; native code is NOT sandboxed.
use ds3_overlay_plugin_api as api;
use ds3_overlay_common::config::PluginsConfig;
use serde::Deserialize;
use std::{collections::{BTreeMap,BTreeSet}, ffi::c_void, io::Read, os::windows::ffi::OsStrExt, path::Path};

#[link(name="kernel32")]
extern "system" {
    fn LoadLibraryExW(path:*const u16,file:*mut c_void,flags:u32)->*mut c_void;
    fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;
    fn FreeLibrary(module:*mut c_void)->i32;
}
// Microsoft Win32 LoadLibraryExW: DLL directory for its dependencies + System32.
const SEARCH_DLL_DIR:u32=0x00000100;
const SEARCH_SYSTEM32:u32=0x00000800;

#[derive(Default,Deserialize)]
#[serde(default,deny_unknown_fields)]
struct Registry { enabled:bool, plugins:Vec<Entry> }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id:String,
    #[serde(default)] enabled:bool,
    #[serde(default="yes")] show_metrics_in_main:bool,
}
fn yes()->bool {true}
fn disabled_by_config(id:&str,config:&PluginsConfig)->bool {
    let filename=format!("{id}.dll");
    config.disabled.iter().any(|name|name.eq_ignore_ascii_case(id)||name.eq_ignore_ascii_case(&filename))
}
fn id_allowed(id:&str)->bool {
    api::valid_id(id) && !matches!(id,"con"|"prn"|"aux"|"nul"|"com1"|"com2"|"com3"|"com4"|"com5"|"com6"|"com7"|"com8"|"com9"|"lpt1"|"lpt2"|"lpt3"|"lpt4"|"lpt5"|"lpt6"|"lpt7"|"lpt8"|"lpt9")
}
fn read_bounded(path:&Path,limit:usize)->std::io::Result<Vec<u8>> {
    let mut bytes=Vec::new();
    std::fs::File::open(path)?.take((limit+1) as u64).read_to_end(&mut bytes)?;
    if bytes.len()>limit {return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"file too large"));}
    Ok(bytes)
}
impl Registry {
    fn parse(bytes:&[u8])->Result<Self,String> {
        let cfg:Self=toml::from_str(std::str::from_utf8(bytes).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        let mut ids=BTreeSet::new();
        if cfg.plugins.len()>16 {return Err("max 16 plugins".into());}
        for e in &cfg.plugins {
            if !id_allowed(&e.id)||!ids.insert(&e.id) {return Err(format!("invalid/duplicate plugin id: {}",e.id));}
        }
        Ok(cfg)
    }
}

struct Slot {
    id:String, enabled:bool, main:bool,
    // Pin loaded native modules for the lifetime of the game; no hot-unload.
    _module:usize, update:Option<api::UpdateFn>, config:Vec<u8>,
    output:Option<api::Output>, error:Option<String>,
}
impl Slot {
    fn from_entry(e:Entry,global:bool,dir:&Path)->Self {
        let mut slot=Self {id:e.id,enabled:e.enabled&&global,main:e.show_metrics_in_main,_module:0,update:None,
            config:vec![],output:None,error:None};
        if !slot.enabled {return slot;}
        match slot.load(dir) {
            Ok(())=>tracing::info!(plugin=%slot.id,"Plugin loaded"),
            Err(e)=>{tracing::warn!(plugin=%slot.id,error=%e,"Plugin not loaded");slot.error=Some(e);}
        }
        slot
    }
    fn load(&mut self,dir:&Path)->Result<(),String> {
        let root=dir.canonicalize().map_err(|e|format!("Plugin directory: {e}"))?;
        let path=root.join(format!("{}.dll",self.id)).canonicalize().map_err(|e|format!("Plugin DLL: {e}"))?;
        if path.parent()!=Some(root.as_path()) || !path.is_file(){return Err("Plugin DLL must be inside plugins directory".into());}
        let cfg=root.join(format!("{}.toml",self.id));
        self.config=match read_bounded(&cfg,api::MAX_CONFIG) {
            Ok(bytes)=>bytes,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>vec![],
            Err(e)=>return Err(format!("Plugin config: {e}")),
        };
        let wide:Vec<u16>=path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            let module=LoadLibraryExW(wide.as_ptr(),std::ptr::null_mut(),SEARCH_DLL_DIR|SEARCH_SYSTEM32);
            if module.is_null(){return Err(format!("LoadLibraryExW: {}",std::io::Error::last_os_error()));}
            let version=GetProcAddress(module,b"ds3_plugin_api_version\0".as_ptr());
            let update=GetProcAddress(module,b"ds3_plugin_update_v1\0".as_ptr());
            if version.is_null() || update.is_null(){
                FreeLibrary(module);return Err("Missing API v1 exports".into());
            }
            let version:api::VersionFn=std::mem::transmute(version);
            if version()!=api::API_VERSION {
                FreeLibrary(module);return Err("Incompatible plugin API version".into());
            }
            self.update=Some(std::mem::transmute::<*mut c_void,api::UpdateFn>(update));
            self._module=module as usize;
        }
        Ok(())
    }
    fn fail(&mut self,error:String) {
        if self.error.as_deref()!=Some(error.as_str()) {tracing::warn!(plugin=%self.id,%error,"Plugin output rejected");}
        self.error=Some(error);
        self.output=None; // never display a stale character's data
    }
    fn refresh(&mut self,input:&[u8],buffer:&mut [u8]) {
        let Some(update)=self.update else{return;};
        let size=unsafe {update(input.as_ptr(),input.len() as u32,self.config.as_ptr(),self.config.len() as u32,buffer.as_mut_ptr(),buffer.len() as u32)} as usize;
        if size==0 || size>buffer.len() {self.fail("Plugin returned invalid output length or error".into());return;}
        let result=serde_json::from_slice::<api::Output>(&buffer[..size]).map_err(|e|e.to_string())
            .and_then(|output|{output.validate().map_err(str::to_owned)?;Ok(output)});
        match result {
            Ok(output)=>{self.output=Some(output);self.error=None;}
            Err(e)=>self.fail(e),
        }
    }
}

#[derive(Default)]
pub struct Manager { slots:Vec<Slot>, registry_error:Option<String> }
impl Manager {
    pub fn load(base:&Path,config:&PluginsConfig)->Self {
        if !config.enabled {return Self::default();}
        let path=base.join("plugins.toml");
        let bytes=match read_bounded(&path,64*1024) {
            Ok(b)=>b,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Self::default(),
            Err(e)=>return Self::failed(e.to_string()),
        };
        let registry=match Registry::parse(&bytes) {Ok(v)=>v,Err(e)=>return Self::failed(e)};
        let dir=config.directory(base);
        let enabled=registry.enabled;
        Self{slots:registry.plugins.into_iter().map(|e|{let allowed=enabled&&!disabled_by_config(&e.id,config);Slot::from_entry(e,allowed,&dir)}).collect(),registry_error:None}
    }
    fn failed(error:String)->Self {
        tracing::warn!(%error,"Plugin registry unavailable; no native plugins loaded");
        Self{slots:vec![],registry_error:Some(error)}
    }
    pub fn refresh(&mut self,s:&crate::game::Snapshot,bosses:&crate::trackers::BossCatalog,items:&crate::trackers::ItemCatalog) {
        if !self.slots.iter().any(|slot|slot.update.is_some()){return;}
        let input=make_input(s,bosses,items);
        let bytes=match serde_json::to_vec(&input) {
            Ok(b) if b.len()<=api::MAX_INPUT=>b,
            _=>{for slot in &mut self.slots {if slot.update.is_some(){slot.fail("Snapshot exceeds API limit".into());}}return;}
        };
        let mut buffer=vec![0u8;api::MAX_OUTPUT];
        for slot in &mut self.slots {
            buffer.fill(0);
            slot.refresh(&bytes,&mut buffer);
        }
    }
    pub fn metric(&self,id:&str)->Option<&api::Metric> {
        let (plugin,metric)=id.split_once('.')?;
        let slot=self.slots.iter().find(|s|s.id==plugin && s.main)?;
        slot.output.as_ref()?.metrics.iter().find(|m|m.id==metric)
    }
    pub fn checklist(&self,id:&str)->Option<&api::Checklist> {
        let (plugin,checklist)=id.split_once('.')?;
        let slot=self.slots.iter().find(|s|s.id==plugin)?;
        slot.output.as_ref()?.checklists.iter().find(|c|c.id==checklist)
    }
    pub fn render_checklist(&self,ui:&imgui::Ui,colors:&crate::layout::Colors,id:&str) {
        let Some(checklist)=self.checklist(id) else {ui.text("Checklist unavailable");return;};
        let done=checklist.rows.iter().filter(|r|r.done==Some(true)).count();
        let unknown=checklist.rows.iter().filter(|r|r.done.is_none()).count();
        ui.text(format!("{} ({}/{}; {} unknown)",checklist.title,done,checklist.rows.len(),unknown));
        for row in &checklist.rows {
            let (mark,color)=match row.done {
                Some(true)=>("[X]",colors.boss_done.unwrap_or([0.45,0.8,0.5,1.0])),
                Some(false)=>("[ ]",colors.boss_pending.unwrap_or([0.9,0.9,0.9,1.0])),
                None=>("[?]",colors.boss_unknown.unwrap_or([0.75,0.65,0.35,1.0])),
            };
            ui.text_colored(color,format!("{} {}",mark,row.label));
        }
    }
    pub fn render_main(&self,ui:&imgui::Ui) {
        let mut first=true;
        for slot in &self.slots {
            if !slot.main {continue;}
            if let Some(output)=&slot.output {
                for metric in &output.metrics {
                    if first {ui.separator();first=false;}
                    render_metric(ui,metric);
                }
            }
        }
    }
    pub fn render(&self,ui:&imgui::Ui,colors:&crate::layout::Colors) {
        if let Some(error)=&self.registry_error {ui.text(format!("Plugin registry: {error}"));return;}
        if self.slots.is_empty(){ui.text("No plugins configured");return;}
        for slot in &self.slots {
            ui.separator();
            ui.text(&slot.id);
            if !slot.enabled {ui.text("Disabled");continue;}
            if let Some(error)=&slot.error {ui.text(format!("Error: {error}"));continue;}
            let Some(output)=&slot.output else{ui.text("Waiting for data");continue;};
            for metric in &output.metrics {
                ui.text(format!("{}.{}",slot.id,metric.id));
                render_metric(ui,metric);
            }
            for checklist in &output.checklists {
                let done=checklist.rows.iter().filter(|r|r.done==Some(true)).count();
                let unknown=checklist.rows.iter().filter(|r|r.done.is_none()).count();
                let header=format!("{} ({}/{}; {} unknown)###plugin_{}.{}",checklist.title,done,checklist.rows.len(),unknown,slot.id,checklist.id);
                if ui.collapsing_header(header,imgui::TreeNodeFlags::DEFAULT_OPEN) {
                    for row in &checklist.rows {
                        let (mark,color)=match row.done {
                            Some(true)=>("[X]",colors.boss_done.unwrap_or([0.45,0.8,0.5,1.0])),
                            Some(false)=>("[ ]",colors.boss_pending.unwrap_or([0.9,0.9,0.9,1.0])),
                            None=>("[?]",colors.boss_unknown.unwrap_or([0.75,0.65,0.35,1.0])),
                        };
                        ui.text_colored(color,format!("{} {}",mark,row.label));
                    }
                }
            }
            if output.metrics.is_empty() && output.checklists.is_empty() {ui.text("No metrics or checklists returned");}
        }
    }
}

fn render_metric(ui:&imgui::Ui,metric:&api::Metric) {
    let value=match metric.value.as_deref() {None|Some("N/A")=>"---",Some(v)=>v};
    if let Some(max)=&metric.max {ui.text(format!("{}: {}/{}",metric.label,value,max));}
    else {ui.text(format!("{}: {}",metric.label,value));}
}
fn make_input(s:&crate::game::Snapshot,bosses:&crate::trackers::BossCatalog,items:&crate::trackers::ItemCatalog)->api::Input {
    let mut flags=BTreeMap::new();
    for &(_,_,id) in &crate::bosses::BOSSES {flags.insert(id,s.item_flag(id));}
    for &(_,id) in &crate::bosses::KEY_EVENTS {flags.insert(id,s.item_flag(id));}
    for id in [9213,9212,9214,9211,300,301,302,303] {flags.insert(id,s.item_flag(id));}
    for row in &bosses.bosses {flags.insert(row.flag,row.state(s));}
    for row in items.groups.iter().flat_map(|g| &g.items) {
        if let Some(id)=row.flag {flags.insert(id,row.flag_state(s));}
    }
    let mut inventory=Vec::new();
    let mut secondary_available=false;
    if let Some(inv)=&s.inventory {
        secondary_available=inv.secondary.is_some();
        let mut ids:BTreeSet<u32>=inv.entries.keys().copied().collect();
        if let Some((_,secondary))=&inv.secondary {ids.extend(secondary.keys().copied());}
        for id in ids {
            inventory.push(api::Item{id,primary:inv.entries.get(&id).copied().unwrap_or(0),
                secondary:inv.secondary.as_ref().map(|(_,m)|m.get(&id).copied().unwrap_or(0))});
        }
    }
    api::Input {api_version:api::API_VERSION,character:s.name.clone(),deaths:s.deaths,ng_plus:s.ng,igt_ms:s.igt,
        estus_used:s.estus_used,bone_used:s.bone_used,inventory_available:s.inventory.is_some(),secondary_available,
        bosses:bosses.bosses.iter().map(|r|api::Boss{flag:r.flag,name:r.name.clone(),region:r.region.clone(),dlc:r.dlc,defeated:r.state(s)}).collect(),
        event_flags:flags.into_iter().map(|(id,active)|api::EventFlag{id,active}).collect(),inventory}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn plugin_disable_list_matches_id_or_filename() {
        let config=PluginsConfig{disabled:vec!["EXAMPLE.DLL".into(),"another".into()],..Default::default()};
        assert!(disabled_by_config("example",&config));
        assert!(disabled_by_config("another",&config));
        assert!(!disabled_by_config("third",&config));
        let config=PluginsConfig{enabled:false,..Default::default()};
        assert!(Manager::load(Path::new("."),&config).slots.is_empty());
    }
    #[test] fn registry_opt_in_and_invalid() {
        let cfg=Registry::parse(b"enabled=true\n[[plugins]]\nid='ds3_example'").unwrap();
        assert!(!cfg.plugins[0].enabled);
        assert!(Registry::parse(b"enabled=true\n[[plugins]]\nid='../bad'").is_err());
        assert!(Registry::parse(b"enabled=true\n[[plugins]]\nid='x'\n[[plugins]]\nid='x'").is_err());
    }
    #[test] fn unknown_snapshot_never_invents_flags() {
        let input=make_input(&crate::game::Snapshot::default(),&crate::trackers::BossCatalog::default(),&crate::trackers::ItemCatalog::default());
        assert!(input.character.is_none()&&!input.inventory_available);
        assert!(input.event_flags.iter().all(|f| f.active.is_none()));
        assert_eq!(input.bosses.len(),25);
    }
}
