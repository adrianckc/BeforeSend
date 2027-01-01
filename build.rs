use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=BEFORESEND_RC");
    // SignPath candidate: actual PE product/version resource, MSVC targets only.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let rc = if let Some(path) = env::var_os("BEFORESEND_RC") {
        let path = PathBuf::from(path);
        assert!(
            path.is_absolute() && path.is_file(),
            "BEFORESEND_RC must be an absolute installed Windows SDK rc.exe"
        );
        path
    } else {
        let root = PathBuf::from(
            env::var_os("ProgramFiles(x86)").expect("Windows SDK location unavailable"),
        )
        .join("Windows Kits")
        .join("10")
        .join("bin");
        let mut candidates: Vec<_> = fs::read_dir(root)
            .expect("Windows SDK is required for PE version metadata")
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name();
                let version: Vec<u32> = name
                    .to_str()?
                    .split('.')
                    .map(str::parse)
                    .collect::<Result<_, _>>()
                    .ok()?;
                let exe = e.path().join("x64").join("rc.exe");
                (version.len() == 4 && exe.is_file()).then_some((version, exe))
            })
            .collect();
        candidates.sort_by(|a, b| a.0.cmp(&b.0));
        candidates
            .pop()
            .expect("Windows SDK x64 rc.exe not found")
            .1
    };
    let version = env!("CARGO_PKG_VERSION");
    let major = env!("CARGO_PKG_VERSION_MAJOR");
    let minor = env!("CARGO_PKG_VERSION_MINOR");
    let patch = env!("CARGO_PKG_VERSION_PATCH");
    assert!(
        version
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-+".contains(&c))
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let source = out.join("beforesend.rc");
    let res = out.join("beforesend.res");
    let content = format!(
        r#"
1 VERSIONINFO
 FILEVERSION {major},{minor},{patch},0
 PRODUCTVERSION {major},{minor},{patch},0
 FILEFLAGSMASK 0x3fL
 FILEFLAGS 0x0L
 FILEOS 0x40004L
 FILETYPE 0x1L
 FILESUBTYPE 0x0L
 BEGIN
  BLOCK "StringFileInfo"
  BEGIN
   BLOCK "040904b0"
   BEGIN
    VALUE "ProductName", "BeforeSend\0"
    VALUE "ProductVersion", "{version}\0"
    VALUE "FileVersion", "{version}\0"
    VALUE "FileDescription", "BeforeSend local file privacy preflight\0"
   END
  END
  BLOCK "VarFileInfo"
  BEGIN
   VALUE "Translation", 0x0409, 1200
  END
 END
"#
    );
    fs::write(&source, content).expect("write version resource");
    let status = Command::new(rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(&source)
        .status()
        .expect("run Windows SDK resource compiler");
    assert!(
        status.success() && res.is_file(),
        "Windows SDK resource build failed"
    );
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
