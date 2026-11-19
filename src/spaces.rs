//! Space mutations keep live tabs, closed tabs and groups together.
use crate::{model::Browser, profile::Profile};
pub fn edit(profile:&mut Profile,id:u64,name:&str,color:&str)->Result<(),String>{
    let name=name.trim();
    if name.is_empty()||name.chars().count()>40||!crate::model::valid_color(color){return Err("Choose a Space name of 1–40 characters and a valid color.".into());}
    let space=profile.spaces.iter_mut().find(|s|s.id==id).ok_or("This Space no longer exists.")?;
    space.name=name.into();space.color=color.into();Ok(())
}
pub fn remove(profile:&mut Profile,browser:&mut Browser,id:u64,destination:u64)->Result<(),String>{
    if profile.spaces.len()<=1{return Err("Keep at least one Space.".into());}
    if id==destination||!profile.spaces.iter().any(|s|s.id==id)||!profile.spaces.iter().any(|s|s.id==destination){return Err("Choose another existing Space for these tabs.".into());}
    for tab in browser.session.tabs.iter_mut().chain(&mut browser.session.closed){if tab.space==id{tab.space=destination;}}
    for group in &mut profile.groups{if group.space==id{group.space=destination;}}
    profile.spaces.retain(|s|s.id!=id);
    if browser.session.space==id{browser.session.space=destination;let active=browser.session.active;browser.activate(active);}
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn removing_space_moves_every_tab_group_and_closed_tab_without_losing_identity(){
        let mut profile=Profile::default();profile.spaces.push(crate::model::Space{id:2,name:"Work".into(),color:"#123456".into()});
        let mut browser=Browser::new(Default::default(),&profile.spaces);let active=browser.session.active;
        browser.tab_mut(active).unwrap().pinned=true;browser.tab_mut(active).unwrap().group=Some(9);
        profile.groups.push(crate::model::Group{id:9,space:1,name:"Research".into(),color:"#123456".into(),collapsed:false});
        let closed=browser.add("https://synthetic.test/".into());browser.close(closed);
        remove(&mut profile,&mut browser,1,2).unwrap();assert_eq!(browser.session.active,active);assert_eq!(browser.session.space,2);
        assert!(browser.tab(active).unwrap().pinned);assert_eq!(browser.tab(active).unwrap().group,Some(9));assert_eq!(profile.groups[0].space,2);
        assert!(browser.session.closed.iter().all(|t|t.space==2));assert!(remove(&mut profile,&mut browser,2,2).is_err());
        let before=profile.spaces[0].name.clone();assert!(edit(&mut profile,2," ","#123456").is_err());assert_eq!(profile.spaces[0].name,before);
        edit(&mut profile,2," Study ","#abcdef").unwrap();assert_eq!(profile.spaces[0].name,"Study");
    }
}
