//! Host-rendered menu backed by Chromium command IDs and native hit-test data.
use serde_json::{json,Value};
use std::{cell::{Cell,RefCell},collections::HashSet,rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*,ContextMenuRequestedEventHandler,take_pwstr};
use windows::core::{BOOL,Interface,PWSTR};
use wry::WebViewExtWindows;
struct Pending{args:ICoreWebView2ContextMenuRequestedEventArgs,deferral:ICoreWebView2Deferral,request:u64,allowed:HashSet<i32>}
impl Drop for Pending{fn drop(&mut self){let _=unsafe{self.deferral.Complete()};}}
#[derive(Clone,Default)]pub struct Menus{pending:Rc<RefCell<Option<Pending>>>,next:Rc<Cell<u64>>}
impl Menus{
    pub fn cancel(&self){let pending=self.pending.borrow_mut().take();drop(pending);}
    pub fn execute(&self,request:u64,command:i32)->Result<(),String>{
        let mut pending=self.pending.borrow_mut();
        let entry=pending.as_ref().ok_or("This context menu has closed.")?;
        if entry.request!=request||!entry.allowed.contains(&command){return Err("This context command is no longer available.".into());}
        unsafe{entry.args.SetSelectedCommandId(command)}.map_err(|_|"The website command could not be selected.")?;let selected=pending.take();drop(pending);drop(selected);Ok(())
    }
    pub fn attach(&self,view:&wry::WebView,show:impl Fn(Value)+'static)->Result<(),String>{
        let core=view.webview().cast::<ICoreWebView2_11>().map_err(|_|"Update WebView2 to use Stride context menus.")?;
        let menus=self.clone();let mut token=0;
        unsafe{core.add_ContextMenuRequested(&ContextMenuRequestedEventHandler::create(Box::new(move|_,args|{
            let Some(args)=args else{return Ok(())};menus.cancel();args.SetHandled(true)?;
            let target=args.ContextMenuTarget()?;let mut location=windows::Win32::Foundation::POINT::default();args.Location(&mut location)?;
            let mut allowed=HashSet::new();let items=collect(&args.MenuItems()?,&mut allowed,0)?;
            let mut page=PWSTR::null();target.PageUri(&mut page)?;let page=take_pwstr(page);
            let mut editable=BOOL::default();target.IsEditable(&mut editable)?;
            let mut selected=PWSTR::null();let _=target.SelectionText(&mut selected);let selection=take_pwstr(selected).chars().take(1000).collect::<String>();
            let mut link=PWSTR::null();let _=target.LinkUri(&mut link);let link=safe_url(&take_pwstr(link));
            let mut image=PWSTR::null();let _=target.SourceUri(&mut image);let image=safe_url(&take_pwstr(image));
            let request=menus.next.get()+1;menus.next.set(request);
            let deferral=args.GetDeferral()?;*menus.pending.borrow_mut()=Some(Pending{args,deferral,request,allowed});
            show(json!({"request":request,"x":location.x,"y":location.y,"page":page,"items":items,"editable":editable.as_bool(),"selection":if editable.as_bool(){String::new()}else{selection},"link":link,"image":image}));Ok(())
        })),&mut token)}.map_err(|e|e.to_string())
    }
}
fn safe_url(value:&str)->String{url::Url::parse(value).ok().filter(|u|matches!(u.scheme(),"http"|"https")&&u.username().is_empty()&&u.password().is_none()).filter(|u|u.as_str().len()<=4096).map(|u|u.to_string()).unwrap_or_default()}
/// Keep native edit, download, media and page commands; omit provider/Edge promotions.
fn accepted(name:&str,label:&str)->bool{
    let command=name.to_ascii_lowercase();let label=label.to_ascii_lowercase();
    !command.contains("edge")&&!command.contains("copilot")&&!command.contains("search")&&!command.contains("translate")&&!command.contains("readaloud")&&!label.split(|c:char|!c.is_ascii_alphabetic()).any(|word|matches!(word,"edge"|"bing"|"copilot"))
}
unsafe fn collect(collection:&ICoreWebView2ContextMenuItemCollection,allowed:&mut HashSet<i32>,depth:usize)->windows::core::Result<Vec<Value>>{
    let mut count=0;unsafe{collection.Count(&mut count)?};let mut out=Vec::new();if depth>4{return Ok(out);}
    for index in 0..count.min(80){unsafe{
        let item=collection.GetValueAtIndex(index)?;let mut kind=COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default();item.Kind(&mut kind)?;
        if kind==COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR{out.push(json!({"separator":true}));continue;}
        let mut raw=PWSTR::null();item.Name(&mut raw)?;let name=take_pwstr(raw);item.Label(&mut raw)?;let label=take_pwstr(raw).replace('&',"");
        if !accepted(&name,&label){continue;}
        if name.to_ascii_lowercase().contains("inspect"){out.push(json!({"label":"Inspect page","action":"inspect","enabled":true,"shortcut":"Ctrl+Shift+I"}));continue;}
        let mut shortcut=PWSTR::null();item.ShortcutKeyDescription(&mut shortcut)?;let shortcut=take_pwstr(shortcut);
        let mut enabled=BOOL::default();let mut checked=BOOL::default();item.IsEnabled(&mut enabled)?;item.IsChecked(&mut checked)?;
        if kind==COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU{let children=collect(&item.Children()?,allowed,depth+1)?;if !children.is_empty(){out.push(json!({"label":label,"name":name,"children":children}));}continue;}
        let mut command=0;item.CommandId(&mut command)?;
        // Normal profile windows currently have one owner; don't misroute window commands into tabs.
        let enabled=enabled.as_bool()&&!name.to_ascii_lowercase().contains("newwindow")&&!name.to_ascii_lowercase().contains("inprivate");
        if enabled{allowed.insert(command);}
        out.push(json!({"label":label,"name":name,"command":command,"enabled":enabled,"checked":checked.as_bool(),"shortcut":shortcut}));
    }}Ok(out)
}
#[cfg(test)]mod tests{use super::*;#[test]fn engine_commands_are_available_without_provider_promotions(){for name in ["copyImage","saveImageAs","saveAs","print","copy","paste","inspect","viewPageSource"]{assert!(accepted(name,name));}assert!(!accepted("searchWeb","Search Bing"));assert!(!accepted("edge","Open in Microsoft Edge"));assert_eq!(safe_url("javascript:alert(1)"),"");assert_eq!(safe_url("https://user:secret@synthetic.test/"),"");}}
