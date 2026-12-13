//! Makes and signs TalkNap's update feeds with Ed25519, the signature the app checks (src/feed.rs,
//! docs/update-feed.md). Not part of the app.
//!
//!   feed-sign next <package> <version> <tag> <windows|macos> <next.json> [--via <via.json>]
//!       Writes next-*.json: the entries of the via file (a JSON array, each with `below`) and then this
//!       package's default entry, signed as one list. Read back with `Next::parse_verified` before it is written.
//!   feed-sign units <next.json> <windows|macos> [ids-file]
//!       Puts the ad placement ids (default ad-units/<platform>.txt) in `units`, signed in `units_signature`.
//!   feed-sign verify <next.json> <package> <windows|macos>
//!       Checks the file (signature, platform) and that its default entry is this package (exit 0 verified, 1 not).
//!   feed-sign pick <next.json> <windows|macos> <version>
//!       Prints the `version` of the entry a copy at <version> would take (the rule of `Next::choose`).
//!   feed-sign bridge <package> <version> <tag> <feed.json>
//!       Writes the bridge feed (feed-*.json) that 2.6.0 and 2.7.0 installs read: version, url, size, sha256,
//!       page and signature_ed25519 over "TalkNap\n<version>\n<sha256>".
//!   feed-sign keygen <private-key-file>
//!       New key pair: writes the private key (PKCS#8, base64) to the file and prints the public key for
//!       src/keys.rs. The private key is never printed.
//!
//! The private key comes from the SIGNING_KEY_ED25519 environment variable (the repository secret) or from
//! `--key-file <path>` after the command. Every signature is checked against the public keys in src/keys.rs
//! before the file is written.

#[allow(dead_code)]
#[path = "../../../src/feed.rs"]
mod feed;
#[path = "../../../src/keys.rs"]
mod keys;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use feed::{Next, Release};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: feed-sign keygen <file> | next <package> <version> <tag> <windows|macos> <next.json> [--via <via.json>] | units <next.json> <windows|macos> [ids-file] | verify <next.json> <package> <windows|macos> | pick <next.json> <windows|macos> <version> | bridge <package> <version> <tag> <feed.json> [--key-file <file>]";

/// Takes `--name <value>` out of the arguments.
fn take_opt(args: Vec<String>, name: &str) -> (Vec<String>, Option<String>) {
    match args.iter().position(|a| a == name) {
        Some(i) if i + 1 < args.len() => {
            let v = args[i + 1].clone();
            ([&args[..i], &args[i + 2..]].concat(), Some(v))
        }
        _ => (args, None),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (args, key_file) = take_opt(args, "--key-file");
    let (args, via) = take_opt(args, "--via");
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let keys = keys::PUBLIC_KEYS;
    let r = match a.as_slice() {
        ["keygen", out] => keygen(Path::new(out)),
        ["next", package, version, tag, platform, out] => signing_key(key_file.as_deref())
            .and_then(|k| next(Path::new(package), version, tag, platform, Path::new(out), via.as_deref().map(Path::new), &k, keys)),
        ["units", file, platform] => signing_key(key_file.as_deref()).and_then(|k| units(Path::new(file), platform, None, &k, keys)),
        ["units", file, platform, ids] => signing_key(key_file.as_deref()).and_then(|k| units(Path::new(file), platform, Some(Path::new(ids)), &k, keys)),
        ["verify", file, package, platform] => verify(Path::new(file), Path::new(package), platform, keys)
            .map(|()| println!("{file} verifies against {package}")),
        ["pick", file, platform, version] => pick(Path::new(file), platform, version, keys).map(|v| println!("{v}")),
        ["bridge", package, version, tag, out] => signing_key(key_file.as_deref())
            .and_then(|k| bridge(Path::new(package), version, tag, Path::new(out), &k, keys)),
        _ => Err(USAGE.into()),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => { eprintln!("feed-sign: {e}"); ExitCode::FAILURE }
    }
}

type R = Result<(), String>;

fn keygen(out: &Path) -> R {
    if out.exists() { return Err(format!("{} already exists", out.display())); }
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).map_err(|_| "key generation failed")?;
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).map_err(|_| "key generation failed")?;
    std::fs::write(out, B64.encode(pkcs8.as_ref())).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("private key: {}", out.display());
    println!("public key (for src/keys.rs): {}", B64.encode(pair.public_key().as_ref()));
    Ok(())
}

/// The signing key, which must be one of the public keys the app has (src/keys.rs).
fn signing_key(key_file: Option<&str>) -> Result<Ed25519KeyPair, String> {
    let text = match key_file {
        Some(f) => std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?,
        None => std::env::var("SIGNING_KEY_ED25519").map_err(|_| "no signing key: set SIGNING_KEY_ED25519 or pass --key-file")?,
    };
    let der = B64.decode(text.trim_matches(|c: char| c == '\u{feff}' || c.is_whitespace())).map_err(|_| "the signing key is not base64")?;
    let pair = Ed25519KeyPair::from_pkcs8(&der).map_err(|_| "the signing key is not an Ed25519 PKCS#8 key")?;
    let public = B64.encode(pair.public_key().as_ref());
    if !keys::PUBLIC_KEYS.contains(&public.as_str()) { return Err("the signing key is not one of the public keys in src/keys.rs".into()); }
    Ok(pair)
}

fn read_json(path: &Path) -> Result<Value, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&data);
    serde_json::from_slice(data).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_feed(path: &Path) -> Result<Map<String, Value>, String> {
    match read_json(path)? {
        Value::Object(m) => Ok(m),
        _ => Err(format!("{}: not a JSON object", path.display())),
    }
}

fn write_feed(path: &Path, feed: &Map<String, Value>) -> R {
    let text = serde_json::to_string_pretty(feed).map_err(|e| e.to_string())?;
    std::fs::write(path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))
}

/// What the bridge feed's `signature_ed25519` signs, the message 2.6.0 and 2.7.0 installs check:
/// "TalkNap\n<version>\n<sha256 lowercase>". Must not change.
fn bridge_message(version: &str, sha256_hex: &str) -> Vec<u8> {
    format!("TalkNap\n{version}\n{}", sha256_hex.to_ascii_lowercase()).into_bytes()
}

fn check_platform(platform: &str) -> R {
    if matches!(platform, "windows" | "macos") { Ok(()) } else { Err(format!("unknown platform: {platform}")) }
}

fn check_version_tag(version: &str, tag: &str) -> R {
    if feed::Version::parse(version).is_none() { return Err(format!("not a version: {version}")); }
    if tag.is_empty() || !tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') || tag.contains("..") { return Err(format!("not a tag: {tag}")); }
    // Release::page_url builds the release page from v<version>
    if tag != format!("v{version}") { return Err(format!("tag {tag} is not v{version}")); }
    Ok(())
}

fn hash_package(package: &Path) -> Result<(String, u64), String> {
    let file = std::fs::File::open(package).map_err(|e| format!("{}: {e}", package.display()))?;
    feed::sha256_hex_reader(file).map_err(|e| format!("{}: {e}", package.display()))
}

fn release_json(r: &Release) -> Value {
    let mut m = Map::new();
    if let Some(b) = &r.below { m.insert("below".into(), b.clone().into()); }
    m.insert("version".into(), r.version.clone().into());
    m.insert("url".into(), r.url.clone().into());
    m.insert("size".into(), r.size.into());
    m.insert("sha256".into(), r.sha256.clone().into());
    Value::Object(m)
}

/// Sanity checks on the via entries before signing: each one's version is at least its `below` (else it never
/// applies) and lower than this release's, and the `below` values strictly ascend in file order.
fn check_via(via: &[Release], version: &str) -> R {
    let this = feed::Version::parse(version).ok_or_else(|| format!("bad version: {version}"))?;
    let mut last: Option<feed::Version> = None;
    for (i, r) in via.iter().enumerate() {
        let n = i + 1;
        let below = r.below.as_deref().and_then(feed::Version::parse).ok_or_else(|| format!("via entry {n}: bad `below`"))?;
        let v = feed::Version::parse(&r.version).ok_or_else(|| format!("via entry {n}: bad version {}", r.version))?;
        if v < below { return Err(format!("via entry {n}: version {} is lower than below {}", r.version, below_str(r))); }
        if v >= this { return Err(format!("via entry {n}: version {} is not lower than this release {version}", r.version)); }
        if last.as_ref().is_some_and(|l| below <= *l) { return Err(format!("via entry {n}: below {} does not ascend", below_str(r))); }
        last = Some(below);
    }
    Ok(())
}

fn below_str(r: &Release) -> &str { r.below.as_deref().unwrap_or("") }

#[allow(clippy::too_many_arguments)]
fn next(package: &Path, version: &str, tag: &str, platform: &str, out: &Path, via: Option<&Path>, key: &Ed25519KeyPair, keys: &[&str]) -> R {
    check_platform(platform)?;
    check_version_tag(version, tag)?;
    let name = package.file_name().and_then(|n| n.to_str()).ok_or("no file name")?;
    let mut releases: Vec<Release> = match via {
        Some(p) => serde_json::from_value(read_json(p)?).map_err(|e| format!("{}: not a list of releases: {e}", p.display()))?,
        None => Vec::new(),
    };
    if let Some(i) = releases.iter().position(|r| r.below.is_none()) {
        return Err(format!("via entry {} has no `below`", i + 1));
    }
    check_via(&releases, version)?;
    let (sha, size) = hash_package(package)?;
    releases.push(Release { below: None, version: version.into(), url: format!("{}{tag}/{name}", feed::ASSET_PREFIX), size, sha256: sha });

    // the app refuses an entry whose url is outside this repository's releases: never sign one
    if let Some(r) = releases.iter().find(|r| r.check_url().is_err()) { return Err(format!("url of {} is outside {}: {}", r.version, feed::ASSET_PREFIX, r.url)); }
    let sig = B64.encode(key.sign(&feed::next_message(platform, &releases)).as_ref());
    let mut f = Map::new();
    f.insert("platform".into(), platform.into());
    f.insert("releases".into(), Value::Array(releases.iter().map(release_json).collect()));
    f.insert("signature".into(), sig.into());
    let text = serde_json::to_string_pretty(&f).map_err(|e| e.to_string())? + "\n";
    // read it back the way the app will: shape, platform, signature
    let back = Next::parse_verified(text.as_bytes(), platform, keys).map_err(|e| format!("the new file does not verify: {e}"))?;
    if back.releases() != releases.as_slice() { return Err("the new file does not read back as written".into()); }
    std::fs::write(out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("wrote {} (default {version}, {} in all)", out.display(), releases.len());
    Ok(())
}

fn units(path: &Path, platform: &str, ids: Option<&Path>, key: &Ed25519KeyPair, keys: &[&str]) -> R {
    check_platform(platform)?;
    let ids: PathBuf = ids.map(Path::to_path_buf)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ad-units").join(format!("{platform}.txt")));
    let text = std::fs::read_to_string(&ids).map_err(|e| format!("{}: {e}", ids.display()))?;
    let list: Vec<String> = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    if list.is_empty() || list.len() > 20 { return Err(format!("{} must list 1 to 20 ids", ids.display())); }
    if let Some(bad) = list.iter().find(|u| !feed::unit_ok(u)) { return Err(format!("not an ad placement id: {bad}")); }

    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Next::parse_verified(&data, platform, keys).map_err(|e| format!("{}: {e}", path.display()))?;
    let msg = feed::units_message(platform, &list);
    let sig = B64.encode(key.sign(&msg).as_ref());
    if !feed::ed25519_valid(&msg, &sig, keys) { return Err("the new signature does not verify".into()); }
    let mut f = read_feed(path)?;
    f.insert("units".into(), Value::Array(list.iter().cloned().map(Value::String).collect()));
    f.insert("units_signature".into(), Value::String(sig));
    let text = serde_json::to_string_pretty(&f).map_err(|e| e.to_string())? + "\n";
    let back = Next::parse_verified(text.as_bytes(), platform, keys).map_err(|e| format!("the changed file does not verify: {e}"))?;
    if back.verified_units(keys).as_deref() != Some(list.as_slice()) { return Err("the units do not verify".into()); }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("signed {} ad placement id(s) for {platform} into {}", list.len(), path.display());
    Ok(())
}

/// The file verifies and its default entry is `package`: url inside the repository, size and SHA-256 the same.
fn verify(path: &Path, package: &Path, platform: &str, keys: &[&str]) -> R {
    check_platform(platform)?;
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let n = Next::parse_verified(&data, platform, keys).map_err(|e| e.to_string())?;
    let d = n.default_release();
    d.check_url().map_err(|e| e.to_string())?;
    feed::verify_release_file(d, package).map_err(|e| format!("the default entry is not this package: {e}"))
}

/// The version of the entry a copy at `current` takes.
fn pick(path: &Path, platform: &str, current: &str, keys: &[&str]) -> Result<String, String> {
    check_platform(platform)?;
    let current = feed::Version::parse(current).ok_or_else(|| format!("not a version: {current}"))?;
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let n = Next::parse_verified(&data, platform, keys).map_err(|e| e.to_string())?;
    Ok(n.choose(&current).version.clone())
}

/// The feed-*.json 2.6.0 and 2.7.0 read: one release, signed with `bridge_message`.
fn bridge(package: &Path, version: &str, tag: &str, out: &Path, key: &Ed25519KeyPair, keys: &[&str]) -> R {
    check_version_tag(version, tag)?;
    let name = package.file_name().and_then(|n| n.to_str()).ok_or("no file name")?;
    let (sha, size) = hash_package(package)?;
    let msg = bridge_message(version, &sha);
    let sig = B64.encode(key.sign(&msg).as_ref());
    if !feed::ed25519_valid(&msg, &sig, keys) { return Err("the new signature does not verify".into()); }
    let mut f = Map::new();
    f.insert("version".into(), version.into());
    f.insert("url".into(), format!("{}{tag}/{name}", feed::ASSET_PREFIX).into());
    f.insert("size".into(), size.into());
    f.insert("sha256".into(), sha.into());
    f.insert("page".into(), format!("https://github.com/{}/releases/tag/{tag}", feed::REPO).into());
    f.insert("signature_ed25519".into(), sig.into());
    write_feed(out, &f)?;
    println!("wrote {} (version {version})", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key() -> (Ed25519KeyPair, String) {
        let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public = B64.encode(key.public_key().as_ref());
        (key, public)
    }

    /// A temp dir with a 1-byte pkg.exe.
    fn dir(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("feed-sign-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let package = dir.join("pkg.exe");
        std::fs::write(&package, [1u8]).unwrap();
        (dir, package)
    }

    fn via_entry(below: Option<&str>, version: &str) -> Value {
        let mut m = Map::new();
        if let Some(b) = below { m.insert("below".into(), b.into()); }
        m.insert("version".into(), version.into());
        m.insert("url".into(), format!("{}v{version}/old.exe", feed::ASSET_PREFIX).into());
        m.insert("size".into(), 5.into());
        m.insert("sha256".into(), "ab".repeat(32).into());
        Value::Object(m)
    }

    fn write_via(dir: &Path, entries: Vec<Value>) -> PathBuf {
        let p = dir.join("via.json");
        std::fs::write(&p, serde_json::to_string(&Value::Array(entries)).unwrap()).unwrap();
        p
    }

    #[test]
    fn bridge_message_is_the_2_6_0_message() {
        assert_eq!(bridge_message("2.7.1", "AB"), b"TalkNap\n2.7.1\nab".to_vec());
    }

    #[test]
    fn next_writes_a_verified_file() {
        let (d, package) = dir("next");
        let (key, public) = test_key();
        let keys = [public.as_str()];
        let via = write_via(&d, vec![via_entry(Some("2.7.0"), "2.7.0")]);
        let out = d.join("next.json");
        next(&package, "2.7.1", "v2.7.1", "windows", &out, Some(&via), &key, &keys).unwrap();
        let n = Next::parse_verified(&std::fs::read(&out).unwrap(), "windows", &keys).unwrap();
        assert_eq!(n.releases().len(), 2);
        assert_eq!(n.releases()[0].below.as_deref(), Some("2.7.0"));
        assert_eq!(n.releases()[1].url, format!("{}v2.7.1/pkg.exe", feed::ASSET_PREFIX));
        assert_eq!(n.default_release().version, "2.7.1");
        // without --via: just the default
        let out2 = d.join("next2.json");
        next(&package, "2.7.1", "v2.7.1", "macos", &out2, None, &key, &keys).unwrap();
        assert_eq!(Next::parse_verified(&std::fs::read(&out2).unwrap(), "macos", &keys).unwrap().releases().len(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn next_rejects_inconsistent_via_entries() {
        let (d, package) = dir("viaorder");
        let (key, public) = test_key();
        let keys = [public.as_str()];
        let out = d.join("next.json");
        let cases = [
            vec![via_entry(Some("2.7.0"), "2.6.5")],                                  // version below `below`
            vec![via_entry(Some("2.7.1"), "2.7.1")],                                  // not lower than this release
            vec![via_entry(Some("2.7.0"), "2.8.0")],                                  // newer than this release
            vec![via_entry(Some("2.6.0"), "2.6.0"), via_entry(Some("2.6.0"), "2.6.0")], // below not strictly ascending
            vec![via_entry(Some("2.7.0"), "2.7.0"), via_entry(Some("2.6.0"), "2.6.0")], // descending
        ];
        for entries in cases {
            let via = write_via(&d, entries);
            assert!(next(&package, "2.7.1", "v2.7.1", "windows", &out, Some(&via), &key, &keys).is_err());
            assert!(!out.exists());
        }
        let ok = write_via(&d, vec![via_entry(Some("2.6.0"), "2.6.0"), via_entry(Some("2.7.0"), "2.7.0")]);
        next(&package, "2.7.1", "v2.7.1", "windows", &out, Some(&ok), &key, &keys).unwrap();
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn next_rejects_a_bad_via_file() {
        let (d, package) = dir("badvia");
        let (key, public) = test_key();
        let keys = [public.as_str()];
        let out = d.join("next.json");
        let cases = [
            vec![via_entry(None, "2.7.0")],                      // no below
            vec![Value::String("nope".into())],                  // wrong shape
            vec![via_entry(Some("2.7.0"), "not-a-version")],     // bad version
        ];
        for entries in cases {
            let via = write_via(&d, entries);
            assert!(next(&package, "2.7.1", "v2.7.1", "windows", &out, Some(&via), &key, &keys).is_err());
            assert!(!out.exists());
        }
        let mut off = via_entry(Some("2.7.0"), "2.7.0");
        off["url"] = "https://example.com/x.exe".into();
        let mut dots = via_entry(Some("2.7.0"), "2.7.0");
        dots["url"] = format!("{}v2.7.0/../x.exe", feed::ASSET_PREFIX).into();
        for e in [off, dots] {
            let via = write_via(&d, vec![e]);
            assert!(next(&package, "2.7.1", "v2.7.1", "windows", &out, Some(&via), &key, &keys).is_err());
        }
        assert!(next(&package, "2.7.1", "v..2.7.1", "windows", &out, None, &key, &keys).is_err());
        assert!(!out.exists());
        std::fs::write(d.join("via.json"), "{}").unwrap();
        assert!(next(&package, "2.7.1", "v2.7.1", "windows", &out, Some(&d.join("via.json")), &key, &keys).is_err());
        assert!(next(&package, "2.7.1", "v2.7.1", "linux", &out, None, &key, &keys).is_err());
        assert!(!out.exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_tag_must_be_v_plus_version() {
        let (d, package) = dir("tag");
        let (key, public) = test_key();
        let keys = [public.as_str()];
        let out = d.join("out.json");
        assert!(next(&package, "2.7.1", "v2.7.2", "windows", &out, None, &key, &keys).is_err());
        assert!(next(&package, "2.7.1", "2.7.1", "windows", &out, None, &key, &keys).is_err());
        assert!(bridge(&package, "2.7.1", "v2.7.2", &out, &key, &keys).is_err());
        assert!(!out.exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn verify_needs_the_default_package() {
        let (d, package) = dir("verify");
        let (key, public) = test_key();
        let keys = [public.as_str()];
        let out = d.join("next.json");
        next(&package, "2.7.1", "v2.7.1", "windows", &out, None, &key, &keys).unwrap();
        assert_eq!(verify(&out, &package, "windows", &keys), Ok(()));
        assert!(verify(&out, &package, "macos", &keys).is_err());
        let other = d.join("other.exe");
        std::fs::write(&other, [2u8]).unwrap();
        assert!(verify(&out, &other, "windows", &keys).is_err());
        let wrong = ["AAAA"];
        assert!(verify(&out, &package, "windows", &wrong).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn pick_prints_the_rule() {
        let (d, package) = dir("pick");
        let (key, public) = test_key();
        let keys = [public.as_str()];
        let via = write_via(&d, vec![via_entry(Some("2.7.0"), "2.7.0")]);
        let out = d.join("next.json");
        next(&package, "2.7.1", "v2.7.1", "windows", &out, Some(&via), &key, &keys).unwrap();
        assert_eq!(pick(&out, "windows", "2.6.0", &keys).unwrap(), "2.7.0");
        assert_eq!(pick(&out, "windows", "2.7.0", &keys).unwrap(), "2.7.1");
        assert!(pick(&out, "windows", "x", &keys).is_err());
        let n = Next::parse_verified(&std::fs::read(&out).unwrap(), "windows", &keys).unwrap();
        for v in ["2.5.0", "2.6.9", "2.7.0", "3.0"] {
            assert_eq!(pick(&out, "windows", v, &keys).unwrap(), n.choose(&feed::Version::parse(v).unwrap()).version);
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn units_keeps_the_release_signature() {
        let (d, package) = dir("units");
        let (key, public) = test_key();
        let keys = [public.as_str()];
        let out = d.join("next.json");
        next(&package, "2.7.1", "v2.7.1", "windows", &out, None, &key, &keys).unwrap();
        let ids = d.join("ids.txt");
        std::fs::write(&ids, "DAN-abc\nDAN-def\n").unwrap();
        units(&out, "windows", Some(&ids), &key, &keys).unwrap();
        let n = Next::parse_verified(&std::fs::read(&out).unwrap(), "windows", &keys).unwrap();
        assert_eq!(n.verified_units(&keys), Some(vec!["DAN-abc".to_string(), "DAN-def".to_string()]));
        assert_eq!(n.releases().len(), 1);
        // a file that does not verify is not touched
        let before = std::fs::read(&out).unwrap();
        let wrong = ["AAAA"];
        assert!(units(&out, "windows", Some(&ids), &key, &wrong).is_err());
        assert_eq!(std::fs::read(&out).unwrap(), before);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn bridge_feed_matches_the_old_format() {
        let (d, package) = dir("bridge");
        let (key, public) = test_key();
        let keys = [public.as_str()];
        let out = d.join("feed.json");
        bridge(&package, "2.7.1", "v2.7.1", &out, &key, &keys).unwrap();
        let f = read_feed(&out).unwrap();
        assert_eq!(f.keys().map(String::as_str).collect::<Vec<_>>(), ["version", "url", "size", "sha256", "page", "signature_ed25519"]);
        assert_eq!(f["version"], "2.7.1");
        assert_eq!(f["url"], "https://github.com/pandemoniummm/TalkNap/releases/download/v2.7.1/pkg.exe");
        assert_eq!(f["page"], "https://github.com/pandemoniummm/TalkNap/releases/tag/v2.7.1");
        assert_eq!(f["size"], 1);
        let sha = f["sha256"].as_str().unwrap();
        assert!(feed::ed25519_valid(&bridge_message("2.7.1", sha), f["signature_ed25519"].as_str().unwrap(), &keys));
        std::fs::remove_dir_all(d).unwrap();
    }
}
