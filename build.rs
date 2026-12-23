// Version from VERSION (the one file both platforms and the release workflow read), the app's wording from
// src/text.toml, plus the Windows exe's icon and version resource.
fn main() {
    text();
    let version = std::fs::read_to_string("VERSION").expect("VERSION").trim().to_string();
    assert!(version.split('.').count() == 3 && version.split('.').all(|p| p.parse::<u32>().is_ok()),
            "VERSION must look like 1.2.3");
    let version = std::env::var("TALKNAP_VERSION").unwrap_or(version);   // the release workflow may override
    println!("cargo:rustc-env=TALKNAP_VERSION={version}");
    println!("cargo:rerun-if-changed=VERSION");
    println!("cargo:rerun-if-changed=packaging/windows/app.ico");
    println!("cargo:rerun-if-env-changed=TALKNAP_VERSION");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        let v: Vec<u64> = version.split('.').map(|p| p.parse().unwrap()).collect();
        let packed = (v[0] << 48) | (v[1] << 32) | (v[2] << 16);
        res.set_version_info(winresource::VersionInfo::FILEVERSION, packed);
        res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed);
        res.set("ProductName", "TalkNap");
        res.set("FileDescription", "TalkNap");
        res.set("ProductVersion", &version);
        res.set("FileVersion", &version);
        res.set("LegalCopyright", "Copyright (c) 2026 pandemoniummm, MIT License");
        if std::path::Path::new("packaging/windows/app.ico").exists() { res.set_icon("packaging/windows/app.ico"); }
        // ComCtl32 v6: rfd's task dialogs (named buttons) need it; without it they fail and read as 취소.
        res.set_manifest(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
</assembly>
"#);
        res.compile().expect("Windows resources");
    }
}

/// Turns src/text.toml into the `text!` macro (included by lib.rs): `text!(new_version.title)` is that string and
/// `text!(new_version.body, version = v)` a `format!` of it. So the compiler checks the wording: an id that isn't in
/// the file, or a {placeholder} missing, renamed or left over, doesn't build.
fn text() {
    const FILE: &str = "src/text.toml";
    println!("cargo:rerun-if-changed={FILE}");
    let source = std::fs::read_to_string(FILE).expect(FILE).replace("\r\n", "\n");   // a Windows checkout
    let table: toml::Table = source.parse().unwrap_or_else(|e| panic!("{FILE}: {e}"));
    let (here, other) = if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" { ("_macos", "_windows") } else { ("_windows", "_macos") };
    let (mut arms, mut ids) = (String::new(), String::new());
    for (section, entries) in &table {
        let entries = entries.as_table().unwrap_or_else(|| panic!("{FILE}: {section} is outside a [section]"));
        for (key, value) in entries {
            let value = value.as_str().unwrap_or_else(|| panic!("{FILE}: [{section}] {key} is not a string"));
            let placeholders = placeholders(value).unwrap_or_else(|e| panic!("{FILE}: [{section}] {key}: {e}"));
            // wording that differs by platform comes in pairs, so neither is forgotten
            if let Some(base) = key.strip_suffix(here).or_else(|| key.strip_suffix(other)) {
                let twin = |suffix| entries.contains_key(&format!("{base}{suffix}"));
                assert!(twin(here) && twin(other) && !entries.contains_key(base), "{FILE}: [{section}] {base} needs both _windows and _macos, and no plain one");
                if key.ends_with(other) { continue; }
            }
            let id = format!("{section}.{}", key.strip_suffix(here).unwrap_or(key));
            arms += &if placeholders {
                format!("    ({id}, $($name:ident = $value:expr),+) => {{ format!({value:?}, $($name = $value),+) }};\n")
            } else {
                format!("    ({id}) => {{ {value:?} }};\n")
            };
            ids += &format!("{id:?}, ");
        }
    }
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("text.rs");
    std::fs::write(out, format!("macro_rules! text {{\n{arms}}}\n/// Every id in src/text.toml.\n#[cfg(test)]\nconst TEXT_IDS: &[&str] = &[{ids}];\n")).unwrap();
}

/// Whether the wording has {placeholders}; braces are for nothing else.
fn placeholders(text: &str) -> Result<bool, String> {
    let mut rest = text;
    let mut any = false;
    while let Some(at) = rest.find(['{', '}']) {
        let name = rest[at..].strip_prefix('{').and_then(|r| r.split_once('}')).map(|(name, _)| name)
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
            .ok_or("a { or } that is not a {placeholder}")?;
        rest = &rest[at + name.len() + 2..];
        any = true;
    }
    Ok(any)
}
