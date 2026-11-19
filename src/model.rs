use serde::{Deserialize, Serialize};
pub const NEW_TAB: &str = "stride://newtab";
pub fn is_internal(url: &str) -> bool {
    url.starts_with("stride://") || url.starts_with("airflight://")
}
pub fn canonical_internal(url: &str) -> String {
    if let Some(route) = url.strip_prefix("airflight://") {
        format!("stride://{route}")
    } else {
        url.into()
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Tab {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub pinned: bool,
    pub space: u64,
    pub group: Option<u64>,
    pub loading: bool,
    pub keep_awake: bool,
    #[serde(default)]
    pub favicon: Option<String>,
}
impl Default for Tab {
    fn default() -> Self {
        Self {
            id: 0,
            url: NEW_TAB.into(),
            title: "New tab".into(),
            pinned: false,
            space: 1,
            group: None,
            loading: false,
            keep_awake: false,
            favicon: None,
        }
    }
}
impl Tab {
    pub fn internal(&self) -> bool {
        is_internal(&self.url)
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Space {
    pub id: u64,
    pub name: String,
    pub color: String,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Group {
    pub id: u64,
    pub space: u64,
    pub name: String,
    pub color: String,
    pub collapsed: bool,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Preferences {
    pub layout: String,
    pub sidebar_collapsed: bool,
    pub sidebar_open: bool,
    pub sidebar_keep_expanded: bool,
    pub accent: String,
    pub search_engine: String,
    pub suggestions: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            layout: "horizontal".into(),
            sidebar_collapsed: false,
            sidebar_open: false,
            sidebar_keep_expanded: false,
            accent: "#4c6ef5".into(),
            search_engine: "google".into(),
            suggestions: false,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<Tab>,
    pub active: u64,
    pub space: u64,
    pub closed: Vec<Tab>,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            tabs: vec![],
            active: 0,
            space: 1,
            closed: vec![],
        }
    }
}
pub struct Browser {
    pub session: Session,
    pub split: Option<u64>,
    split_left: Option<u64>,
    next: u64,
    // Side panels share the existing page lifecycle without becoming user tabs.
    // This association is deliberately absent from persisted Session data.
    auxiliary: std::collections::HashMap<u64,u64>,
}
impl Browser {
    pub fn user_tabs(&self)->impl DoubleEndedIterator<Item=&Tab> {
        self.session.tabs.iter().filter(|tab|!self.auxiliary.contains_key(&tab.id))
    }
    pub fn is_auxiliary(&self,id:u64)->bool{self.auxiliary.contains_key(&id)}
    pub fn detach_auxiliary(&mut self,id:u64){self.auxiliary.remove(&id);}
    pub fn attach_auxiliary(&mut self,id:u64,owner:u64)->bool{
        if id==owner||self.is_auxiliary(owner){return false;}
        let Some(space)=self.tab(owner).map(|tab|tab.space)else{return false;};
        let Some(tab)=self.tab_mut(id)else{return false;};tab.space=space;tab.pinned=false;tab.group=None;
        self.auxiliary.insert(id,owner);if self.session.active==id{self.activate(owner);}true
    }
    pub fn snapshot(&self)->Session{
        let mut saved=self.session.clone();saved.tabs.retain(|tab|!self.is_auxiliary(tab.id));
        saved.active=self.auxiliary.get(&saved.active).copied().unwrap_or(saved.active);saved
    }
    pub fn shortcut_tab(&mut self, position: usize) {
        let tabs: Vec<_> = self
            .session
            .tabs
            .iter()
            .filter(|t| t.space == self.session.space&&!self.is_auxiliary(t.id))
            .collect();
        let ordered: Vec<_> = tabs
            .iter()
            .filter(|t| t.pinned)
            .chain(tabs.iter().filter(|t| !t.pinned))
            .map(|t| t.id)
            .collect();
        if let Some(id) = if position == 9 {
            ordered.last()
        } else {
            position.checked_sub(1).and_then(|i| ordered.get(i))
        } {
            self.activate(*id);
        }
    }
    pub fn new(mut session: Session, spaces: &[Space]) -> Self {
        for tab in session.tabs.iter_mut().chain(&mut session.closed) {
            tab.url = canonical_internal(&tab.url);
            if tab.internal() {
                tab.title = crate::internal_title(&tab.url);
            }
        }
        let first = spaces.first().map(|s| s.id).unwrap_or(1);
        if !spaces.iter().any(|s| s.id == session.space) {
            session.space = first;
        }
        let mut used = std::collections::HashSet::new();
        let mut next = session
            .tabs
            .iter()
            .chain(&session.closed)
            .map(|t| t.id)
            .max()
            .unwrap_or(0)
            + 1;
        for tab in &mut session.tabs {
            if tab.id == 0 || !used.insert(tab.id) {
                tab.id = next;
                used.insert(next);
                next += 1;
            }
            if !spaces.iter().any(|s| s.id == tab.space) {
                tab.space = first;
            }
            tab.loading = false;
        }
        let mut browser = Self {
            session,
            split: None,
            split_left: None,
            next,
            auxiliary: Default::default(),
        };
        if browser.session.tabs.is_empty() {
            browser.add(NEW_TAB.to_string());
        }
        if !browser
            .session
            .tabs
            .iter()
            .any(|t| t.id == browser.session.active && t.space == browser.session.space)
        {
            browser.session.active = browser
                .session
                .tabs
                .iter()
                .find(|t| t.space == browser.session.space)
                .map(|t| t.id)
                .unwrap_or_else(|| browser.add(NEW_TAB.into()));
        }
        browser
    }
    pub fn tab(&self, id: u64) -> Option<&Tab> {
        self.session.tabs.iter().find(|t| t.id == id)
    }
    pub fn tab_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.session.tabs.iter_mut().find(|t| t.id == id)
    }
    pub fn add(&mut self, url: String) -> u64 {
        let id = self.next;
        self.next += 1;
        self.session.tabs.push(Tab {
            id,
            url,
            space: self.session.space,
            ..Tab::default()
        });
        self.session.active = id;
        self.split = None;
        id
    }
    pub fn activate(&mut self, id: u64) {
        let id=self.auxiliary.get(&id).copied().unwrap_or(id);
        if let Some(tab) = self.tab(id) {
            let space = tab.space;
            if self.split == Some(id) {
                self.split = Some(self.session.active);
            } else if self.session.active != id {
                self.split = None;
            }
            self.session.active = id;
            self.session.space = space;
        }
    }
    pub fn close(&mut self, id: u64) {
        let children=self.auxiliary.iter().filter_map(|(child,owner)|(*owner==id).then_some(*child)).collect::<Vec<_>>();
        for child in children{self.close(child);}
        let auxiliary_owner=self.auxiliary.remove(&id);
        if let Some(index) = self.session.tabs.iter().position(|t| t.id == id) {
            let mut closed = self.session.tabs.remove(index);
            closed.loading = false;
            if auxiliary_owner.is_none(){self.session.closed.insert(0, closed);self.session.closed.truncate(30);}
            if self.split == Some(id) {
                self.split = None;
            }
            if self.session.active == id {
                self.split = None;
                self.session.active = self
                    .session
                    .tabs
                    .iter()
                    .rev()
                    .find(|t| t.space == self.session.space&&!self.is_auxiliary(t.id))
                    .map(|t| t.id)
                    .unwrap_or(0);
                if self.session.active == 0 {
                    self.add(NEW_TAB.into());
                }
            }
        }
    }
    pub fn reopen(&mut self) -> Option<u64> {
        let id = self.session.closed.first()?.id;
        self.restore_closed(id)
    }
    pub fn restore_closed(&mut self, closed_id: u64) -> Option<u64> {
        let index = self.session.closed.iter().position(|t| t.id == closed_id)?;
        let mut tab = self.session.closed.remove(index);
        tab.id = self.next;
        self.next += 1;
        let id = tab.id;
        self.session.tabs.push(tab);
        self.activate(id);
        Some(id)
    }
    pub fn switch_space(&mut self, id: u64) {
        self.session.space = id;
        self.split = None;
        self.session.active = self
            .session
            .tabs
            .iter()
            .find(|t| t.space == id&&!self.is_auxiliary(t.id))
            .map(|t| t.id)
            .unwrap_or(0);
        if self.session.active == 0 {
            self.add(NEW_TAB.into());
        }
    }
    pub fn reorder(&mut self, id: u64, before: u64) {
        if id == before||self.is_auxiliary(id)||self.is_auxiliary(before) {
            return;
        }
        let Some(source) = self.tab(id).cloned() else {
            return;
        };
        let Some(target) = self.tab(before).cloned() else {
            return;
        };
        if source.space != target.space || source.pinned != target.pinned {
            return;
        }
        let from = self.session.tabs.iter().position(|t| t.id == id).unwrap();
        let mut tab = self.session.tabs.remove(from);
        tab.group = target.group;
        let index = self
            .session
            .tabs
            .iter()
            .position(|t| t.id == before)
            .unwrap();
        self.session.tabs.insert(index, tab);
    }
    pub fn set_split(&mut self, other: u64) -> bool {
        if self.is_auxiliary(other){return false;}
        let a = self.tab(self.session.active);
        let b = self.tab(other);
        if a.is_some_and(|t| !t.internal())
            && b.is_some_and(|t| !t.internal() && t.space == self.session.space)
            && other != self.session.active
        {
            self.split = Some(other);
            self.split_left = Some(self.session.active);
            true
        } else {
            false
        }
    }
    pub fn visible_pages(&self) -> Vec<u64> {
        let panes = if self.split.is_some() && self.split_left == self.split {
            [self.split, Some(self.session.active)]
        } else {
            [Some(self.session.active), self.split]
        };
        panes
            .into_iter()
            .flatten()
            .filter(|id| self.tab(*id).is_some_and(|t| !t.internal()))
            .collect()
    }
}
pub fn valid_color(color: &str) -> bool {
    color.len() == 7 && color.starts_with('#') && color[1..].bytes().all(|c| c.is_ascii_hexdigit())
}
pub fn address(input: &str, engine: &str) -> Result<String, String> {
    let text = input.trim();
    if text.is_empty() {
        return Err("Enter a website or search term.".into());
    }
    if is_internal(text) {
        return Ok(canonical_internal(text));
    }
    if text == "about:blank" {
        return Ok(text.into());
    }
    let local =
        text.starts_with("localhost") || text.starts_with("127.0.0.1") || text.starts_with("[::1]");
    let candidate = if text.contains("://") {
        Some(text.to_owned())
    } else if !text.contains(char::is_whitespace) && (text.contains('.') || local) {
        Some(format!("{}://{text}", if local { "http" } else { "https" }))
    } else {
        None
    };
    if let Some(candidate) = candidate {
        let url = url::Url::parse(&candidate).map_err(|e| e.to_string())?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err("This address scheme is not supported.".into());
        }
        return Ok(url.to_string());
    }
    Ok(search(text,engine))
}
pub fn search(text:&str,engine:&str)->String{
    let base = match engine {
        "bing" => "https://www.bing.com/search?q=",
        "duckduckgo" => "https://duckduckgo.com/?q=",
        _ => "https://www.google.com/search?q=",
    };
    format!(
        "{base}{}",
        url::form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>()
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sidecar_pages_are_not_user_tabs_or_restored_sessions(){
        let mut b=browser();let owner=b.session.active;let other=b.add("https://other.test/".into());let result=b.add("https://provider.test/".into());
        assert!(b.attach_auxiliary(result,owner));assert_eq!(b.user_tabs().map(|t|t.id).collect::<Vec<_>>(),vec![owner,other]);
        b.activate(result);assert_eq!(b.session.active,owner);b.shortcut_tab(9);assert_eq!(b.session.active,other);
        let saved=b.snapshot();assert!(!saved.tabs.iter().any(|t|t.id==result));let restored=Browser::new(saved,&[Space{id:1,name:"Synthetic".into(),color:"#123456".into()}]);assert_eq!(restored.user_tabs().count(),2);
        b.close(owner);assert!(b.tab(result).is_none());assert_eq!(b.session.closed.len(),1);assert_eq!(b.session.closed[0].id,owner);assert_eq!(b.session.active,other);
    }
    #[test]
    fn closing_a_sidecar_preserves_its_owner_and_recently_closed_tabs(){
        let mut b=browser();let owner=b.session.active;let result=b.add("https://provider.test/".into());assert!(b.attach_auxiliary(result,owner));
        b.close(result);assert!(b.tab(owner).is_some());assert_eq!(b.session.active,owner);assert!(b.session.closed.is_empty());assert_eq!(b.user_tabs().count(),1);
    }
    fn browser() -> Browser {
        Browser::new(
            Session::default(),
            &[
                Space {
                    id: 1,
                    name: "Personal".into(),
                    color: "#123456".into(),
                },
                Space {
                    id: 2,
                    name: "Work".into(),
                    color: "#123456".into(),
                },
            ],
        )
    }
    #[test]
    fn closing_active_restores_neighbour_and_reopen_preserves_metadata() {
        let mut b = browser();
        let a = b.session.active;
        let c = b.add("https://example.com".into());
        b.tab_mut(c).unwrap().pinned = true;
        b.close(c);
        assert_eq!(b.session.active, a);
        let id = b.reopen().unwrap();
        assert!(b.tab(id).unwrap().pinned);
        assert_ne!(id, c);
    }
    #[test]
    fn reorder_cannot_cross_pinned_or_space_boundary() {
        let mut b = browser();
        let a = b.session.active;
        let c = b.add(NEW_TAB.into());
        b.tab_mut(a).unwrap().pinned = true;
        b.reorder(c, a);
        assert_eq!(b.session.tabs[0].id, a);
        b.tab_mut(a).unwrap().pinned = false;
        b.reorder(c, a);
        assert_eq!(b.session.tabs[0].id, c);
    }
    #[test]
    fn spaces_and_split_keep_visible_set_consistent() {
        let mut b = browser();
        let a = b.add("https://a.example".into());
        let c = b.add("https://b.example".into());
        assert!(b.set_split(a));
        assert_eq!(b.visible_pages(), vec![c, a]);
        b.activate(a);
        assert_eq!(
            b.visible_pages(),
            vec![c, a],
            "Focusing the right pane must not swap the panes"
        );
        b.switch_space(2);
        assert!(b.visible_pages().is_empty());
        assert!(b.tab(b.session.active).unwrap().internal());
    }
    #[test]
    fn reopening_returns_to_original_space_and_group() {
        let mut b = browser();
        let id = b.session.active;
        b.tab_mut(id).unwrap().group = Some(7);
        b.close(id);
        b.switch_space(2);
        let restored = b.reopen().unwrap();
        assert_eq!(b.session.space, 1);
        assert_eq!(b.tab(restored).unwrap().group, Some(7));
    }
    #[test]
    fn restores_the_requested_recently_closed_tab() {
        let mut b = browser();
        let a = b.add("https://a.example".into());
        b.close(a);
        let c = b.add("https://b.example".into());
        b.close(c);
        let restored = b.restore_closed(a).unwrap();
        assert_eq!(b.tab(restored).unwrap().url, "https://a.example");
        assert_eq!(b.session.closed[0].id, c);
    }
    #[test]
    fn search_encoding_and_schemes() {
        for (engine, host) in [
            ("google", "www.google.com"),
            ("bing", "www.bing.com"),
            ("duckduckgo", "duckduckgo.com"),
        ] {
            let search = url::Url::parse(&address("stride & search", engine).unwrap()).unwrap();
            assert_eq!(search.host_str(), Some(host));
            assert!(
                search
                    .query_pairs()
                    .any(|(k, v)| k == "q" && v == "stride & search")
            );
        }
        assert_eq!(
            address("airflight://history", "bing").unwrap(),
            "stride://history"
        );
        assert_eq!(
            address("stride://settings", "bing").unwrap(),
            "stride://settings"
        );
        assert_eq!(
            address("localhost:3000", "google").unwrap(),
            "http://localhost:3000/"
        );
        assert!(address("a & b # c", "duckduckgo").unwrap().contains("%26"));
        assert!(address("file://C:/secret", "google").is_err());
        assert!(valid_color("#3f7aef"));
        assert!(!valid_color("red;display:none"));
    }
    #[test]
    fn numbered_tabs_follow_pins_and_current_space() {
        let mut b = browser();
        let a = b.add("https://a.test".into());
        let pinned = b.add("https://p.test".into());
        b.tab_mut(pinned).unwrap().pinned = true;
        let other = b.add("https://other.test".into());
        b.tab_mut(other).unwrap().space = 99;
        b.shortcut_tab(1);
        assert_eq!(b.session.active, pinned);
        b.shortcut_tab(9);
        assert_eq!(b.session.active, a);
        b.shortcut_tab(8);
        assert_eq!(b.session.active, a);
    }
    #[test]
    fn restore_repairs_duplicate_ids_and_orphaned_spaces() {
        let mut s = Session::default();
        s.tabs = vec![
            Tab {
                id: 1,
                space: 99,
                ..Tab::default()
            },
            Tab {
                id: 1,
                ..Tab::default()
            },
        ];
        let b = Browser::new(
            s,
            &[Space {
                id: 1,
                name: "A".into(),
                color: "#123456".into(),
            }],
        );
        assert_ne!(b.session.tabs[0].id, b.session.tabs[1].id);
        assert!(b.session.tabs.iter().all(|t| t.space == 1));
    }
}
