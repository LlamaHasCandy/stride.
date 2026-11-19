//! Exact-origin policy and short-lived, Rust-owned credential requests. No shell password state.
use serde::{Serialize,Deserialize};
#[derive(Clone,Serialize,Deserialize)]#[serde(default)]pub struct Preferences{pub enabled:bool,pub offer_save:bool,pub offer_fill:bool,pub never:Vec<String>}
impl Default for Preferences{fn default()->Self{Self{enabled:false,offer_save:true,offer_fill:true,never:Vec::new()}}}
pub fn origin(text:&str)->Option<String>{let url=url::Url::parse(text).ok()?;(url.scheme()=="https"&&url.host_str().is_some()&&url.username().is_empty()&&url.password().is_none()).then(||url.origin().ascii_serialization())}
pub fn matches(saved:&str,current:&str)->bool{origin(saved).is_some_and(|saved|origin(current).as_ref()==Some(&saved))}
#[derive(Clone)]pub struct Request{pub tab:u64,pub epoch:String,pub form:String,pub origin:String,pub token:String}
#[derive(Deserialize)]#[serde(deny_unknown_fields)]pub struct Notice{pub kind:String,pub origin:String,pub form:String,#[serde(default)]pub username:String,#[serde(default)]pub password:crate::crypto::Secret}
pub struct Candidate{pub request:Request,pub username:String,pub password:crate::crypto::Secret,pub expires:std::time::Instant,pub checked:Option<String>}
pub fn manager_route(text:&str)->Option<&'static str>{let url=url::Url::parse(text).ok()?;if matches!(url.scheme(),"edge"|"chrome")&&url.host_str()==Some("settings")&&matches!(url.path(),"/autofill/passwords"|"/passwords"|"/password-manager"){Some("stride://passwords")}else{None}}
#[cfg(test)]mod tests{use super::*;#[test]fn exact_origin_policy_rejects_insecure_lookalike_and_cross_port_destinations(){assert!(matches("https://example.test/login","https://example.test/other"));for value in["http://example.test/","https://example.test.evil.test/","https://evil-example.test/","https://example.test:444/","https://user:synthetic@example.test/","file:///example.test"]{assert!(!matches("https://example.test",value));}assert!(!Preferences::default().enabled);}
#[test]fn unsupported_runtime_password_settings_map_only_to_stride_vault(){assert_eq!(manager_route("edge://settings/autofill/passwords"),Some("stride://passwords"));assert_eq!(manager_route("chrome://settings/passwords"),Some("stride://passwords"));assert!(manager_route("https://settings/autofill/passwords").is_none());assert!(manager_route("edge://settings/unrelated").is_none());}}
