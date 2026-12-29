//! Example: independent death budget metric and three-boss checklist.
use ds3_overlay_plugin_api as api;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default,deny_unknown_fields)]
struct Config { death_budget:u32, checklist_title:String }
impl Default for Config {
    fn default()->Self {Self{death_budget:10,checklist_title:"Early bosses".into()}}
}

fn make_output(input:&api::Input,cfg:&Config)->api::Output {
    let rows=[("gundyr","Iudex Gundyr",14000800),("vordt","Vordt of the Boreal Valley",13000800),
              ("greatwood","Curse-rotted Greatwood",13100800)].into_iter().map(|(id,name,flag)|
        api::Check{id:id.into(),label:name.into(),done:input.flag(flag)}).collect();
    api::Output {
        metrics:vec![
            api::Metric{id:"death_budget".into(),label:"Death budget remaining".into(),
                value:input.deaths.map(|v|cfg.death_budget.saturating_sub(v).to_string()),max:Some(cfg.death_budget.to_string())},
            api::Metric{id:"bosses_remaining".into(),label:"Bosses remaining".into(),
                value:input.bosses.iter().all(|b|b.defeated.is_some())
                    .then(||input.bosses.iter().filter(|b|b.defeated==Some(false)).count().to_string()),max:None},
        ],
        checklists:vec![api::Checklist{id:"early_bosses".into(),title:cfg.checklist_title.clone(),rows}]
    }
}

#[no_mangle]
pub extern "C" fn ds3_plugin_api_version()->u32 {api::API_VERSION}

#[no_mangle]
pub unsafe extern "C" fn ds3_plugin_update_v1(input:*const u8,input_len:u32,config:*const u8,config_len:u32,output:*mut u8,capacity:u32)->u32 {
    if input.is_null()||output.is_null()||input_len as usize>api::MAX_INPUT||config_len as usize>api::MAX_CONFIG||capacity as usize>api::MAX_OUTPUT {return 0;}
    let input_bytes=unsafe {std::slice::from_raw_parts(input,input_len as usize)};
    let Ok(s)=serde_json::from_slice::<api::Input>(input_bytes) else{return 0;};
    if s.api_version!=api::API_VERSION{return 0;}
    let cfg=if config_len==0 {Config::default()} else {
        if config.is_null(){return 0;}
        let Ok(text)=std::str::from_utf8(unsafe {std::slice::from_raw_parts(config,config_len as usize)}) else{return 0;};
        let Ok(cfg)=toml::from_str::<Config>(text) else{return 0;};
        cfg
    };
    unsafe {api::write_output(&make_output(&s,&cfg),output,capacity)}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn example_counts_and_unknown() {
        let mut s=api::Input{api_version:1,deaths:Some(3),..Default::default()};
        s.event_flags.push(api::EventFlag{id:14000800,active:Some(true)});
        let out=make_output(&s,&Config::default());
        assert_eq!(out.metrics[0].value.as_deref(),Some("7"));
        assert_eq!(out.checklists[0].rows[0].done,Some(true));
        assert_eq!(out.checklists[0].rows[1].done,None);
        assert!(out.validate().is_ok());
    }
}
