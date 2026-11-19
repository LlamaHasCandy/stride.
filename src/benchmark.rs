//! Explicit synthetic-profile benchmark telemetry; disabled in ordinary browsing.
use std::{path::PathBuf,time::{Duration,Instant},collections::{HashSet,BTreeMap}};use serde_json::json;
pub struct Session{root:PathBuf,started:Instant,last:Instant,ready_ms:Option<u128>,visited:HashSet<u64>,navigation:BTreeMap<u64,(bool,i32)>}
impl Session{
    pub fn start()->Result<Option<Self>,String>{
        if !std::env::args().any(|arg|arg=="--benchmark-run"){return Ok(None);}
        let root=PathBuf::from(std::env::var_os("STRIDE_PROFILE_DIR").ok_or("Benchmarks require an isolated STRIDE_PROFILE_DIR.")?);
        let token=std::env::var("STRIDE_BENCHMARK_TOKEN").map_err(|_|"Benchmark ownership token is missing.")?;
        crate::profiles::no_link(&root)?;crate::profiles::no_link(&root.join(".stride-benchmark"))?;
        if !crate::profiles::valid_id(&token)||std::fs::read_to_string(root.join(".stride-benchmark")).ok().as_deref()!=Some(&token){return Err("Benchmark profile ownership could not be verified.".into());}
        let now=Instant::now();Ok(Some(Self{root,started:now,last:now-Duration::from_secs(10),ready_ms:None,visited:HashSet::new(),navigation:BTreeMap::new()}))
    }
    pub fn navigation(&mut self,id:u64,ok:bool,status:i32){self.navigation.insert(id,(ok,status));}
    pub fn failure(&self,error:&str){let _=crate::profiles::atomic_write(&self.root.join("benchmark.json"),json!({"ready":false,"error":error,"elapsedMs":self.started.elapsed().as_millis()}).to_string().as_bytes());}
    pub fn tick(&mut self,ready:bool,ids:&[u64],current:u64,resources:&crate::resources::Report,views:usize,sleeping:usize)->Option<u64>{
        if !ready{return None;}if self.ready_ms.is_none(){self.ready_ms=Some(self.started.elapsed().as_millis());}
        if self.last.elapsed()<Duration::from_secs(3){return None;}self.last=Instant::now();self.visited.insert(current);
        let next=ids.iter().find(|id|!self.visited.contains(id)).copied();
        let _=crate::profiles::atomic_write(&self.root.join("benchmark.json"),json!({"ready":true,"startupToShellMs":self.ready_ms,"warmupComplete":next.is_none(),"visitedTabs":self.visited.len(),"requestedTabs":ids.len(),"nativeViews":views,"sleepingTabs":sleeping,"navigation":self.navigation,"resources":resources,"elapsedMs":self.started.elapsed().as_millis()}).to_string().as_bytes());next
    }
}
