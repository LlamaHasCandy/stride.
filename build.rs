fn main() {
    println!("cargo:rerun-if-changed=stride.ico");
    println!("cargo:rerun-if-changed=wfwefewfwef V2.png");
    println!("cargo:rerun-if-changed=assets/stride.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
        let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let resource = output.join("stride.rc");
        let compiled = output.join("stride.res");
        let icon = root
            .join("stride.ico")
            .display()
            .to_string()
            .replace('\\', "\\\\");
        let manifest=root.join("assets/stride.manifest").display().to_string().replace('\\',"\\\\");
        std::fs::write(
            &resource,
            format!(
                r#"1 ICON "{icon}"
1 24 "{manifest}"
1 VERSIONINFO
 FILEVERSION 0,6,1,0
 PRODUCTVERSION 0,6,1,0
 FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "Stride Browser\0"
   VALUE "ProductName", "Stride\0"
   VALUE "FileVersion", "0.6.1\0"
   VALUE "ProductVersion", "0.6.1\0"
   VALUE "OriginalFilename", "Stride.exe\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END
"#
            ),
        )
        .expect("write Stride resource");
        let result = std::process::Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&compiled)
            .arg(&resource)
            .status()
            .expect("Windows SDK rc.exe is required");
        assert!(result.success(), "compile Stride icon resource");
        println!("cargo:rustc-link-arg={}", compiled.display());
    }
}
