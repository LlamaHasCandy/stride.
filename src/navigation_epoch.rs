//! Discard navigation callbacks from documents superseded by a newer host request.
use std::collections::HashMap;
#[derive(Default)]pub struct Tracker{epoch:u64,bound:u64,ready:bool,pending:HashMap<u64,u64>}
impl Tracker{
 pub fn seeded(seed:u64)->Self{Self{epoch:seed.max(1),..Default::default()}}
 pub fn current(&self)->u64{self.epoch}
 pub fn document(&self)->u64{self.bound}
 pub fn ready(&self)->bool{self.ready&&self.bound==self.epoch}
 pub fn invalidate(&mut self){self.epoch=self.epoch.wrapping_add(1).max(1);self.ready=false;}
 pub fn starting(&mut self,id:u64){if let Some(epoch)=self.pending.get(&id){if *epoch==self.epoch{self.ready=false;}return;}self.invalidate();self.bound=self.epoch;if self.pending.len()>32{self.pending.clear();}self.pending.insert(id,self.epoch);}
 pub fn interactive(&mut self,id:u64)->bool{if self.bound==self.epoch&&self.pending.get(&id)==Some(&self.epoch){self.ready=true;true}else{false}}
 pub fn completed(&mut self,id:u64,ok:bool)->Option<u64>{let epoch=self.pending.remove(&id)?;if epoch!=self.epoch{return None;}self.ready=ok;Some(epoch)}
 pub fn accepts(&self,epoch:u64)->bool{epoch!=0&&epoch==self.epoch}
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn current_main_document_can_be_captured_before_slow_resources_finish(){let mut tracker=Tracker::default();tracker.starting(1);tracker.starting(2);assert!(!tracker.interactive(1));assert!(!tracker.ready());assert!(tracker.interactive(2));assert!(tracker.ready());tracker.invalidate();assert!(!tracker.interactive(2));assert!(!tracker.ready());}
 #[test]fn cancelled_old_navigation_cannot_fail_a_new_request(){let mut tracker=Tracker::default();tracker.starting(1);let old=tracker.current();tracker.invalidate();assert!(!tracker.accepts(old));assert!(!tracker.ready());tracker.starting(2);assert!(tracker.completed(1,false).is_none());assert!(!tracker.ready());let current=tracker.current();assert_eq!(tracker.completed(2,true),Some(current));assert!(tracker.ready());}
 #[test]fn redirects_keep_the_document_epoch_and_unknown_completions_do_nothing(){let mut tracker=Tracker::default();tracker.starting(7);let epoch=tracker.current();tracker.starting(7);assert_eq!(epoch,tracker.document());assert!(tracker.completed(4,true).is_none());assert!(!tracker.ready());assert_eq!(tracker.completed(7,true),Some(epoch));assert!(tracker.ready());}
}

/// Navigation IDs bind completion callbacks to the document that actually started.
/// An explicit host navigation may invalidate an old document before its callbacks drain.
#[cfg(windows)]
pub fn observe(
    view:&wry::WebView,
    tracker:std::rc::Rc<std::cell::RefCell<crate::navigation_epoch::Tracker>>,
    done:impl Fn(u64,bool,i32)+'static,
)->Result<(),String>{
    use webview2_com::{Microsoft::Web::WebView2::Win32::*,NavigationStartingEventHandler,NavigationCompletedEventHandler,DOMContentLoadedEventHandler};
    use wry::WebViewExtWindows;use windows::core::{BOOL,Interface};
    let core=view.webview();let start=tracker.clone();let mut token=0;
    unsafe{core.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move|_,args|{if let Some(args)=args{let mut cancelled=BOOL::default();args.Cancel(&mut cancelled)?;if !cancelled.as_bool(){let mut id=0;args.NavigationId(&mut id)?;start.borrow_mut().starting(id);}}Ok(())})),&mut token)}.map_err(|e|e.to_string())?;
    let document=tracker.clone();unsafe{core.cast::<ICoreWebView2_2>().map_err(|e|e.to_string())?.add_DOMContentLoaded(&DOMContentLoadedEventHandler::create(Box::new(move|_,args|{if let Some(args)=args{let mut id=0;args.NavigationId(&mut id)?;document.borrow_mut().interactive(id);}Ok(())})),&mut token)}.map_err(|e|e.to_string())?;
    unsafe{core.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move|_,args|{if let Some(args)=args{let mut id=0;let mut ok=BOOL::default();let mut status=COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;args.NavigationId(&mut id)?;args.IsSuccess(&mut ok)?;args.WebErrorStatus(&mut status)?;let epoch=tracker.borrow_mut().completed(id,ok.as_bool());if let Some(epoch)=epoch{done(epoch,ok.as_bool(),status.0);}}Ok(())})),&mut token)}.map_err(|e|e.to_string())?;
    Ok(())
}
