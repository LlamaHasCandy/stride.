//! One encrypted SQLite vault per profile. Keys never leave Rust.
use crate::{
    crypto::{self, Key, Secret},
    database::Db,
    profile::Credential,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
impl Serialize for Secret {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}
#[derive(Default, Serialize, Deserialize)]
pub struct Record {
    pub site: String,
    pub username: String,
    pub password: Secret,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub notes: String,
}
#[derive(Serialize)]
pub struct Summary {
    pub id: i64,
    pub site: String,
    pub username: String,
    pub folder: String,
}
pub struct ImportReport{pub added:usize,pub duplicates:usize,pub backup:PathBuf}
pub struct Vault {
    db: Db,
    key: Key,
    identity: [u8; 16],
    root: PathBuf,
}
impl Vault {
    pub fn backup_ids(root: &Path) -> Vec<String> {
        let Ok(rows) = std::fs::read_dir(root.join("VaultBackups")) else { return Vec::new() };
        let mut ids = rows.flatten().filter_map(|row| {
            let id=row.file_name().to_string_lossy().into_owned();
            let meta=std::fs::symlink_metadata(row.path()).ok()?;
            (meta.is_dir()&&!meta.file_type().is_symlink()&&valid_id(&id)&&row.path().join("vault.sqlite3").is_file()&&row.path().join("vault-key.dpapi").is_file()).then_some(id)
        }).collect::<Vec<_>>();
        ids.sort(); ids.reverse(); ids
    }

    /// Restore only a verified backup from this profile. First create a verified
    /// recovery snapshot of the current vault, stage both files, then replace them.
    pub fn restore_backup(root: &Path, backup_id: &str) -> Result<PathBuf, String> {
        if !valid_id(backup_id) { return Err("Choose a valid backup from this profile.".into()); }
        let backup=root.join("VaultBackups").join(backup_id);
        let metadata=std::fs::symlink_metadata(&backup).map_err(|_|"This encrypted backup is unavailable.")?;
        if !metadata.is_dir()||metadata.file_type().is_symlink(){return Err("This encrypted backup is unavailable.".into());}
        let checked=Self::open(&backup)?; checked.verify()?; drop(checked);
        let current=Self::open(root)?;
        let recovery=current.backup()?;
        drop(current);

        replace_vault_files(root,&backup,|path|{let staged=Self::open(path)?;staged.verify()})?;
        let restored=Self::open(root)?;restored.verify()?;drop(restored);
        Ok(recovery)
    }

    pub fn open(root: &Path) -> Result<Self, String> {
        let db = root.join("vault.sqlite3");
        let key_path = root.join("vault-key.dpapi");
        let (key, identity) = if key_path.exists() {
            let encoded =
                std::fs::read(&key_path).map_err(|_| "The vault key could not be read.")?;
            let mut plain=crate::profile::unprotect_bytes(&encoded).map_err(|_|"Windows could not unlock this profile's vault key. Existing files were preserved.")?;
            if plain.len() != 48 {
                crypto::wipe(&mut plain);
                return Err("The protected vault key is damaged.".into());
            }
            let mut key = [0; 32];
            key.copy_from_slice(&plain[..32]);
            let mut id = [0; 16];
            id.copy_from_slice(&plain[32..]);
            crypto::wipe(&mut plain);
            (Key(key), id)
        } else {
            if db.exists() {
                return Err("The vault key is missing. Restore the matching database and protected key from backup.".into());
            }
            let key = Key(crypto::random()?);
            let id = crypto::random()?;
            let mut plain = Vec::with_capacity(48);
            plain.extend_from_slice(&key.0);
            plain.extend_from_slice(&id);
            let protected = crate::profile::protect_bytes(&plain);
            crypto::wipe(&mut plain);
            let protected = protected.map_err(|error| {
                format!("Windows could not protect a vault key ({error}). No plaintext fallback is permitted.")
            })?;
            std::fs::create_dir_all(root).map_err(|_| "The profile directory is unavailable.")?;
            write_new(&key_path, &protected)?;
            (key, id)
        };
        Self::with_key(root, key, identity)
    }

    fn with_key(root: &Path, key: Key, identity: [u8; 16]) -> Result<Self, String> {
        let existing = root.join("vault.sqlite3").exists();
        let db = Db::open(&root.join("vault.sqlite3"), false)?;
        db.exec("PRAGMA trusted_schema=OFF")?;
        if existing
            && db.integer(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='vault_meta'",
            )? != 1
        {
            return Err("This file is not a recognized Stride vault. It was not modified.".into());
        }
        let vault = Self {
            db,
            key,
            identity,
            root: root.into(),
        };
        if existing {
            if vault.db.integer("SELECT version FROM vault_meta")? != 1 {
                return Err("This vault version is not supported. No data was changed.".into());
            }
            let mut auth = vault
                .db
                .prepare("SELECT nonce,ciphertext,tag FROM vault_auth")?;
            if !auth.step()? {
                return Err("The vault key-verification record is missing.".into());
            }
            let nonce: [u8; 12] = auth
                .blob(0)?
                .try_into()
                .map_err(|_| "Invalid vault key verifier.")?;
            let tag: [u8; 16] = auth
                .blob(2)?
                .try_into()
                .map_err(|_| "Invalid vault key verifier.")?;
            let mut verified =
                crypto::open(&vault.key, &nonce, &vault.aad(0), &auth.blob(1)?, &tag)?;
            let valid = verified == b"Stride vault key verifier v1";
            crypto::wipe(&mut verified);
            if !valid {
                return Err("The vault key verifier is invalid.".into());
            }
            drop(auth);
            vault.verify()?;
            vault.db.exec("PRAGMA secure_delete=ON")?;
            vault.db.exec("PRAGMA synchronous=FULL")?;
            return Ok(vault);
        }
        let db = &vault.db;
        for sql in [
            "PRAGMA trusted_schema=OFF",
            "PRAGMA secure_delete=ON",
            "PRAGMA journal_mode=DELETE",
            "PRAGMA synchronous=FULL",
            "CREATE TABLE IF NOT EXISTS vault_meta(version INTEGER NOT NULL,migrated INTEGER NOT NULL)",
            "INSERT INTO vault_meta SELECT 1,0 WHERE NOT EXISTS(SELECT 1 FROM vault_meta)",
            "CREATE TABLE IF NOT EXISTS nonce_ledger(nonce BLOB PRIMARY KEY NOT NULL)",
            "CREATE TABLE IF NOT EXISTS credentials(id INTEGER PRIMARY KEY,nonce BLOB NOT NULL UNIQUE,ciphertext BLOB NOT NULL,tag BLOB NOT NULL)",
            "CREATE TABLE IF NOT EXISTS vault_auth(nonce BLOB NOT NULL,ciphertext BLOB NOT NULL,tag BLOB NOT NULL)",
        ] {
            db.exec(sql)?;
        }
        if db.integer("SELECT version FROM vault_meta")? != 1 {
            return Err("This vault version is not supported. No data was changed.".into());
        }
        let nonce = crypto::random::<12>()?;
        let (cipher, tag) = crypto::seal(
            &vault.key,
            &nonce,
            &vault.aad(0),
            b"Stride vault key verifier v1",
        )?;
        let mut auth = vault
            .db
            .prepare("INSERT INTO vault_auth VALUES(?1,?2,?3)")?;
        auth.bind_blob(1, &nonce)?;
        auth.bind_blob(2, &cipher)?;
        auth.bind_blob(3, &tag)?;
        auth.step()?;
        drop(auth);
        let mut ledger = vault.db.prepare("INSERT INTO nonce_ledger VALUES(?1)")?;
        ledger.bind_blob(1, &nonce)?;
        ledger.step()?;
        drop(ledger);
        vault.verify()?;
        Ok(vault)
    }
    fn aad(&self, id: i64) -> Vec<u8> {
        let mut a = b"Stride authenticated vault v1".to_vec();
        a.extend_from_slice(&self.identity);
        a.extend_from_slice(&id.to_le_bytes());
        a
    }
    fn decode(
        &self,
        id: i64,
        nonce: Vec<u8>,
        cipher: Vec<u8>,
        tag: Vec<u8>,
    ) -> Result<Record, String> {
        let nonce: [u8; 12] = nonce.try_into().map_err(|_| "Invalid vault nonce.")?;
        let tag: [u8; 16] = tag.try_into().map_err(|_| "Invalid authentication tag.")?;
        let mut plain = crypto::open(&self.key, &nonce, &self.aad(id), &cipher, &tag)?;
        let result = serde_json::from_slice(&plain)
            .map_err(|_| "The authenticated vault payload is invalid.".into());
        crypto::wipe(&mut plain);
        result
    }
    pub fn get(&self, id: i64) -> Result<Record, String> {
        let mut q = self
            .db
            .prepare("SELECT nonce,ciphertext,tag FROM credentials WHERE id=?1")?;
        q.bind_int(1, id)?;
        if !q.step()? {
            return Err("The selected login no longer exists.".into());
        }
        self.decode(id, q.blob(0)?, q.blob(1)?, q.blob(2)?)
    }
    pub fn list(&self) -> Result<Vec<Summary>, String> {
        let mut q = self
            .db
            .prepare("SELECT id,nonce,ciphertext,tag FROM credentials ORDER BY id DESC")?;
        let mut rows = vec![];
        while q.step()? {
            let id = q.integer(0);
            let record = self.decode(id, q.blob(1)?, q.blob(2)?, q.blob(3)?)?;
            rows.push(Summary {
                id,
                site: record.site.clone(),
                username: record.username.clone(),
                folder: record.folder.clone(),
            });
        }
        Ok(rows)
    }
    pub fn verify(&self) -> Result<(), String> {
        self.list().map(|_| ())
    }
    fn put_inner(&self, id: i64, record: &Record) -> Result<(), String> {
        if record.password.0.len() > 4096
            || record.site.len() > 2048
            || record.username.len() > 512
            || record.folder.len() > 64
            || record.notes.len() > 4096
        {
            return Err("A legacy record exceeds the vault's limits. Its original and backup were preserved.".into());
        }
        let nonce = crypto::random::<12>()?;
        let mut ledger = self
            .db
            .prepare("INSERT INTO nonce_ledger(nonce) VALUES(?1)")?;
        ledger.bind_blob(1, &nonce)?;
        ledger.step()?;
        let mut plain = Vec::with_capacity(65536);
        serde_json::to_writer(&mut plain, record)
            .map_err(|_| "Could not encode the vault record.")?;
        let result = crypto::seal(&self.key, &nonce, &self.aad(id), &plain);
        crypto::wipe(&mut plain);
        let (cipher, tag) = result?;
        let mut q = self.db.prepare(
            "INSERT OR REPLACE INTO credentials(id,nonce,ciphertext,tag) VALUES(?1,?2,?3,?4)",
        )?;
        q.bind_int(1, id)?;
        q.bind_blob(2, &nonce)?;
        q.bind_blob(3, &cipher)?;
        q.bind_blob(4, &tag)?;
        q.step()?;
        Ok(())
    }
    fn prepared(&self, id: i64, mut record: Record) -> Result<Record, String> {
        if record.site.len() > 2048 {
            return Err("The website address is too long.".into());
        }
        let site = url::Url::parse(&record.site).map_err(|_| "Enter a valid website address.")?;
        if !matches!(site.scheme(), "http" | "https")
            || site.host_str().is_none()
            || !site.username().is_empty()
            || site.password().is_some()
        {
            return Err("Use an http or https website without embedded credentials.".into());
        }
        record.site = site.origin().ascii_serialization();
        record.username = record.username.trim().into();
        if id > 0 && record.password.0.is_empty() {
            record.password = std::mem::take(&mut self.get(id)?.password);
        }
        if record.password.0.is_empty()
            || record.password.0.len() > 4096
            || record.username.len() > 512
            || record.folder.len() > 64
            || record.notes.len() > 4096
        {
            return Err(
                "Check the login's field lengths; passwords must contain 1-4096 bytes.".into(),
            );
        }
        Ok(record)
    }
    pub fn save_patch(&self,id:i64,mut record:Record,notes:Option<String>)->Result<i64,String>{
        record.notes=match notes{Some(notes)=>notes,None if id>0=>self.get(id)?.notes,None=>String::new()};
        self.save(id,record)
    }
    pub fn save(&self,id:i64,record:Record)->Result<i64,String>{
        let record=self.prepared(id,record)?;
        if self.list()?.iter().any(|other|other.id!=id&&other.site==record.site&&other.username==record.username){return Err("A login already exists for this website and username. Edit that login to update its password.".into());}
        self.db.exec("BEGIN IMMEDIATE")?;
        let result = (|| {
            let id = if id == 0 {
                self.db
                    .integer("SELECT COALESCE(MAX(id),0)+1 FROM credentials")?
            } else {
                self.get(id)?;
                id
            };
            self.put_inner(id, &record)?;
            let verified = self.get(id)?;
            if verified.password.0 != record.password.0 {
                return Err("The written login could not be verified.".into());
            }
            Ok(id)
        })();
        match result {
            Ok(id) => {
                self.db.exec("COMMIT")?;
                Ok(id)
            }
            Err(e) => {
                let _ = self.db.exec("ROLLBACK");
                Err(e)
            }
        }
    }
    pub fn import_records(&self,records:Vec<Record>)->Result<ImportReport,String>{
        self.import_with_cancel(records,||false)
    }
    pub fn import_with_cancel(&self,records:Vec<Record>,cancelled:impl Fn()->bool)->Result<ImportReport,String>{
        if cancelled(){return Err("Password import cancelled.".into());}
        let prepared=records.into_iter().map(|record|self.prepared(0,record)).collect::<Result<Vec<_>,_>>()?;
        let backup=self.backup()?;let(added,duplicates)=self.insert_import_checked(prepared,cancelled)?;Ok(ImportReport{added,duplicates,backup})
    }
    fn insert_import(&self,records:Vec<Record>)->Result<(usize,usize),String>{
        self.insert_import_checked(records,||false)
    }
    fn insert_import_checked(&self,records:Vec<Record>,cancelled:impl Fn()->bool)->Result<(usize,usize),String>{
        use std::collections::HashSet;
        self.db.exec("BEGIN IMMEDIATE")?;let result=(||{
            let mut known=self.list()?.into_iter().map(|record|(record.site,record.username)).collect::<HashSet<_>>();let mut next=self.db.integer("SELECT COALESCE(MAX(id),0)+1 FROM credentials")?;let mut added=0;let mut duplicates=0;
            for record in records{if cancelled(){return Err("Password import cancelled.".into());}if !known.insert((record.site.clone(),record.username.clone())){duplicates+=1;continue;}self.put_inner(next,&record)?;if self.get(next)?.password.0!=record.password.0{return Err("An imported record failed integrity verification.".into());}next+=1;added+=1;}if cancelled(){return Err("Password import cancelled.".into());}Ok((added,duplicates))
        })().and_then(|report|{self.db.exec("COMMIT")?;Ok(report)});
        match result{Ok(report)=>Ok(report),Err(error)=>{let _=self.db.exec("ROLLBACK");Err(error)}}
    }
    pub fn delete(&self, id: i64) -> Result<(), String> {
        let mut q = self.db.prepare("DELETE FROM credentials WHERE id=?1")?;
        q.bind_int(1, id)?;
        q.step()?;
        Ok(())
    }
    pub fn migrate(&self, legacy: &[Credential]) -> Result<bool, String> {
        self.migrate_with(legacy, |bytes| crate::profile::unprotect(bytes).map(Secret))
    }
    fn migrate_with(
        &self,
        legacy: &[Credential],
        decrypt: impl Fn(&[u8]) -> Result<Secret, String>,
    ) -> Result<bool, String> {
        let already = self.db.integer("SELECT migrated FROM vault_meta")? != 0;
        if legacy.is_empty() {
            if !already {
                self.db.exec("UPDATE vault_meta SET migrated=1")?;
            }
            return Ok(false);
        }
        if already {
            let rows = self.list()?;
            for old in legacy {
                let row=rows.iter().find(|r|r.site==old.site&&r.username==old.username).ok_or("Legacy records do not match the existing vault. Both stores were preserved.")?;
                let record = self.get(row.id)?;
                let secret=decrypt(&old.encrypted).map_err(|_|"Legacy migration could not unlock a record. The original remains unchanged.")?;
                if record.password.0 != secret.0 {
                    return Err(
                        "Legacy integrity verification failed. The original was preserved.".into(),
                    );
                }
            }
            return Ok(true);
        }
        if self.db.integer("SELECT COUNT(*) FROM credentials")? != 0 {
            return Err(
                "An unfinished vault migration contains conflicting records. Restore its backup."
                    .into(),
            );
        }
        let folder = self.root.join("VaultMigrationBackups");
        std::fs::create_dir_all(&folder).map_err(|_| "Could not create a migration backup.")?;
        let encoded = serde_json::to_vec(legacy)
            .map_err(|_| "Could not encode the encrypted legacy backup.")?;
        let backup = folder.join(format!("legacy-{}.encrypted.json", crypto::id()?));
        write_new(&backup, &encoded)?;
        if std::fs::read(&backup).map_err(|_| "Could not verify migration backup.")? != encoded {
            return Err("Migration backup verification failed.".into());
        }
        self.db.exec("BEGIN IMMEDIATE")?;
        let result = (|| {
            for (n, old) in legacy.iter().enumerate() {
                let secret=decrypt(&old.encrypted).map_err(|_|"DPAPI could not unlock a legacy record. The original and encrypted backup were preserved.")?;
                let record = Record {
                    site: old.site.clone(),
                    username: old.username.clone(),
                    password: secret,
                    ..Default::default()
                };
                let id = n as i64 + 1;
                self.put_inner(id, &record)?;
                if self.get(id)?.password.0 != record.password.0 {
                    return Err("Migrated record integrity verification failed.".into());
                }
            }
            self.db.exec("UPDATE vault_meta SET migrated=1")?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.db.exec("COMMIT")?;
                Ok(true)
            }
            Err(e) => {
                let _ = self.db.exec("ROLLBACK");
                Err(e)
            }
        }
    }
    pub fn backup(&self) -> Result<PathBuf, String> {
        self.verify()?;
        let folder = self.root.join("VaultBackups").join(crypto::id()?);
        std::fs::create_dir_all(&folder)
            .map_err(|_| "Could not create the vault backup directory.")?;
        self.db.backup(&folder.join("vault.sqlite3"))?;
        let key = std::fs::read(self.root.join("vault-key.dpapi"))
            .map_err(|_| "The protected key could not be backed up.")?;
        write_new(&folder.join("vault-key.dpapi"), &key)?;
        let verify = Self::open(&folder)?;
        verify.verify()?;
        write_new(&folder.join("README.txt"),b"Stride encrypted vault backup. Keep both files together. DPAPI requires the same Windows account and machine. Close Stride before restoring both matching files; preserve a backup of the current files first. SQLite alone does not encrypt data. Never export passwords as plaintext for recovery.")?;
        Ok(folder)
    }
}
fn valid_id(value:&str)->bool{value.len()==32&&value.bytes().all(|b|b.is_ascii_hexdigit())}
fn replace_vault_files(root:&Path,backup:&Path,verify:impl Fn(&Path)->Result<(),String>)->Result<(),String>{
    let staging=root.join(format!(".vault-restore-{}",crypto::id()?));
    std::fs::create_dir(&staging).map_err(|_|"Could not prepare a safe restore operation.")?;
    let result:Result<(),String>=(||{
        for name in ["vault.sqlite3","vault-key.dpapi"]{std::fs::copy(backup.join(name),staging.join(name)).map_err(|_|"Could not stage the selected encrypted backup.")?;}
        verify(&staging)?;
        let mut old:Vec<(PathBuf,PathBuf)>=Vec::new();
        for name in ["vault.sqlite3","vault-key.dpapi"]{
            let from=root.join(name);let saved=staging.join(format!("old-{name}"));
            if from.exists(){if std::fs::rename(&from,&saved).is_err(){for (saved,original) in old.iter().rev(){let _=std::fs::rename(saved,original);}return Err("Could not safely stage the current vault. Existing data was preserved.".into());}old.push((saved,from));}
        }
        let mut installed:Vec<PathBuf>=Vec::new();
        for name in ["vault.sqlite3","vault-key.dpapi"]{
            let staged=staging.join(name);let destination=root.join(name);
            if std::fs::rename(&staged,&destination).is_err(){
                for path in installed.iter().rev(){let _=std::fs::remove_file(path);}
                let rollback_ok=old.iter().rev().all(|(saved,original)|std::fs::rename(saved,original).is_ok());
                return Err(if rollback_ok{"Restore could not finish. The prior vault was restored; its recovery backup was retained.".into()}else{"Restore could not finish cleanly. The verified recovery backup and selected backup were retained for recovery.".into()});
            }
            installed.push(destination);
        }
        Ok(())
    })();
    let _=std::fs::remove_dir_all(&staging);result
}
fn write_new(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|_| "Could not create a protected vault file; existing files were preserved.")?;
    file.write_all(data)
        .and_then(|_| file.sync_all())
        .map_err(|_| "Could not flush a vault file.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        let p = std::env::current_dir()
            .unwrap()
            .join("build-tools")
            .join(format!("vault-test-{}", crypto::id().unwrap()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }
    fn record() -> Record {
        Record {
            site: "https://example.test".into(),
            username: "synthetic-user".into(),
            password: Secret("synthetic-only-test-secret!42".into()),
            folder: "Test".into(),
            notes: "Synthetic notes".into(),
        }
    }
    #[test]fn bulk_import_keeps_existing_logins_and_rolls_back_a_failed_batch(){
        let root=root();let vault=Vault::with_key(&root,Key([13;32]),[14;16]).unwrap();let original=vault.save(0,record()).unwrap();let mut second=record();second.username="Other synthetic user".into();let report=vault.insert_import(vec![record(),second]).unwrap();assert_eq!(report,(1,1));assert_eq!(vault.get(original).unwrap().password.0,"synthetic-only-test-secret!42");
        vault.db.exec("CREATE TRIGGER fail_synthetic BEFORE INSERT ON credentials WHEN NEW.id=4 BEGIN SELECT RAISE(ABORT,'synthetic failure'); END").unwrap();let mut a=record();a.username="Synthetic three".into();let mut b=record();b.username="Synthetic four".into();assert!(vault.insert_import(vec![a,b]).is_err());assert_eq!(vault.list().unwrap().len(),2);assert!(!std::fs::read(root.join("vault.sqlite3")).unwrap().windows(25).any(|bytes|bytes==b"synthetic-only-test-secret"));
    }
    #[test]fn bulk_import_refuses_to_write_without_a_verified_backup(){let root=root();let vault=Vault::with_key(&root,Key([15;32]),[16;16]).unwrap();assert!(vault.import_records(vec![record()]).is_err());assert!(vault.list().unwrap().is_empty());}
    #[test]fn cancelled_import_rolls_back_all_insertions(){
        let root=root();let vault=Vault::with_key(&root,Key([19;32]),[20;16]).unwrap();
        let original=vault.save(0,record()).unwrap();let mut other=record();other.username="Another synthetic login".into();
        let calls=std::cell::Cell::new(0);assert!(vault.insert_import_checked(vec![other],||{let count=calls.get();calls.set(count+1);count>0}).is_err());
        assert_eq!(vault.list().unwrap().len(),1);assert_eq!(vault.get(original).unwrap().notes,"Synthetic notes");
    }
    #[test]fn editing_preserves_omitted_notes_and_only_explicit_changes_replace_them(){
        let root=root();let vault=Vault::with_key(&root,Key([31;32]),[32;16]).unwrap();let id=vault.save(0,record()).unwrap();
        let mut edit=record();edit.username="Changed synthetic user".into();edit.notes.clear();edit.password.0.clear();
        vault.save_patch(id,edit,None).unwrap();let saved=vault.get(id).unwrap();assert_eq!(saved.notes,"Synthetic notes");assert_eq!(saved.password.0,"synthetic-only-test-secret!42");
        vault.save_patch(id,record(),Some("Explicit replacement".into())).unwrap();assert_eq!(vault.get(id).unwrap().notes,"Explicit replacement");
        vault.save_patch(id,record(),Some(String::new())).unwrap();assert!(vault.get(id).unwrap().notes.is_empty());
    }
    #[test]fn failed_bulk_commit_rolls_back_and_releases_the_transaction(){
        let root=root();let vault=Vault::with_key(&root,Key([17;32]),[18;16]).unwrap();
        for sql in["PRAGMA foreign_keys=ON","CREATE TABLE synthetic_parent(id INTEGER PRIMARY KEY)","CREATE TABLE synthetic_guard(id INTEGER REFERENCES synthetic_parent(id) DEFERRABLE INITIALLY DEFERRED)","CREATE TRIGGER fail_at_commit AFTER INSERT ON credentials BEGIN INSERT INTO synthetic_guard VALUES(42); END"]{vault.db.exec(sql).unwrap();}
        assert!(vault.insert_import(vec![record()]).is_err());assert!(vault.list().unwrap().is_empty());
        vault.db.exec("DROP TRIGGER fail_at_commit").unwrap();assert_eq!(vault.insert_import(vec![record()]).unwrap(),(1,0));assert_eq!(vault.list().unwrap().len(),1);
    }
    #[test]
    fn encrypted_crud_wrong_keys_tampering_and_profile_isolation() {
        let p = root();
        let key = [7; 32];
        let v = Vault::with_key(&p, Key(key), [1; 16]).unwrap();
        let id = v.save(0, record()).unwrap();
        assert_eq!(
            v.get(id).unwrap().password.0,
            "synthetic-only-test-secret!42"
        );
        let disk = std::fs::read(p.join("vault.sqlite3")).unwrap();
        assert!(!disk.windows(9).any(|w| w == b"synthetic"));
        assert!(Vault::with_key(&p, Key([8; 32]), [1; 16]).is_err());
        assert!(Vault::with_key(&p, Key(key), [2; 16]).is_err());
        let mut edited = record();
        edited.username = "edited".into();
        edited.password = Secret::default();
        v.save(id, edited).unwrap();
        assert_eq!(
            v.get(id).unwrap().password.0,
            "synthetic-only-test-secret!42"
        );
        let other = root();
        let other_v = Vault::with_key(&other, Key([9; 32]), [3; 16]).unwrap();
        assert!(other_v.list().unwrap().is_empty());
        let backup = p.join("encrypted-copy.sqlite3");
        v.db.backup(&backup).unwrap();
        assert!(
            Db::open(&backup, true)
                .unwrap()
                .integer("SELECT COUNT(*) FROM credentials")
                .unwrap()
                > 0
        );
        let recovered = root();
        std::fs::copy(&backup, recovered.join("vault.sqlite3")).unwrap();
        let restored = Vault::with_key(&recovered, Key(key), [1; 16]).unwrap();
        assert_eq!(
            restored.get(id).unwrap().password.0,
            "synthetic-only-test-secret!42"
        );
        assert!(Vault::with_key(&recovered, Key([6; 32]), [1; 16]).is_err());
        v.delete(id).unwrap();
        assert!(v.list().unwrap().is_empty());
        assert_eq!(
            v.db.integer("SELECT COUNT(*) FROM nonce_ledger").unwrap(),
            3
        );
        v.save(0, record()).unwrap();
        v.db.exec("UPDATE credentials SET tag=zeroblob(16)")
            .unwrap();
        assert!(v.verify().is_err());
    }
    #[test]
    fn migration_is_atomic_verified_and_repeatable() {
        let p = root();
        let v = Vault::with_key(&p, Key([3; 32]), [4; 16]).unwrap();
        let old = vec![Credential {
            site: "https://example.test".into(),
            username: "synthetic".into(),
            encrypted: vec![4, 5, 6],
        }];
        assert!(
            v.migrate_with(&old, |_| Err("synthetic decryption failure".into()))
                .is_err()
        );
        assert!(v.list().unwrap().is_empty());
        assert!(
            v.migrate_with(&old, |_| Ok(Secret("synthetic-only".into())))
                .unwrap()
        );
        assert!(
            v.migrate_with(&old, |_| Ok(Secret("synthetic-only".into())))
                .unwrap()
        );
        assert_eq!(v.list().unwrap().len(), 1);
        assert!(p.join("VaultMigrationBackups").is_dir());
    }
    #[test]
    fn missing_key_and_corrupt_database_fail_closed() {
        let p = root();
        std::fs::write(p.join("vault.sqlite3"), b"corrupt synthetic data").unwrap();
        assert!(Vault::open(&p).is_err());
        assert!(Vault::with_key(&p, Key([0; 32]), [0; 16]).is_err());
        assert_eq!(
            std::fs::read(p.join("vault.sqlite3")).unwrap(),
            b"corrupt synthetic data"
        );
    }
    #[test]
    fn staged_restore_replaces_only_the_database_pair() {
        let p=root();
        let id="00112233445566778899aabbccddeeff";
        let backup=p.join("VaultBackups").join(id);std::fs::create_dir_all(&backup).unwrap();
        for (name,current,replacement) in [("vault.sqlite3",b"current database".as_slice(),b"verified backup database".as_slice()),("vault-key.dpapi",b"current protected key".as_slice(),b"matching protected key".as_slice())]{
            std::fs::write(p.join(name),current).unwrap();std::fs::write(backup.join(name),replacement).unwrap();
        }
        std::fs::write(p.join("unrelated"),b"keep this").unwrap();
        replace_vault_files(&p,&backup,|stage|{assert_eq!(std::fs::read(stage.join("vault.sqlite3")).unwrap(),b"verified backup database");assert_eq!(std::fs::read(stage.join("vault-key.dpapi")).unwrap(),b"matching protected key");Ok(())}).unwrap();
        assert_eq!(std::fs::read(p.join("vault.sqlite3")).unwrap(),b"verified backup database");
        assert_eq!(std::fs::read(p.join("vault-key.dpapi")).unwrap(),b"matching protected key");
        assert_eq!(std::fs::read(p.join("unrelated")).unwrap(),b"keep this");
        assert!(Vault::restore_backup(&p,"../outside").is_err());
    }
    #[test]
    fn empty_vault_authenticates_its_key_and_corrupt_protected_keys_fail_closed() {
        let p = root();
        let v = Vault::with_key(&p, Key([42; 32]), [8; 16]).unwrap();
        assert!(v.list().unwrap().is_empty());
        drop(v);
        assert!(Vault::with_key(&p, Key([41; 32]), [8; 16]).is_err());
        assert!(Vault::with_key(&p, Key([42; 32]), [9; 16]).is_err());
        std::fs::write(p.join("vault-key.dpapi"), b"synthetic-invalid-DPAPI-blob").unwrap();
        assert!(Vault::open(&p).is_err());
        assert_eq!(
            std::fs::read(p.join("vault-key.dpapi")).unwrap(),
            b"synthetic-invalid-DPAPI-blob"
        );
    }
}
