//! `byp self-update`: puts the newest published byp in place of this one.

use crate::directory::{newer, read};
use crate::ops::{Done, Options};
use crate::package::hex;
use crate::store::Config;
use crate::ui::{Dot, Ui};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

const MAX_PROGRAM: u64 = 100 << 20;

/// The public key of the releases. As long as that file is empty, releases are not signed and only the checksum counts.
/// docs/releasing.md says how it is made.
const KEY: &str = include_str!("../release-key.pub");

/// Whether the list of checksums carries the signature of this key. Without a key there is nothing to check.
fn signed(key: &str, sums: &[u8], signature: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<bool, String> {
    let body: String = key.lines().filter(|l| !l.starts_with("-----")).map(str::trim).collect();
    if body.is_empty() {
        return Ok(false);
    }
    // The last 65 bytes of such a key are the point, the rest only says which kind it is.
    let der = base64(&body).filter(|d| d.len() == 91 && d[26] == 4).ok_or("This byp was built with a key it cannot read. Get it again from the project's page.")?;
    let signature = signature().map_err(|why| format!("The release has no signature byp could check, so nothing was changed. {why}"))?;
    let key = ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_ASN1, &der[26..]);
    key.verify(sums, &signature).map(|()| true).map_err(|_| "The release is not signed by the makers of byp. Nothing was changed. Do not install it from there.".into())
}

fn base64(text: &str) -> Option<Vec<u8>> {
    const ALL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut bits, mut held) = (Vec::new(), 0u32, 0u32);
    for c in text.bytes().take_while(|c| *c != b'=') {
        held = held << 6 | u32::try_from(ALL.iter().position(|a| *a == c)?).ok()?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits & 0xff) as u8);
        }
    }
    Some(out)
}

/// The published file for this machine.
fn file() -> Result<&'static str, String> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Ok("byp-linux-x86_64"),
        ("linux", "aarch64") => Ok("byp-linux-aarch64"),
        ("windows", "x86_64") => Ok("byp-windows-x86_64.exe"),
        (os, arch) => Err(format!("There is no published byp for {os} on {arch}. Build it from the source.")),
    }
}

/// The checksum of one file, from the lines `sha256sum` writes.
/// The first line of the list, `# byp 0.3.0`: what it is a list of. Signed with the rest, so an old release or one of
/// another program cannot be passed off as the newest.
fn named(sums: &str, must: bool) -> Result<Option<String>, String> {
    let Some(line) = sums.lines().next().and_then(|l| l.strip_prefix("# ")) else {
        return if must { Err("The release does not say which version it is. Nothing was changed.".into()) } else { Ok(None) };
    };
    match line.trim().split_once(' ') {
        Some(("byp", version)) if semver::Version::parse(version).is_ok() => Ok(Some(version.into())),
        _ => Err("The release is not one of byp. Nothing was changed.".into()),
    }
}

fn wanted(sums: &str, file: &str) -> Option<String> {
    sums.lines().filter_map(|l| l.split_once(' ')).find(|(_, name)| name.trim_start_matches([' ', '*']).trim_end() == file).map(|(sum, _)| sum.to_lowercase()).filter(|s| s.len() == 64)
}

fn beside(program: &Path, ending: &str) -> PathBuf {
    let mut name = program.file_name().unwrap_or_default().to_os_string();
    name.push(ending);
    program.with_file_name(name)
}

/// Asks a program for its version, which also proves that it runs here.
fn version_of(program: &Path) -> Option<String> {
    let said = Command::new(program).arg("version").output().ok().filter(|o| o.status.success())?;
    String::from_utf8(said.stdout).ok()?.trim().strip_prefix("byp ").map(str::to_string)
}

pub fn run(ui: &mut Ui, config: &Config, options: &Options) -> Done {
    let mine = env!("CARGO_PKG_VERSION");
    let from = std::env::var("BYP_BASE").ok().or_else(|| config.source.clone()).ok_or("byp does not know where it came from, because it was not installed with the install line. Get the newest file the way you got this one.")?;
    let from = from.trim_end_matches('/');
    let file = file()?;
    let program = std::env::current_exe().and_then(std::fs::canonicalize).map_err(|e| format!("byp cannot find its own file: {e}."))?;
    ui.busy("Asking for the newest byp");
    let sums = read(&format!("{from}/SHA256SUMS"), 1 << 20)?;
    let signed = signed(KEY, &sums, || read(&format!("{from}/SHA256SUMS.sig"), 1 << 10))?;
    let want = wanted(&String::from_utf8_lossy(&sums), file).ok_or_else(|| format!("{from} does not offer {file}. Nothing was changed."))?;
    let offered = named(&String::from_utf8_lossy(&sums), signed)?;
    if let Some(version) = offered.as_ref().filter(|v| newer(mine, v)) {
        return Err(format!("{from} offers byp {version}, which is older than this one, {mine}. Nothing was changed."));
    }
    let same = std::fs::read(&program).is_ok_and(|now| hex(&Sha256::digest(&now)) == want);
    if same {
        ui.line(&ui.bold(&format!("byp {mine} is the newest.")));
        return Ok(json!({"version": mine, "changed": false}));
    }
    if options.dry_run {
        ui.line(&format!("There is {} at {from}. It would replace this one, {mine}. Nothing was downloaded or changed.", offered.as_ref().map_or("another byp".to_string(), |v| format!("byp {v}"))));
        return Ok(json!({"version": offered, "changed": false, "available": true, "signed": signed}));
    }
    ui.busy("Downloading");
    let bytes = read(&format!("{from}/{file}"), MAX_PROGRAM)?;
    if hex(&Sha256::digest(&bytes)) != want {
        return Err("The download is not the published file. Nothing was changed. Try again.".into());
    }
    // Windows only starts what ends in .exe.
    let new = beside(&program, if cfg!(windows) { ".new.exe" } else { ".new" });
    let clean = |why: String| {
        let _ = std::fs::remove_file(&new);
        why
    };
    crate::store::replace(&new, &bytes, 0o755).map_err(|e| clean(format!("{} cannot be written: {e}. Nothing was changed. Run byp with sudo.", new.display())))?;
    // Run it before it takes the place of one that works.
    let version = version_of(&new).ok_or_else(|| clean("The new byp does not run on this machine. Nothing was changed.".into()))?;
    if newer(mine, &version) {
        return Err(clean(format!("{from} offers byp {version}, which is older than this one, {mine}. Nothing was changed.")));
    }
    put(&new, &program).map_err(|e| clean(format!("{} cannot be replaced: {e}. Nothing was changed. Run byp with sudo.", program.display())))?;
    ui.step(Dot::Good, "byp", &format!("{mine} to {version}"));
    ui.line("Restore points and settings stay. Its section in the panel is brought up to date with byp admin.");
    Ok(json!({"version": version, "previous": mine, "changed": true}))
}

#[cfg(not(windows))]
fn put(new: &Path, program: &Path) -> std::io::Result<()> {
    std::fs::rename(new, program)
}

/// Windows does not let go of a running program, but it can be given another name.
#[cfg(windows)]
fn put(new: &Path, program: &Path) -> std::io::Result<()> {
    let old = beside(program, ".old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(program, &old)?;
    std::fs::rename(new, program).inspect_err(|_| {
        let _ = std::fs::rename(&old, program);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The published example of RFC 6979, A.2.5: P-256, SHA-256, the message "sample".
    #[test]
    fn a_signature_is_checked() {
        let key = "-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEYP7UuiVanTHJYet0xjVtaMBJuJI7\nYfps5mliLmDyn7Z5A/4QCLi8maQa6elWKLxk8vGyDC1+n1F3o8KU1EYimQ==\n-----END PUBLIC KEY-----\n";
        let sign = |hex: &str| (0..hex.len()).step_by(2).map(|n| u8::from_str_radix(&hex[n..n + 2], 16).unwrap()).collect::<Vec<u8>>();
        let good = sign("3046022100efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716022100f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8");
        assert_eq!(signed(key, b"sample", || Ok(good.clone())), Ok(true));
        assert!(signed(key, b"sample ", || Ok(good.clone())).unwrap_err().contains("not signed by"));
        assert!(signed(key, b"sample", || Err("404".into())).unwrap_err().contains("no signature"));
        assert!(signed("nonsense", b"sample", || Ok(good.clone())).unwrap_err().contains("cannot read"));
        assert_eq!(signed("", b"sample", || panic!("nothing is asked for")), Ok(false));
    }

    #[test]
    fn a_release_says_what_it_is() {
        assert_eq!(named("# byp 0.3.0\n00  byp-x\n", true), Ok(Some("0.3.0".into())));
        assert_eq!(named("00  byp-x\n", false), Ok(None));
        for wrong in ["# node 0.3.0\n", "# byp\n", "# byp new\n", "00  byp-x\n", ""] {
            assert!(named(wrong, true).is_err(), "{wrong}");
        }
        assert!(named("# node 0.3.0\n", false).is_err());
    }

    #[test]
    fn the_key_of_the_releases_is_empty_or_good() {
        assert!(KEY.trim().is_empty() || signed(KEY, b"", || Ok(Vec::new())).unwrap_err().contains("not signed by"));
    }

    #[test]
    fn reads_the_checksums() {
        let (a, b) = ("a".repeat(64), "B".repeat(64));
        let sums = format!("{a}  byp-linux-x86_64\n{b} *byp-windows-x86_64.exe\r\nshort  byp-linux-aarch64\n");
        assert_eq!(wanted(&sums, "byp-linux-x86_64"), Some(a));
        assert_eq!(wanted(&sums, "byp-windows-x86_64.exe"), Some("b".repeat(64)));
        assert!(wanted(&sums, "byp-linux-aarch64").is_none() && wanted(&sums, "byp-linux").is_none());
    }

    #[test]
    fn replaces_a_file_in_one_step() {
        let folder = std::env::temp_dir().join(format!("byp-renew-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (new, program) = (folder.join("byp.new.exe"), folder.join("byp"));
        std::fs::write(&new, "new").unwrap();
        std::fs::write(&program, "old").unwrap();
        put(&new, &program).unwrap();
        assert_eq!(std::fs::read_to_string(&program).unwrap(), "new");
        assert!(!new.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
