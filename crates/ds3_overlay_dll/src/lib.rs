
use std::ffi::c_void;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::thread;

use hudhook::hooks::dx11::ImguiDx11Hooks;
use hudhook::{eject, Hudhook};
use tracing::{error, info, warn};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW};

use hudhook::{ImguiRenderLoop, MessageFilter};

mod game;
mod region;
mod regional_bosses;
mod bosses;
mod items;
mod rings;
mod challenge;
mod key_tracking;
mod key_diagnostic;
mod layout;
mod trackers;
mod tables;
mod locale;
mod checks;
mod randomizer;
mod real_bosses;
mod reload_worker;
mod native_pickup;
mod plugins;
mod tile_metrics;
mod tile_hud;
mod hud_window;
mod fonts;
mod font_resolve;
mod icon_atlas;
mod tile_render;
mod port_panel;
mod port_hotkey;
mod panel_expansion;
use trackers::Kind;
// A compile-time switch, not a user-facing TOML setting. Keep both branches
// type-checked so the developer-only paths do not rot or trigger dead_code.
const DEV_TOOLS: bool = cfg!(feature = "dev-tools");
struct OverlayApp { visible: bool, checklist: bool, real_window:bool, real_bosses:real_bosses::RealBosses, item_window: bool, reader: game::Reader, snapshot: game::Snapshot, last: std::time::Instant, key_diagnostic: key_diagnostic::Session, layout: layout::Layout, tables: tables::Tables, plugins: plugins::Manager, plugin_window: bool, selected_plugin_checklist: Option<String>, hud: tile_hud::Hud, challenge: challenge::Tracker, boss_expansion: panel_expansion::Expansion, checks_expansion: panel_expansion::Expansion, focus_hovered: bool }
impl OverlayApp {
    // Match ER's panel/hover activation policy without writing a DS3 menu cursor bit.
    fn focus_active(&self)->bool {
        self.visible && self.hud.config().keep_overlay_focus &&
            (self.item_window || self.checklist || self.real_window || self.plugin_window || self.hud.config().show_debug || self.focus_hovered)
    }
    fn open_items(&mut self) {
        self.item_window=!self.item_window;
        if self.item_window {self.real_window=false;self.checks_expansion.reset();self.checklist=false;self.plugin_window=false;self.selected_plugin_checklist=None;self.hud.show_minimal();}
    }
    fn open_bosses(&mut self) {
        self.checklist=!self.checklist;
        if self.checklist {self.real_window=false;self.boss_expansion.reset();self.item_window=false;self.plugin_window=false;self.selected_plugin_checklist=None;self.hud.show_minimal();}
    }
    fn open_real_bosses(&mut self) {
        self.real_window=!self.real_window;
        if self.real_window {self.checklist=false;self.item_window=false;self.plugin_window=false;self.selected_plugin_checklist=None;self.hud.show_minimal();}
    }
    fn open_plugins(&mut self,selected:Option<String>) {
        let same=self.plugin_window && self.selected_plugin_checklist==selected;
        self.plugin_window=!same;
        self.selected_plugin_checklist=if self.plugin_window{selected}else{None};
        if self.plugin_window {self.real_window=false;self.item_window=false;self.checklist=false;self.hud.show_minimal();}
    }
    fn handle_tile_action(&mut self,action:tile_metrics::Action) {
        match action {
            tile_metrics::Action::Items=>self.open_items(),
            tile_metrics::Action::Bosses=>self.open_bosses(),
            tile_metrics::Action::Plugins=>self.open_plugins(None),
            tile_metrics::Action::Checklist(id)=>self.open_plugins(Some(id)),
        }
    }
}
impl ImguiRenderLoop for OverlayApp {
    fn message_filter(&self,io:&imgui::Io)->MessageFilter {
        if !self.visible || !self.hud.config().keep_overlay_focus {return MessageFilter::empty();}
        let mut filter=MessageFilter::empty();
        if self.focus_active() || io.want_capture_mouse {filter|=MessageFilter::InputMouse|MessageFilter::InputRaw;}
        if io.want_capture_keyboard||io.want_text_input {filter|=MessageFilter::InputKeyboard|MessageFilter::InputRaw;}
        filter
    }
    fn initialize(&mut self,ctx:&mut imgui::Context,render_ctx:&mut dyn hudhook::RenderContext) {
        self.hud.initialize(ctx,render_ctx,self.tables.goods());
    }
    fn render(&mut self, ui: &mut imgui::Ui) {
        self.hud.poll();
        self.real_bosses.poll(self.hud.config());
        if self.hud.pressed(ui,0) { self.open_items(); }
        if self.hud.pressed(ui,1) { self.open_bosses(); }
        if self.hud.pressed(ui,2) {
            self.hud.cycle();
            if self.hud.section_name()!=Some("minimalist") {self.real_window=false;self.item_window=false;self.checklist=false;self.plugin_window=false;self.selected_plugin_checklist=None;}
        }
        if self.hud.pressed(ui,3) { self.visible = !self.visible; }
        if self.hud.pressed(ui,4) { self.open_real_bosses(); }
        let tables_changed=self.tables.poll(self.hud.boss_locale(),self.hud.config());
        if tables_changed {self.reader.update_table_flags(self.tables.bosses().custom_ids(),self.tables.extra_flag_ids(),self.tables.checks().pickup_flag_ids(),self.tables.checks().grave_quantity_two());}
        if tables_changed || self.last.elapsed().as_millis() >= 250 {
            self.snapshot = self.reader.sample(self.hud.challenge_flag(),true);
            let (source,mode)=self.hud.challenge_pb_source();
            self.challenge.update(self.hud.challenge_config(),&source,mode,&self.snapshot,self.tables.bosses());
            if DEV_TOOLS {self.key_diagnostic.observe(&self.snapshot);}
            self.plugins.refresh(&self.snapshot,self.tables.bosses(),self.tables.goods());
            self.last = std::time::Instant::now();
        }
        if self.visible {
            let colors = &self.layout.colors;
            let _text = colors.text.map(|v| ui.push_style_color(imgui::StyleColor::Text, v));
            let _background = colors.background.map(|v| ui.push_style_color(imgui::StyleColor::WindowBg, v));
            let _title = colors.title.map(|v| ui.push_style_color(imgui::StyleColor::TitleBg, v));
            let _active = colors.title_active.map(|v| ui.push_style_color(imgui::StyleColor::TitleBgActive, v));
            let _collapsed = colors.title.map(|v| ui.push_style_color(imgui::StyleColor::TitleBgCollapsed, v));
            let metrics = &self.layout.metrics;
            let mut tile_action=None;
            if self.hud.active() {
                let view=tile_metrics::View{snapshot:&self.snapshot,bosses:self.tables.bosses(),items:self.tables.goods(),plugins:&self.plugins,plugins_visible:metrics.plugins,challenge:self.challenge.display()};
                tile_action=self.hud.render(ui,&view,colors);
            } else {
            self.layout.main.render(ui, concat!("DS3 Dynamic Overlay - V", env!("CARGO_PKG_VERSION")), || {
                    let s = &self.snapshot;
                    if metrics.status {
                        ui.text("DirectX 11 / ImGui active");
                        ui.text("Target: App 1.15.2 / Regulation 1.35");
                        ui.text(s.status);
                        if metrics.deaths || metrics.ng_plus || metrics.igt {
                            ui.separator();
                        }
                    }
                    let fmt = |v: Option<u32>| v.map(|n| n.to_string()).unwrap_or_else(|| "---".into());
                    if metrics.deaths { ui.text(format!("Deaths: {}", fmt(s.deaths))); }
                    if metrics.ng_plus { ui.text(format!("NG+: {}", fmt(s.ng))); }
                    if metrics.igt { ui.text(format!("IGT: {}", s.igt.map(|ms| { let sec=ms/1000; format!("{:02}:{:02}:{:02}",sec/3600,sec/60%60,sec%60) }).unwrap_or_else(|| "---".into()))); }
                    if metrics.bosses || metrics.boss_breakdown {
                        if metrics.status || metrics.deaths || metrics.ng_plus || metrics.igt { ui.separator(); }
                        if metrics.bosses { ui.text(format!("Bosses: {}",self.tables.bosses().counts(s,None))); }
                        if metrics.boss_breakdown { ui.text(format!("Base: {} | DLC: {}",self.tables.bosses().counts(s,Some(false)),self.tables.bosses().counts(s,Some(true)))); }
                    }
                    let ch=self.challenge.display();
                    if ch.enabled {ui.text(format!("PB: {} | TRIES: {}",fmt(ch.pb),fmt(ch.tries)));}
                    if metrics.plugins { self.plugins.render_main(ui); }
                    if metrics.hotkeys { ui.text("F6: CheckList | F7: BossList | F9: show / hide"); }
                });
            }
            if self.item_window {
                let check_scope=self.hud.checks_panel_scope();
                let expand_all=self.hud.config().checks_panel_expand_all_regions;
                let map=self.snapshot.map_raw;
                let subregion=self.tables.regions().subregion(map,self.snapshot.play_region_id);
                let reset=self.checks_expansion.update(map,subregion,expand_all,check_scope);
                let current_scope=regional_bosses::Scope::new(ds3_overlay_common::BossPanelScope::CurrentRegion,map,subregion);
                self.hud.render_detail(ui, "CheckList", &self.layout.items, port_panel::Kind::Items, || {
                    let map=self.snapshot.map_raw;
                    let subregion=self.tables.regions().subregion(map,self.snapshot.play_region_id);
                    let region=subregion.map(|name|self.tables.regions().display_name(name))
                        .or_else(||map.and_then(region::map_group)).unwrap_or("---");
                    let (done,total)=self.tables.checks().counts(&self.snapshot);
                    ui.text_wrapped(format!("Checks: {done}/{total} - Region: {region}"));
                    ui.text_wrapped(self.tables.randomizer_status());
                    ui.separator();
                    let scope=regional_bosses::Scope::new(check_scope,map,subregion);
                    let rows=self.tables.checks().visible_rows(scope);
                    if total==0 {ui.text("No checks configured");}
                    else if rows.is_empty() {ui.text("No checks in this region");}
                    let mut groups:Vec<(&str,Vec<&checks::Row>)>=Vec::new();
                    for row in rows {
                        if let Some((_,items))=groups.iter_mut().find(|(region,_)|*region==row.region.as_str()) {items.push(row);}
                        else {groups.push((row.region.as_str(),vec![row]));}
                    }
                    for (region,rows) in groups {
                        let done=rows.iter().filter(|r|r.state(&self.snapshot)==Some(true)).count();
                        let name=rows.first().and_then(|r|r.region_name.as_deref()).unwrap_or_else(||self.tables.regions().display_name(region));
                        let header=format!("{} ({}/{})###ds3_check_region_{}",name,done,rows.len(),region);
                        let current=current_scope!=regional_bosses::Scope::UnknownMap && current_scope.matches_region(region);
                        let (open,condition)=panel_expansion::opened(expand_all,reset,current);
                        ui.tree_node_config(&header).opened(open,condition).build(||{
                            for (i,row) in rows.iter().enumerate() {
                                let state=row.state(&self.snapshot);
                                let mut checked=state==Some(true);
                                let color=match state {
                                    Some(true)=>colors.boss_done.unwrap_or([0.5,0.5,0.5,0.7]),
                                    Some(false)=>colors.boss_pending.unwrap_or([0.96,0.96,0.98,1.0]),
                                    None=>colors.boss_unknown.unwrap_or([0.75,0.65,0.35,1.0]),
                                };
                                let _color=ui.push_style_color(imgui::StyleColor::Text,color);
                                let label=format!("{}{}{}###ds3_check_{}_{}",row.name,if row.dlc{" [DLC]"}else{""},if state.is_none(){" (?)"}else{""},region,i);
                                ui.checkbox(&label,&mut checked);
                                if ui.is_item_hovered() {
                                    if row.place.is_some()||row.effective_flag().is_none(){
                                        ui.tooltip(|| {
                                            if let Some(place)=row.place.as_deref(){ui.text(place);}
                                            if row.effective_flag().is_none(){ui.text(row.resolution());}
                                        });
                                    }
                                }
                            }
                        });
                    }
                    if DEV_TOOLS {
                        ui.separator();
                        if ui.collapsing_header("Pickup flag diagnostic",imgui::TreeNodeFlags::empty()) {
                            ui.text_wrapped(format!("Native pickup: {}",self.snapshot.pickup_native_status));
                            ui.text_wrapped(format!("Native flags: {:?}",self.snapshot.pickup_native_ids));
                            for row in &self.tables.checks().check {
                                ui.text_wrapped(format!("{}: {:?} ({:?}) — {}",row.name,row.state(&self.snapshot),row.effective_flag(),row.resolution()));
                            }
                            if ui.button("Export check diagnostic") {
                                let path=std::env::temp_dir().join("ds3_check_diagnostic.txt");
                                let mut report=self.tables.checks().report(&self.snapshot);
                                report.push_str(&self.reader.diagnostic_shop_values(self.tables.checks().shop_diagnostic_ids(),&self.snapshot));
                                #[cfg(feature="dev-tools")]
                                {
                                    let mode=self.tables.randomizer_status();
                                    report.push_str(&format!("Gesture probe check mode: {mode}\n"));
                                    report.push_str(&self.reader.diagnostic_gesture(&self.snapshot));
                                }
                                if let Err(e)=std::fs::write(&path,report) {
                                    warn!(?e,"Check diagnostic export failed");
                                } else {info!(?path,"Check diagnostic exported");}
                            }
                            ui.text("Export: %TEMP%/ds3_check_diagnostic.txt");
                            ui.text_wrapped("Export also probes the audited shop values and the Path of the Dragon candidate (read-only).");
                        }
                        if ui.collapsing_header("Challenge diagnostic",imgui::TreeNodeFlags::empty()) {
                            let ch=self.challenge.display();
                            ui.text(format!("Status: {}",ch.status));
                            ui.text(format!("Save slot: {:?} | Start flag: {:?}",self.snapshot.save_slot,self.snapshot.challenge_start));
                            ui.text(format!("PB: {:?} | TRIES: {:?}",ch.pb,ch.tries));
                        }
                        if self.layout.item_groups.visible(trackers::Kind::Rings.index()) && ui.collapsing_header("Ring Tracker",imgui::TreeNodeFlags::empty()) {
                            for group in self.tables.goods().groups.iter().filter(|g|g.kind==trackers::Kind::Rings) {
                                for row in &group.items {ui.text(format!("{}: {}",row.name,rings::state(&self.snapshot,row.id).label()));}
                            }
                            if let Some(eq)=&self.snapshot.ring_equipment {
                                for (i,raw) in eq.raw.iter().enumerate() {ui.text(format!("Slot {}: 0x{:08X}",i+1,raw));}
                            } else {ui.text("Ring slots unavailable");}
                            if ui.button("Export ring diagnostic") {
                                let path=std::env::temp_dir().join("ds3_ring_diagnostic.txt");
                                match std::fs::write(&path,rings::diagnostic(&self.snapshot)) {
                                    Ok(())=>info!(?path,"Ring diagnostic exported"),
                                    Err(e)=>warn!(?e,"Ring export failed"),
                                }
                            }
                            ui.text("Export: %TEMP%/ds3_ring_diagnostic.txt");
                        }
                        if ui.collapsing_header("Item Tracker",imgui::TreeNodeFlags::empty()) {
                        ui.text("Permanent upgrades, cinders, coals and keys");
                        if ui.collapsing_header("Extended key diagnostic",imgui::TreeNodeFlags::empty()) {
                            self.key_diagnostic.render(ui,&self.reader);
                        }
                        if let Some(inv)=&self.snapshot.inventory {
                            ui.text(format!("Slots: {} | Distinct IDs: {}",inv.slots,inv.entries.len()));
                            if self.tables.goods().groups.is_empty() { ui.text("No item groups configured"); }
                            for group in &self.tables.goods().groups {
                                if group.kind==Kind::Rings || !self.layout.item_groups.visible(group.kind.index()) { continue; }
                                ui.separator(); ui.text(&group.name);
                                let s=&self.snapshot;
                                if matches!(group.kind,Kind::Cinders|Kind::Coals) {
                                    let mut done=0; let mut unknown=0;
                                    for row in &group.items {
                                        let flag=row.flag_state(s);
                                        match (flag,inv.quantity(row.id,row.combined())) { (Some(true),_)=>done+=1, (_,Some(n)) if n>0=>done+=1, (Some(false),Some(0))=>{}, _=>unknown+=1 }
                                    }
                                    ui.text(format!("{}/{} confirmed ({} unknown)",done,group.items.len(),unknown));
                                }
                                if group.kind==Kind::Keys {
                                    // Only configured mapped rows count; union of possession and use.
                                    let states:Vec<_>=group.items.iter().filter(|row|row.flag.is_some()).map(|row|
                                        key_tracking::state(inv.quantity(row.id,row.combined()),row.flag_state(s))).collect();
                                    let done=states.iter().filter(|s|s.is_confirmed()).count();
                                    let unknown=states.iter().filter(|s|**s==key_tracking::KeyState::Unknown).count();
                                    ui.text(format!("Mapped keys: {}/{} ({} unknown)",done,states.len(),unknown));
                                }
                                for row in &group.items {
                                    let held=inv.quantity(row.id,row.combined());
                                    let fmt=|v:Option<u32>|v.map(|n|n.to_string()).unwrap_or_else(||"---".into());
                                    let name=if row.custom_mapping() {format!("{} (custom flag)",row.name)} else {row.name.clone()};
                                    match group.kind {
                                        Kind::Upgrades=>{
                                            let used=if row.id==0x4000085D {s.estus_used} else {s.bone_used};
                                            let total=held.zip(used).map(|(h,u)|h.saturating_add(u));
                                            ui.text(format!("{}: {}/{} (held {}, used {})",name,fmt(total),row.upgrade_target(),fmt(held),fmt(used)));
                                        }
                                        Kind::Cinders|Kind::Coals=>{
                                            let flag=row.flag_state(s);
                                            let state=match (flag,held) {
                                                (Some(true),_)=>if group.kind==Kind::Cinders {"Placed"} else {"Given"},
                                                (_,Some(n)) if n>0=>"Held",
                                                (Some(false),Some(0))=>"Missing",
                                                _=>"---",
                                            };
                                            ui.text(format!("{}: {}",name,state));
                                        }
                                        Kind::Keys=>{
                                            let used=row.flag_state(s);
                                            let state=key_tracking::state(held,used);
                                            ui.text(format!("{}: {} (held {})",name,state.label(),fmt(held)));
                                        }
                                        Kind::Rings=>{} // Rendered in the dedicated Ring Tracker above.
                                        Kind::Custom if row.flag.is_some()=>{
                                            let state=key_tracking::state(held,row.flag_state(s));
                                            if let Some(target)=row.target {ui.text(format!("{}: {} (held {}/{})",name,state.label(),fmt(held),target));}
                                            else {ui.text(format!("{}: {} (held {})",name,state.label(),fmt(held)));}
                                        }
                                        Kind::Materials|Kind::Custom=>{
                                            if let Some(target)=row.target {ui.text(format!("{}: {}/{}",name,fmt(held),target));}
                                            else {ui.text(format!("{}: {}",name,fmt(held)));}
                                        }
                                    }
                                }
                            }
                            if ui.collapsing_header("Key access events (diagnostic)",imgui::TreeNodeFlags::empty()) {
                                for (i,(name,id)) in bosses::KEY_EVENTS.iter().enumerate() {
                                    ui.text(format!("{} ({}): {:?}",name,id,self.snapshot.key_events[i]));
                                }
                            }
                            ui.separator();
                            ui.text(format!("Secondary +0x28: {}",inv.secondary.as_ref().map(|(n,_)|format!("{} slots",n)).unwrap_or_else(||"---".into())));
                            if ui.button("Export inventory diagnostic") {
                                let mut report=format!("Estus used: {:?}\nBone used: {:?}\nPrimary slots: {}\n",self.snapshot.estus_used,self.snapshot.bone_used,inv.slots);
                                report.push_str(&format!("Bone source: flask IDs\nLegacy bonfire raw: {:?}\n",self.snapshot.bonfire_raw));
                                for (id,level) in inv.flask_levels() {report.push_str(&format!("Flask 0x{:08X}: +{}\n",id,level));}
                                for (id,qty) in &inv.entries {report.push_str(&format!("0x{:08X}: {}\n",id,qty));}
                                if let Some((n,hits))=&inv.secondary {
                                    report.push_str(&format!("Secondary +0x28, slots {}\n",n));
                                    for (id,qty) in hits {report.push_str(&format!("0x{:08X}: {}\n",id,qty));}
                                } else {report.push_str("Secondary unavailable\n");}
                                for (i,id) in [9213,9212,9214,9211].iter().enumerate(){report.push_str(&format!("Cinder flag {}: {:?}\n",id,self.snapshot.cinders[i]));}
                                for (i,id) in [300,301,302,303].iter().enumerate(){report.push_str(&format!("Coal flag {}: {:?}\n",id,self.snapshot.coals[i]));}
                                for (i,(name,id)) in bosses::KEY_EVENTS.iter().enumerate(){report.push_str(&format!("Key event {} ({}): {:?}\n",id,name,self.snapshot.key_events[i]));}
                                for row in self.tables.bosses().bosses.iter().filter(|r|r.vanilla_index().is_none()) {
                                    report.push_str(&format!("Custom regional flag {} ({}): {:?} [user-supplied]\n",row.flag,row.name,row.state(&self.snapshot)));
                                }
                                for row in self.tables.goods().groups.iter().flat_map(|g| &g.items) {
                                    if let Some(flag)=row.flag {
                                        report.push_str(&format!("Configured item 0x{:08X} ({}) flag {}: {:?} [{}]\n",row.id,row.name,flag,row.flag_state(&self.snapshot),if row.custom_mapping() {"user-supplied"} else {"historical validated"}));
                                    }
                                }
                                report.push_str(&self.reader.diagnostic_globals());
                                let path=std::env::temp_dir().join("ds3_inventory_diagnostic.txt");
                                match std::fs::write(&path,report) {Ok(())=>info!(?path,"Inventory diagnostic exported"),Err(e)=>warn!(?e,"Inventory export failed")}
                            }
                            ui.text("Export: %TEMP%/ds3_inventory_diagnostic.txt");
                            if ui.collapsing_header("Raw inventory IDs",imgui::TreeNodeFlags::empty()) {
                                for (id,qty) in &inv.entries {ui.text(format!("0x{:08X}: {}",id,qty));}
                                if let Some((_,hits))=&inv.secondary {ui.separator(); ui.text("Secondary IDs"); for (id,qty) in hits {ui.text(format!("0x{:08X}: {}",id,qty));}}
                            }
                        } else {ui.text("--- - inventory unavailable");}
                        }
                    }
                });
            }
            if self.plugin_window {
                self.hud.render_detail(ui,"DS3 Plugin Checklists",&self.layout.plugins,port_panel::Kind::Plugins,|| {
                    if let Some(id)=self.selected_plugin_checklist.clone() {
                        if ui.button("All plugins") { self.selected_plugin_checklist=None; }
                        else {self.plugins.render_checklist(ui,colors,&id);}
                    }else{self.plugins.render(ui,colors);}
                });
            }
            if self.checklist {
                // Use the last valid configuration from the existing HUD hot-reload.
                let boss_scope=self.hud.boss_panel_scope();
                let expand_all=self.hud.config().boss_panel_expand_all_regions;
                let map=self.snapshot.map_raw;
                let subregion=self.tables.regions().subregion(map,self.snapshot.play_region_id);
                let reset=self.boss_expansion.update(map,subregion,expand_all,boss_scope);
                let current_scope=regional_bosses::Scope::new(ds3_overlay_common::BossPanelScope::CurrentRegion,map,subregion);
                self.hud.render_detail(ui, "BossList",&self.layout.bosses,port_panel::Kind::Bosses, || {
                        let map=self.snapshot.map_raw;
                        let play=self.snapshot.play_region_id;
                        let position=self.snapshot.region_position;
                        let subregion=self.tables.regions().subregion(map,play);
                        let region=subregion.map(|name|self.tables.regions().display_name(name))
                            .or_else(||map.and_then(region::map_group)).unwrap_or("---");
                        let bosses=&self.tables.bosses().bosses;
                        let done=bosses.iter().filter(|row|row.state(&self.snapshot)==Some(true)).count();
                        ui.text_wrapped(format!("Bosses: {done}/{} - Region: {region}",bosses.len()));
                        #[cfg(feature="dev-tools")]
                        if ui.button("Export real-bosses diagnostic"){
                            let report=self.real_bosses.report(&self.snapshot);
                            let path=std::env::temp_dir().join("ds3_real_bosses_diagnostic.txt");
                            if let Err(e)=std::fs::write(&path,report){warn!(?e,"Real-bosses export failed");}
                        }
                        if DEV_TOOLS && ui.collapsing_header("Region diagnostic (experimental)",imgui::TreeNodeFlags::empty()) {
                            ui.text(format!("Map: {}",map.map(region::map_id).unwrap_or_else(||"---".into())));
                            ui.text(format!("Region: {}",map.and_then(region::map_group).unwrap_or("---")));
                            ui.text(format!("Subregion: {}",subregion.unwrap_or("---")));
                            ui.text(format!("WorldChrMan signature: {}",if self.reader.region_resolved() {"resolved"}else{"unresolved"}));
                            ui.text(format!("Raw map: {}",map.map(|v|format!("0x{v:08X}")).unwrap_or_else(||"---".into())));
                            ui.text(format!("PlayRegionID: {}",play.map(|v|format!("{v} (0x{v:08X})")).unwrap_or_else(||"---".into())));
                            ui.text("MapNameID: --- (no verified reader)");
                            ui.text(format!("Position: {}",region::position_text(position)));
                            if ui.button("Export region diagnostic") {
                                let report=region::report(self.reader.region_resolved(),map,play,position,subregion,self.snapshot.status);
                                let path=std::env::temp_dir().join("ds3_region_diagnostic.txt");
                                match std::fs::write(&path,report) {
                                    Ok(())=>info!(?path,"Region diagnostic exported"),
                                    Err(e)=>warn!(?e,"Region export failed"),
                                }
                            }
                            ui.text("Export: %TEMP%/ds3_region_diagnostic.txt");
                        }
                        // Evidence for future Real-bosses matching, not a replacement-name claim.
                        #[cfg(feature="dev-tools")]
                        if ui.button("Export boss location diagnostic") {
                            let mut report=format!("DS3 Boss location diagnostic V{}\nLocation flags only; no randomized identity inferred.\nMap: {:?} | PlayRegionID: {:?} | Slot: {:?} | NG: {:?}\n",env!("CARGO_PKG_VERSION"),map,play,self.snapshot.save_slot,self.snapshot.ng);
                            for row in &self.tables.bosses().bosses {
                                report.push_str(&format!("{} | {} | flag {} | state {:?}\n",row.region,row.name,row.flag,row.state(&self.snapshot)));
                            }
                            let path=std::env::temp_dir().join("ds3_boss_location_diagnostic.txt");
                            match std::fs::write(&path,report) {
                                Ok(())=>info!(?path,"Boss location diagnostic exported"),
                                Err(e)=>warn!(?e,"Boss location export failed"),
                            }
                        }
                        ui.separator();
                        let scope=regional_bosses::Scope::new(boss_scope,map,subregion);
                        let rows:Vec<&trackers::BossRow>=bosses.iter().filter(|r|scope.matches(r)).collect();

                        let mut groups:Vec<(&str,Vec<&trackers::BossRow>)>=Vec::new();
                        for row in rows {
                            if let Some((_,rows))=groups.iter_mut().find(|(region,_)|*region==row.region.as_str()) {rows.push(row);}
                            else {groups.push((row.region.as_str(),vec![row]));}
                        }
                        if groups.is_empty() {
                            ui.text(if self.tables.bosses().bosses.is_empty() {"No bosses configured"} else {"No bosses in this region"});
                        }
                        for (region,rows) in groups {
                            let done=rows.iter().filter(|row|row.state(&self.snapshot)==Some(true)).count();
                            let display=rows.first().map(|row|row.display_region()).unwrap_or(region);
                            let header=format!("{} ({}/{})###ds3_region_{}",display,done,rows.len(),region);
                            let current=current_scope!=regional_bosses::Scope::UnknownMap && rows.iter().any(|r|current_scope.matches(r));
                            let (open,condition)=panel_expansion::opened(expand_all,reset,current);
                            ui.tree_node_config(&header).opened(open,condition).build(||{
                                for row in rows {
                                    let state=row.state(&self.snapshot);
                                    let mut checked=state==Some(true);
                                    let color=match state {
                                        Some(true)=>colors.boss_done.unwrap_or([0.5,0.5,0.5,0.7]),
                                        Some(false)=>colors.boss_pending.unwrap_or([0.96,0.96,0.98,1.0]),
                                        None=>colors.boss_unknown.unwrap_or([0.75,0.65,0.35,1.0]),
                                    };
                                    let _color=ui.push_style_color(imgui::StyleColor::Text,color);
                                    let name=&row.name;
                                    let label=format!("{}{}###ds3_boss_{}",name,if state.is_none(){" (?)"}else{""},row.flag);
                                    // Read-only: the local temporary is discarded, never alters game or tracker data.
                                    ui.checkbox(&label,&mut checked);
                                    if ui.is_item_hovered() {ui.tooltip(|| ui.text(row.display_place())); }
                                }
                            });
                        }
                    });
            }
            if self.real_window {
                let fr=self.tables.language()=="fr";
                let rows=self.real_bosses.blind_rows(fr,&self.snapshot,self.tables.bosses());
                self.hud.render_detail(ui,"RealBossList",&self.layout.bosses,port_panel::Kind::RealBosses,||{
                    let done=rows.iter().filter(|r|r.state==Some(true)).count();
                    ui.text_wrapped(format!("Real-bosses: {done}/{}",rows.len()));
                    let mode=self.real_bosses.mode_label();
                    ui.text_wrapped(mode);
                    if rows.iter().any(|r|r.label.is_none()){
                        let status=self.real_bosses.status();
                        if status!=mode{ui.text_wrapped(status);}
                    }
                    ui.separator();
                    for (index,row) in rows.iter().enumerate(){
                        let mut checked=row.state==Some(true);
                        let color=match row.state{
                            Some(true)=>colors.boss_done.unwrap_or([0.5,0.5,0.5,0.7]),
                            Some(false)=>colors.boss_pending.unwrap_or([0.96,0.96,0.98,1.0]),
                            None=>colors.boss_unknown.unwrap_or([0.75,0.65,0.35,1.0]),
                        };
                        let _color=ui.push_style_color(imgui::StyleColor::Text,color);
                        let label=format!("{}{}###ds3_real_boss_{index}",row.label.as_deref().unwrap_or("---"),if row.state.is_none(){" (?)"}else{""});
                        ui.checkbox(&label,&mut checked);
                    }
                });
            }
            if self.hud.config().show_debug {
                let s=&self.snapshot;
                ui.window("DS3 Debug###ds3_config_debug").size([330.0,210.0],imgui::Condition::FirstUseEver).build(||{
                    ui.text(s.status);
                    ui.text(format!("Map: {}",s.map_raw.map(region::map_id).unwrap_or_else(||"---".into())));
                    ui.text(format!("PlayRegionID: {:?}",s.play_region_id));
                    ui.text(format!("Position: {}",region::position_text(s.region_position)));
                    ui.text(format!("Save slot: {:?}",s.save_slot));
                    ui.text(format!("Region reader: {}",if self.reader.region_resolved(){"resolved"}else{"unresolved"}));
                    ui.text(format!("Inventory: {}",if s.inventory.is_some(){"available"}else{"unavailable"}));
                    ui.text(format!("Layout: {}",self.hud.section_name().unwrap_or("---")));
                    ui.text(format!("Focus option: {} | active: {}",self.hud.config().keep_overlay_focus,self.focus_active()));
                    ui.text(format!("ImGui capture mouse/key: {}/{}",ui.io().want_capture_mouse,ui.io().want_capture_keyboard));
                });
            }
            if let Some(action)=tile_action {self.handle_tile_action(action);}
            self.focus_hovered=ui.is_window_hovered_with_flags(
                imgui::WindowHoveredFlags::ANY_WINDOW | imgui::WindowHoveredFlags::ALLOW_WHEN_BLOCKED_BY_ACTIVE_ITEM
            );
        } else {
            self.focus_hovered=false;
        }
        let cursor=self.visible && self.hud.config().keep_overlay_focus &&
            (self.focus_active() || ui.io().want_capture_mouse);
        // ImGui owns this IO object in the current render context. Only change
        // its software-cursor flag after all UI borrows above have ended.
        // Set false again on F9, panel close/hover exit or config reload.
        unsafe {
            let io=imgui::sys::igGetIO();
            if !io.is_null() {(*io).MouseDrawCursor=cursor;}
        }
    }
}

const DLL_PROCESS_ATTACH: u32 = 1;

/// Last-resort sink written directly to disk, independent of the tracing worker.
const PANIC_LOG_FILE: &str = "ds3_overlay_panic.log";

/// Keeps the `tracing-appender` worker thread alive for the whole process lifetime.
///
/// Without this, the guard would be dropped when `init_overlay` returns (right after
/// `Hudhook::apply()` installs the hooks and hands control back), stopping the log
/// writer and silently discarding every record emitted afterwards from the game's
/// render thread — exactly the moment the overlay shows up or fails to.
static LOG_GUARD: OnceLock<ds3_overlay_common::LogGuard> = OnceLock::new();

fn dll_directory(hmodule: HINSTANCE) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let len = unsafe { GetModuleFileNameW(Some(hmodule.into()), &mut buf) };
    if len == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    PathBuf::from(path).parent().map(|p| p.to_path_buf())
}

/// Windows DLL entry point. Must not block or perform heavy work on attach.
///
/// # Safety
///
/// `hmodule` must be a valid module handle supplied by the loader. Called from
/// the loader lock; only lightweight setup is performed here.
#[no_mangle]
pub unsafe extern "system" fn DllMain(
    hmodule: HINSTANCE,
    reason: u32,
    _reserved: *mut c_void,
) -> bool {
    if reason == DLL_PROCESS_ATTACH {
        let _ = DisableThreadLibraryCalls(hmodule.into());
        let hmodule_addr = hmodule.0 as usize;
        thread::spawn(move || init_overlay(HINSTANCE(hmodule_addr as *mut c_void)));
    }
    true
}

fn init_overlay(hmodule: HINSTANCE) {
    // Resolve the directory the DLL lives in so config/assets/logs sit next to it.
    let base_dir = dll_directory(hmodule);
    if let Some(dir) = base_dir.clone() {
        ds3_overlay_common::set_overlay_base_dir(dir);
    }

    // Load the config *before* logging so we know whether logging is enabled. Any
    // error is captured and reported once logging (if any) is up, rather than swallowed.
    let config_path = ds3_overlay_common::default_config_path();
    let (config, config_error) = match ds3_overlay_common::load_or_create_config(&config_path) {
        Ok(cfg) => (cfg, None),
        Err(e) => (
            ds3_overlay_common::OverlayConfig::default(),
            Some(format!("{e:?}")),
        ),
    };

    // Logging is opt-in via ds3_overlay.toml (`log_enabled`), with an env-var escape hatch.
    if config.log_enabled || env_flag_enabled("DS3_OVERLAY_LOG") {
        match ds3_overlay_common::init_file_logging(
            "overlay",
            "ds3_overlay.log",
            config.log_level.as_deref(),
        ) {
            Ok(guard) => {
                let _ = LOG_GUARD.set(guard);
            }
            Err(e) => append_diag_file(&format!("Failed to init logging: {e:?}")),
        }
        install_panic_hook();
    }

    // Beyond this point tracing macros are cheap no-ops unless logging was enabled above.
    info!(
        "ds3_overlay DLL init thread started (v{})",
        env!("CARGO_PKG_VERSION")
    );
    match &base_dir {
        Some(dir) => info!("Overlay base dir: {}", dir.display()),
        None => warn!(
            "GetModuleFileNameW failed; falling back to the game exe directory for the base path"
        ),
    }
    match &config_error {
        Some(err) => error!(
            "Config load failed ({err}); using defaults ({})",
            config_path.display()
        ),
        None => info!("Config loaded from {}", config_path.display()),
    }

    let layout = layout::Layout::load(&config_path.with_file_name(layout::FILE_NAME));
    let mut tables=tables::Tables::new(config_path.parent().unwrap_or_else(||std::path::Path::new(".")).to_path_buf(),config.boss_locale.as_deref());
    tables.configure_randomizer(&config);
    let mut hud=tile_hud::Hud::new(&config,config_path.clone());
    let plugins=plugins::Manager::load(config_path.parent().unwrap_or_else(||std::path::Path::new(".")),&config.plugins);
    let reader = game::Reader::new(tables.bosses().custom_ids(),tables.extra_flag_ids(),tables.checks().pickup_flag_ids(),tables.checks().grave_quantity_two());
    let snapshot = reader.sample(config.challenge.enabled.then_some(config.challenge.start_flag),false);
    let challenge=challenge::Tracker::new(config_path.with_file_name("challenge_state.toml"));
    let real_bosses=real_bosses::RealBosses::new(config_path.parent().unwrap_or_else(||std::path::Path::new(".")),&config);
    let (checklist, item_window, real_window)=config.startup_panels();
    if checklist||item_window||real_window {hud.show_minimal();}
    let app = OverlayApp { visible: config.overlay_visible, checklist, real_window,real_bosses,item_window, reader, snapshot, last: std::time::Instant::now(), key_diagnostic: key_diagnostic::Session::default(), layout, tables, plugins, plugin_window: false, selected_plugin_checklist: None, hud, challenge, boss_expansion:Default::default(), checks_expansion:Default::default(), focus_hovered:false };

    info!("Installing DX11 hooks via hudhook");
    let result = Hudhook::builder()
        .with::<ImguiDx11Hooks>(app)
        .with_hmodule(hmodule)
        .build()
        .apply();

    match result {
        Ok(()) => info!("Hudhook applied successfully; waiting for the game's render loop"),
        Err(e) => {
            error!("Hudhook apply failed: {e:?}; ejecting DLL");
            eject();
        }
    }
}

/// Treats an env var as a boolean flag (`1`/`true`/any non-empty value except `0`/`false`).
fn env_flag_enabled(name: &str) -> bool {
    std::env::var(name)
        .map(|v| {
            let v = v.trim();
            !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false")
        })
        .unwrap_or(false)
}

/// Installs a panic hook that records the panic to the log and to a last-resort file.
///
/// This matters because the workspace builds with `panic = "abort"`, so `catch_unwind`
/// never catches anything: a panic tears the whole game down. The hook still runs
/// *before* the abort, giving us a written trace instead of a silent crash.
fn install_panic_hook() {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    if INSTALLED.set(()).is_err() {
        return;
    }

    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let message = panic_payload_str(info.payload());
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");
        let backtrace = std::backtrace::Backtrace::force_capture();

        let report =
            format!("PANIC on thread '{thread_name}' at {location}: {message}\n{backtrace}");
        error!(target: "ds3_overlay", "{report}");
        append_diag_file(&report);

        previous(info);
    }));
}

fn panic_payload_str(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_string()
    }
}

/// Appends a diagnostic record straight to `logs/ds3_overlay_panic.log`, bypassing the
/// tracing worker so crashes and logging-init failures are captured even if tracing is
/// unavailable. Falls back to stderr if the file cannot be written.
fn append_diag_file(contents: &str) {
    let dir = ds3_overlay_common::log_directory();
    if std::fs::create_dir_all(&dir).is_err() {
        eprintln!("ds3_overlay: {contents}");
        return;
    }
    match OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(PANIC_LOG_FILE))
    {
        Ok(mut file) => {
            let _ = writeln!(file, "{contents}");
        }
        Err(_) => eprintln!("ds3_overlay: {contents}"),
    }
}
