//! Measured working sets of this host and the WebView2 process collection, where accessible.
use serde::Serialize;
use std::{collections::HashSet, ffi::c_void};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::core::Interface;
#[repr(C)]
#[derive(Default)]
struct Counters {
    cb: u32,
    faults: u32,
    peak: usize,
    working: usize,
    quota_peak_paged: usize,
    quota_paged: usize,
    quota_peak_nonpaged: usize,
    quota_nonpaged: usize,
    pagefile: usize,
    peak_pagefile: usize,
    private: usize,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn OpenProcess(access: u32, inherit: i32, id: u32) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn K32GetProcessMemoryInfo(handle: *mut c_void, counters: *mut Counters, size: u32) -> i32;
}
#[derive(Default, Serialize)]
pub struct Report {
    pub host_working_bytes: Option<u64>,
    pub engine_working_bytes: Option<u64>,
    pub engine_private_bytes: Option<u64>,
    pub engine_processes: usize,
    pub measured_processes: usize,
    pub partial: bool,
}
fn memory(handle: *mut c_void) -> Option<(u64, u64)> {
    let mut c = Counters {
        cb: std::mem::size_of::<Counters>() as u32,
        ..Default::default()
    };
    if unsafe { K32GetProcessMemoryInfo(handle, &mut c, std::mem::size_of::<Counters>() as u32) }
        == 0
    {
        None
    } else {
        Some((c.working as u64, c.private as u64))
    }
}
pub fn measure(environments: Vec<ICoreWebView2Environment>) -> Report {
    let mut report = Report {
        host_working_bytes: memory(unsafe { GetCurrentProcess() }).map(|m| m.0),
        ..Default::default()
    };
    let mut ids = HashSet::new();
    for environment in environments {
        unsafe {
            if let Ok(e) = environment.cast::<ICoreWebView2Environment8>() {
                if let Ok(infos) = e.GetProcessInfos() {
                    let mut count = 0;
                    if infos.Count(&mut count).is_ok() {
                        for i in 0..count {
                            if let Ok(info) = infos.GetValueAtIndex(i) {
                                let mut id = 0;
                                if info.ProcessId(&mut id).is_ok() {
                                    if id > 0 {
                                        ids.insert(id as u32);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    report.engine_processes = ids.len();
    let mut working = 0;
    let mut private = 0;
    for id in ids {
        let process = unsafe { OpenProcess(0x0410, 0, id) };
        if process.is_null() {
            continue;
        }
        let measured = memory(process);
        unsafe {
            CloseHandle(process);
        }
        if let Some((w, p)) = measured {
            working += w;
            private += p;
            report.measured_processes += 1;
        }
    }
    if report.measured_processes > 0 {
        report.engine_working_bytes = Some(working);
        report.engine_private_bytes = Some(private);
    }
    report.partial = report.measured_processes < report.engine_processes;
    report
}
#[cfg(test)]
mod tests {
    #[test]
    fn reports_actual_host_memory() {
        let report = super::measure(vec![]);
        assert!(report.host_working_bytes.unwrap() > 0);
        assert!(report.engine_working_bytes.is_none());
        assert_eq!(report.measured_processes, 0);
    }
}
