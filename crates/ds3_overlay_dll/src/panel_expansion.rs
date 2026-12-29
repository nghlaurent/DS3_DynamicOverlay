//! Presentation-only state for F6/F7; independent for each panel.
use ds3_overlay_common::BossPanelScope;

#[derive(Default)]
pub(crate) struct Expansion {
    last: Option<(Option<u32>, Option<String>, bool, BossPanelScope)>,
}
impl Expansion {
    pub(crate) fn reset(&mut self) {self.last=None;}
    pub(crate) fn update(&mut self,map:Option<u32>,subregion:Option<&str>,all:bool,scope:BossPanelScope)->bool {
        let next=(map,subregion.map(str::to_owned),all,scope);
        let changed=self.last.as_ref()!=Some(&next);
        self.last=Some(next);
        changed
    }
}
pub(crate) fn opened(all:bool,reset:bool,current:bool)->(bool,imgui::Condition) {
    (all||current,if all||reset {imgui::Condition::Always}else{imgui::Condition::Once})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reset_only_on_change() {
        let mut state=Expansion::default();
        let scope=BossPanelScope::AllRegions;
        assert!(state.update(Some(1),Some("A"),false,scope));
        assert!(!state.update(Some(1),Some("A"),false,scope));
        assert!(state.update(Some(1),Some("B"),false,scope));
        assert!(state.update(Some(1),Some("B"),true,scope));
        state.reset();
        assert!(state.update(Some(1),Some("B"),true,scope));
    }
    #[test] fn modes() {
        assert!(matches!(opened(true,false,false),(true,imgui::Condition::Always)));
        assert!(matches!(opened(false,true,false),(false,imgui::Condition::Always)));
        assert!(matches!(opened(false,true,true),(true,imgui::Condition::Always)));
        assert!(matches!(opened(false,false,true),(true,imgui::Condition::Once)));
    }
}
