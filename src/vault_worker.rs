//! A bounded worker keeps database and cryptography off the browser UI thread.
use crate::{
    crypto::Secret,
    profile::Credential,
    vault::{Record, Summary, Vault},
};
use std::{
    path::PathBuf,
    sync::{mpsc::{self, SyncSender},Arc,atomic::{AtomicBool,Ordering}},
    thread::JoinHandle,
    time::{Duration, Instant},
};
pub enum Job {
    Open,
    Save(i64, Record, Option<String>),
    Delete(i64),
    Notes(i64,u64),
    Accounts(crate::credentials::Request),
    Fill(crate::credentials::Request,i64),
    CaptureSave(String,String,Secret),
    Reveal(i64, u64),
    Copy(i64),
    Generate(u64, usize),
    Backup,
    Restore(String),
    ImportCsv(PathBuf),
    CommitCsv(String),
    CancelCsv(String),
    ApplyCsv(crate::password_csv::Parsed),
}
pub enum Reply {
    Ready {
        rows: Vec<Summary>,
        migrated: bool,
        message: String,
    },
    Error(String),
    Locked(String),
    Reveal(i64, u64, Secret),
    Generated(u64, Secret),
    Notes(i64,u64,Secret),
    Accounts(crate::credentials::Request,Vec<Summary>),
    Fill(crate::credentials::Request,String,Secret),
    Copied,
    Backup(PathBuf),
    CsvPreview(serde_json::Value),
    CsvCancelled,
    CsvError(String),
    CsvImported{rows:Vec<Summary>,added:usize,duplicates:usize,skipped:usize},
}
pub struct Worker {
    send: Option<SyncSender<Job>>,
    thread: Option<JoinHandle<()>>,
    cancel:Arc<AtomicBool>,
    import_cancel:Arc<AtomicBool>,
}
impl Worker {
    pub fn new(
        root: PathBuf,
        mut legacy: Vec<Credential>,
        owner: isize,
        reply: impl Fn(Reply) + Send + 'static,
    ) -> Result<Self, String> {
        let (send, receive) = mpsc::sync_channel(8);
        let cancel=Arc::new(AtomicBool::new(false));let cancelled=cancel.clone();let import_cancel=Arc::new(AtomicBool::new(false));let cancel_import=import_cancel.clone();
        let thread = std::thread::Builder::new()
            .name("stride-vault".into())
            .spawn(move || {
                let mut vault: Option<Vault> = None;
                let mut clipboard: Option<(u32, Instant)> = None;
                let mut pending:Option<crate::password_csv::Pending>=None;
                loop {
                    if cancelled.load(Ordering::Acquire){break;}
                    let import_deadline=pending.as_ref().map(|p|p.expires);let deadline=clipboard.map(|(_,expires)|expires).into_iter().chain(import_deadline).min();
                    let incoming = if let Some(expires) = deadline {
                        receive.recv_timeout(expires.saturating_duration_since(Instant::now()))
                    } else {
                        receive
                            .recv()
                            .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                    };
                    let job = match incoming {
                        Ok(job) => job,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if let Some((sequence, expires)) = clipboard {
                                if Instant::now() >= expires {
                                    crate::clipboard::clear_if_owned(sequence);
                                    clipboard = None
                                }
                            }
                            if pending.as_ref().is_some_and(|p|Instant::now()>=p.expires){pending.take();reply(Reply::CsvCancelled);}
                            continue;
                        }
                        Err(_) => break,
                    };
                    let job=match job{
                        Job::ImportCsv(path)=>{pending.take();let parsed=crate::password_csv::read(&path).and_then(crate::password_csv::Pending::new);if cancel_import.load(Ordering::Acquire){reply(Reply::CsvCancelled);}else{match parsed{Ok(value)=>{reply(Reply::CsvPreview(value.preview()));pending=Some(value);},Err(error)=>reply(Reply::CsvError(error))}}continue;}
                        Job::CancelCsv(token)=>{if pending.as_ref().is_some_and(|p|p.token==token||token.is_empty()){pending.take();reply(Reply::CsvCancelled);}continue;}
                        Job::CommitCsv(token)=>{match pending.take().ok_or_else(||"Choose a CSV and review it before importing.".to_owned()).and_then(|p|p.take(&token)){Ok(parsed)=>Job::ApplyCsv(parsed),Err(error)=>{reply(Reply::CsvError(error));continue;}}}
                        other=>other
                    };
                    if matches!(job,Job::Reveal(..)|Job::Copy(..)|Job::Restore(..)|Job::Fill(..)){
                        if let Err(error)=crate::user_verification::verify(owner,&cancelled){reply(Reply::Error(error));continue;}
                    }
                    if let Job::Generate(token, length) = job {
                        match crate::crypto::generate(length) {
                            Ok(secret) => reply(Reply::Generated(token, secret)),
                            Err(e) => reply(Reply::Error(e)),
                        }
                        continue;
                    }
                    let job = match job {
                    Job::Restore(id) => {
                        vault.take();
                        match Vault::restore_backup(&root, &id).and_then(|recovery| {
                            let v=Vault::open(&root)?;let rows=v.list()?;Ok((v,rows,recovery))
                        }) {
                            Ok((v,rows,recovery))=>{vault=Some(v);reply(Reply::Ready{rows,migrated:false,message:format!("Encrypted backup restored. Current vault preserved at {}.",recovery.file_name().unwrap_or_default().to_string_lossy())});}
                            Err(e)=>reply(Reply::Error(e)),
                        }
                        continue;
                    }
                    other => other,
                    };
                    if vault.is_none() {
                        match Vault::open(&root).and_then(|v| {
                            let migrated = v.migrate(&legacy)?;
                            let rows = v.list()?;
                            Ok((v, migrated, rows))
                        }) {
                            Ok((v, migrated, rows)) => {
                                vault = Some(v);
                                if migrated {
                                    legacy.clear();
                                }
                                reply(Reply::Ready {
                                    rows,
                                    migrated,
                                    message: String::new(),
                                });
                            }
                            Err(e) => {
                                if matches!(job,Job::ApplyCsv(..)){reply(Reply::CsvError(e));}else{reply(Reply::Error(e));}
                                continue;
                            }
                        }
                    }
                    let Some(v) = &vault else { continue };
                    let importing=matches!(job,Job::ApplyCsv(..));
                    let result = (|| -> Result<(), String> {
                        match job {
                            Job::Open => {
                                reply(Reply::Ready {
                                    rows: v.list()?,
                                    migrated: false,
                                    message: String::new(),
                                });
                            }
                            Job::Save(id, record, notes) => {
                                v.save_patch(id, record, notes)?;
                                reply(Reply::Ready {
                                    rows: v.list()?,
                                    migrated: false,
                                    message: "Login saved.".into(),
                                });
                            }
                            Job::Accounts(request)=>{let rows=v.list()?.into_iter().filter(|r|r.site==request.origin).collect();reply(Reply::Accounts(request,rows));}
                            Job::Fill(request,id)=>{let mut record=v.get(id)?;if record.site!=request.origin||!crate::credentials::matches(&record.site,&request.origin){return Err("This login does not belong to the selected website.".into());}reply(Reply::Fill(request,record.username,std::mem::take(&mut record.password)));}
                            Job::CaptureSave(origin,username,password)=>{let username=username.trim().to_owned();let existing=v.list()?.into_iter().find(|r|r.site==origin&&r.username==username);let(id,folder)=existing.map(|r|(r.id,r.folder)).unwrap_or_default();v.save_patch(id,Record{site:origin,username,password,folder,..Default::default()},None)?;reply(Reply::Ready{rows:v.list()?,migrated:false,message:"Sign-in details saved in this profile.".into()});}
                            Job::Notes(id,token)=>reply(Reply::Notes(id,token,Secret(std::mem::take(&mut v.get(id)?.notes)))),
                            Job::Delete(id) => {
                                v.delete(id)?;
                                reply(Reply::Ready {
                                    rows: v.list()?,
                                    migrated: false,
                                    message: "Login deleted.".into(),
                                });
                            }
                            Job::Reveal(id, token) => reply(Reply::Reveal(
                                id,
                                token,
                                std::mem::take(&mut v.get(id)?.password),
                            )),
                            Job::Copy(id) => {
                                let record = v.get(id)?;
                                let sequence = crate::clipboard::copy(&record.password.0, owner)?;
                                clipboard =
                                    Some((sequence, Instant::now() + Duration::from_secs(15)));
                                reply(Reply::Copied);
                            }
                            Job::Backup => reply(Reply::Backup(v.backup()?)),
                            Job::ApplyCsv(parsed)=>{let report=v.import_with_cancel(parsed.records,||cancel_import.load(Ordering::Acquire))?;let _=report.backup;reply(Reply::CsvImported{rows:v.list()?,added:report.added,duplicates:report.duplicates,skipped:parsed.skipped});}
                            Job::Generate(_, _) | Job::Restore(_) | Job::ImportCsv(_) | Job::CancelCsv(_) | Job::CommitCsv(_) => unreachable!(),
                        }
                        Ok(())
                    })();
                    if let Err(e) = result {
                        vault = None;
                        if importing{if cancel_import.load(Ordering::Acquire){reply(Reply::CsvCancelled);}else{reply(Reply::CsvError(e));}}else{reply(Reply::Locked(e));}
                    }
                }
                if let Some((sequence, _)) = clipboard {
                    crate::clipboard::clear_if_owned(sequence);
                }
            })
            .map_err(|_| "Could not start the vault worker.")?;
        Ok(Self {
            send: Some(send),
            thread: Some(thread),
            cancel,import_cancel,
        })
    }
    pub fn cancel_import(&self){self.import_cancel.store(true,Ordering::Release);}
    pub fn submit(&self, job: Job) -> Result<(), String> {
        if matches!(job,Job::ImportCsv(..)){self.import_cancel.store(false,Ordering::Release);}
        self.send
            .as_ref()
            .ok_or("The vault is closing.")?
            .try_send(job)
            .map_err(|_| "The vault is busy. Wait for the current operation and retry.".into())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel.store(true,Ordering::Release);
        self.send.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn missing_window_authentication_blocks_decryption_before_opening_a_database(){
        let root=std::env::current_dir().unwrap().join("build-tools").join(format!("auth-gate-{}",crate::crypto::id().unwrap()));let(tx,rx)=mpsc::channel();
        let worker=Worker::new(root.clone(),Vec::new(),0,move|reply|{let _=tx.send(reply);}).unwrap();
        for job in[Job::Reveal(1,1),Job::Copy(1),Job::Restore("synthetic".into()),Job::Fill(crate::credentials::Request{tab:1,epoch:"synthetic".into(),form:"synthetic".into(),origin:"https://synthetic.test".into(),token:"synthetic".into()},1)]{worker.submit(job).unwrap();assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap(),Reply::Error(_)));}assert!(!root.exists());
    }
    #[test]fn csv_review_and_cancellation_do_not_open_or_create_a_vault(){
        let fixture=std::env::current_dir().unwrap().join("build-tools").join(format!("csv-review-{}",crate::crypto::id().unwrap()));std::fs::create_dir_all(&fixture).unwrap();
        let csv=fixture.join("synthetic.csv");std::fs::write(&csv,b"url,username,password,note\nhttps://synthetic.test,user,synthetic-only,private-note\n").unwrap();let root=fixture.join("profile");let(tx,rx)=mpsc::channel();
        let worker=Worker::new(root.clone(),Vec::new(),0,move|reply|{let _=tx.send(reply);}).unwrap();worker.submit(Job::ImportCsv(csv.clone())).unwrap();
        let Reply::CsvPreview(preview)=rx.recv_timeout(Duration::from_secs(2)).unwrap()else{panic!("Missing CSV review")};assert!(!preview.to_string().contains("synthetic-only"));assert!(!preview.to_string().contains("private-note"));
        worker.cancel_import();worker.submit(Job::CancelCsv(preview["token"].as_str().unwrap().into())).unwrap();assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap(),Reply::CsvCancelled));assert!(!root.exists());assert!(csv.is_file());
    }
}
