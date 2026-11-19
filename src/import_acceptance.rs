//! Production CSV/worker/storage acceptance using new synthetic workspace fixtures only.
use crate::{crypto::Secret, vault::Vault, vault_worker::{Job, Reply, Worker}};
use serde_json::{Value, json};
use std::{path::{Path, PathBuf}, sync::mpsc::{self, Receiver}, time::Duration};

pub fn new_fixture(root: &Path, prefix: &str) -> Result<(), String> {
    let base = std::env::current_dir().map_err(|_| "Workspace unavailable")?
        .join("build-tools").canonicalize().map_err(|_| "Workspace build-tools is required")?;
    let valid = root.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix(prefix))
        .is_some_and(|id| id != "default" && crate::profiles::valid_id(id));
    if !valid || root.parent().and_then(|p| p.canonicalize().ok()) != Some(base) {
        return Err("Acceptance requires a new, correctly named workspace fixture directory.".into());
    }
    crate::profiles::no_link(root)?;
    std::fs::create_dir(root).map_err(|_| "Acceptance directory must be new; existing data is never reused".into())
}

fn receive(rx: &Receiver<Reply>, predicate: impl Fn(&Reply) -> bool) -> Result<Reply, String> {
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(10) {
        let reply = rx.recv_timeout(Duration::from_secs(10)).map_err(|_| "Synthetic worker response timed out")?;
        match &reply {
            Reply::Error(_) | Reply::Locked(_) => return Err("Synthetic vault operation failed; no secrets were logged".into()),
            _ => {}
        }
        if predicate(&reply) { return Ok(reply); }
    }
    Err("Expected synthetic worker response was not received".into())
}
fn preview(worker: &Worker, rx: &Receiver<Reply>, path: &Path) -> Result<Value, String> {
    worker.submit(Job::ImportCsv(path.to_owned()))?;
    match receive(rx, |reply| matches!(reply, Reply::CsvPreview(_) | Reply::CsvError(_)))? {
        Reply::CsvPreview(value) => Ok(value),
        _ => Err("Synthetic CSV unexpectedly failed validation".into()),
    }
}

pub fn run(root: PathBuf) -> Result<(), String> {
    new_fixture(&root, "import-acceptance-")?;
    let mut checks = Vec::new();
    let outcome = (|| -> Result<(), String> {
        let csv = root.join("synthetic.csv");
        const SYNTHETIC: &str = "Stride-import-synthetic-only";
        const NOTES: &str = "Synthetic imported notes";
        std::fs::write(&csv, format!("name,url,username,password,note\nFixture,https://import-acceptance.test/login,Synthetic,{SYNTHETIC},{NOTES}\nDuplicate,https://import-acceptance.test/,Synthetic,{SYNTHETIC},Duplicate note\nInvalid,android://fixture,Synthetic,{SYNTHETIC},Ignored\n")).map_err(|_| "Could not create synthetic export")?;
        let original = std::fs::read(&csv).map_err(|_| "Synthetic export unavailable")?;
        let directory = root.join("Profile");
        let (tx, rx) = mpsc::channel();
        let worker = Worker::new(directory.clone(), Vec::new(), 0, move |reply| { let _ = tx.send(reply); })?;
        let review = preview(&worker, &rx, &csv)?;
        if review["total"] != 2 || review["skipped"] != 1 || review.to_string().contains(SYNTHETIC) || review.to_string().contains(NOTES) || directory.exists() {
            return Err("CSV preview leaked a secret, miscounted rows, or opened the vault before consent".into());
        }
        checks.push("metadata-only review before storage creation");
        worker.cancel_import();
        worker.submit(Job::CancelCsv(review["token"].as_str().ok_or("Missing review token")?.into()))?;
        receive(&rx, |reply| matches!(reply, Reply::CsvCancelled))?;
        if directory.exists() { return Err("Cancelling review created a vault".into()); }
        checks.push("cancel review creates no database");

        let review = preview(&worker, &rx, &csv)?;
        worker.submit(Job::CommitCsv(review["token"].as_str().ok_or("Missing review token")?.into()))?;
        let Reply::CsvImported { rows, added, duplicates, skipped } = receive(&rx, |reply| matches!(reply, Reply::CsvImported { .. } | Reply::CsvError(_)))? else { return Err("CSV commit failed".into()); };
        if (rows.len(), added, duplicates, skipped) != (1, 1, 1, 1) { return Err("CSV import counts were inaccurate".into()); }
        let id = rows[0].id;
        checks.push("transactional CSV import with exact added/duplicate/skipped counts");
        if Vault::backup_ids(&directory).is_empty() { return Err("Import did not preserve its mandatory encrypted backup".into()); }
        checks.push("verified encrypted pre-import backup exists");
        let review = preview(&worker, &rx, &csv)?;
        worker.submit(Job::CommitCsv(review["token"].as_str().unwrap().into()))?;
        let Reply::CsvImported { rows, added, duplicates, skipped } = receive(&rx, |reply| matches!(reply, Reply::CsvImported { .. } | Reply::CsvError(_)))? else { return Err("Duplicate import failed".into()); };
        if (rows.len(), added, duplicates, skipped) != (1, 0, 2, 1) { return Err("Duplicate-only import changed or miscounted data".into()); }
        checks.push("duplicate-only import preserves existing record");
        for (name, text) in [("empty.csv", ""), ("malformed.csv", "url,password\nhttps://fixture.test,\"unfinished"), ("headers.csv", "url,password,password\nhttps://fixture.test,x,y")] {
            let file = root.join(name); std::fs::write(&file, text).map_err(|_| "Could not write invalid synthetic fixture")?;
            worker.submit(Job::ImportCsv(file))?;
            receive(&rx, |reply| matches!(reply, Reply::CsvError(_)))?;
        }
        checks.push("empty/malformed/ambiguous CSV rejected without changing data");
        let _ = preview(&worker, &rx, &csv)?;
        worker.submit(Job::CommitCsv("stale-or-unapproved-token".into()))?;
        receive(&rx, |reply| matches!(reply, Reply::CsvError(_)))?;
        checks.push("unapproved CSV token cannot commit");
        worker.submit(Job::CaptureSave("https://import-acceptance.test".into(), "Synthetic".into(), Secret("Stride-updated-synthetic-only".into())))?;
        receive(&rx, |reply| matches!(reply, Reply::Ready { message, .. } if !message.is_empty()))?;
        drop(worker);
        let vault = Vault::open(&directory)?;
        let record = vault.get(id)?;
        if record.password.0 != "Stride-updated-synthetic-only" || record.notes != NOTES || record.folder != "Imported logins" || vault.list()?.len() != 1 {
            return Err("Captured update did not preserve imported notes, organization, or identity".into());
        }
        checks.push("worker restart and captured password update preserve imported notes/folder");
        if !Vault::open(&root.join("OtherProfile"))?.list()?.is_empty() { return Err("Independent profile contains another profile's passwords".into()); }
        checks.push("independent profile vault remains empty");
        let database = std::fs::read(directory.join("vault.sqlite3")).map_err(|_| "Could not inspect synthetic database")?;
        for secret in [SYNTHETIC, NOTES, "Stride-updated-synthetic-only"] {
            if database.windows(secret.len()).any(|bytes| bytes == secret.as_bytes()) { return Err("Synthetic sensitive plaintext was found in the database".into()); }
        }
        checks.push("password and notes plaintext absent from database bytes");
        if std::fs::read(&csv).map_err(|_| "Original synthetic CSV disappeared")? != original { return Err("Original CSV was altered".into()); }
        checks.push("original selected CSV remains unchanged");
        Ok(())
    })();
    let report = json!({"passed":outcome.is_ok(),"checks":checks,"error":outcome.as_ref().err(),"authenticationPromptTested":false,"scope":"Real production CSV parser, vault worker and DPAPI-backed storage using synthetic exports only. Does not test native file-picker interaction, onboarding UI or Windows Hello.","artifacts":root});
    std::fs::write(root.join("result.json"), report.to_string()).map_err(|_| "Could not save import acceptance report")?;
    println!("{report}");
    outcome
}

#[cfg(test)]
mod tests {
    #[test]
    fn acceptance_refuses_unrelated_or_existing_directories_without_touching_them() {
        let base=std::env::current_dir().unwrap().join("build-tools");
        assert!(super::new_fixture(&base,"import-acceptance-").is_err());
        let fixture=base.join(format!("import-acceptance-{}",crate::crypto::id().unwrap()));
        super::new_fixture(&fixture,"import-acceptance-").unwrap();
        std::fs::write(fixture.join("preserve.txt"),b"synthetic existing fixture").unwrap();
        assert!(super::new_fixture(&fixture,"import-acceptance-").is_err());
        assert_eq!(std::fs::read(fixture.join("preserve.txt")).unwrap(),b"synthetic existing fixture");
        assert!(!fixture.join("Profile").exists());
    }
}
