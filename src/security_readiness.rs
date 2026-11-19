//! Noninteractive acceptance of synthetic credentials only, under a new workspace directory.
use std::path::PathBuf;use serde_json::json;
pub fn run(root:PathBuf)->Result<(),String>{
    let base=std::env::current_dir().map_err(|_|"Workspace unavailable")?.join("build-tools").canonicalize().map_err(|_|"The workspace build-tools directory is required.")?;
    if root.parent().and_then(|p|p.canonicalize().ok())!=Some(base)||root.file_name().and_then(|n|n.to_str()).and_then(|n|n.strip_prefix("security-test-")).is_none_or(|id|!crate::profiles::valid_id(id)||id=="default"){return Err("Security readiness requires a new build-tools/security-test-<id> directory.".into());}
    crate::profiles::no_link(&root)?;std::fs::create_dir(&root).map_err(|_|"The synthetic security directory must be new.")?;
    let availability=crate::user_verification::availability();let mut checks=Vec::new();
    let dpapi_probe=crate::profile::protect_bytes(b"Stride synthetic DPAPI probe").and_then(|encrypted|crate::profile::unprotect_bytes(&encrypted)).map(|mut clear|{let valid=clear==b"Stride synthetic DPAPI probe";crate::crypto::wipe(&mut clear);valid});
    let outcome=(||->Result<(),String>{
        let profile=root.join("Profile");let vault=crate::vault::Vault::open(&profile)?;checks.push("DPAPI-protected profile vault opened");
        let synthetic="Stride-synthetic-test-only";
        let id=vault.save(0,crate::vault::Record{site:"https://synthetic.test/".into(),username:"Synthetic".into(),password:crate::crypto::Secret(synthetic.into()),..Default::default()})?;
        if vault.get(id)?.password.0!=synthetic{return Err("Synthetic retrieval integrity failed.".into());}checks.push("encrypted credential creation and retrieval");
        if std::fs::read(profile.join("vault.sqlite3")).map_err(|_|"Synthetic database cannot be inspected")?.windows(synthetic.len()).any(|bytes|bytes==synthetic.as_bytes()){return Err("Plaintext synthetic password was found in the database.".into());}checks.push("synthetic plaintext absent from database bytes");
        let backup=vault.backup()?;vault.delete(id)?;if !vault.list()?.is_empty(){return Err("Synthetic deletion failed.".into());}checks.push("credential deletion");drop(vault);
        let backup_id=backup.file_name().and_then(|n|n.to_str()).ok_or("Invalid synthetic backup ID")?;crate::vault::Vault::restore_backup(&profile,backup_id)?;
        let recovered=crate::vault::Vault::open(&profile)?;if recovered.get(id)?.password.0!=synthetic{return Err("Synthetic backup recovery failed.".into());}checks.push("same-account encrypted backup and restoration");
        let other=crate::vault::Vault::open(&root.join("OtherProfile"))?;if !other.list()?.is_empty(){return Err("Synthetic profile separation failed.".into());}checks.push("independent profile vault");Ok(())
    })();
    let report=json!({"passed":outcome.is_ok(),"checks":checks,"error":outcome.as_ref().err(),"dpapiRoundtrip":dpapi_probe.as_ref().ok(),"dpapiError":dpapi_probe.as_ref().err(),"helloAvailability":availability.as_ref().ok(),"helloAvailabilityError":availability.as_ref().err(),"authenticationPromptTested":false,"scope":"Synthetic DPAPI-backed vault CRUD and backup/recovery; no personal passwords; no authentication prompt"});
    std::fs::write(root.join("result.json"),report.to_string()).map_err(|_|"Security readiness report could not be saved.")?;outcome
}
