//! Finds the player's launchers, then installs or updates "Psychos Edition": the server's
//! mods, the Psychos mod and a Fabric version entry. It only removes files it installed.

use serde_json::{json, Value};
use sha2::{Digest, Sha512};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const MODS_URL: &str = "https://psychos-mods.aksisonline.com/mods.json";
const EDITION_JAR: &[u8] = include_bytes!("../assets/psychos-edition.jar");
const EDITION_FILE: &str = "psychos-edition-1.0.0.jar";
const STATE_FILE: &str = "psychos-installed.json";
/// The embedded title-screen mod runs on these Minecraft versions only
const EDITION_MC: &str = "26.4";

/// What we put into one folder.
#[derive(Default, Debug, PartialEq)]
pub struct Installed {
    /// 0 when the pack number is not known (0.2.x installs, imported .mrpack)
    pub pack: u64,
    pub files: Vec<String>,
}

pub fn installed(dir: &Path) -> Option<Installed> {
    let state: Option<Value> = fs::read(dir.join(STATE_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let names = |v: &Value| v.as_array().map(|a| a.iter().filter_map(|f| f.as_str().map(str::to_string)).collect()).unwrap_or_default();
    match state {
        // 0.2.x wrote just the list of files
        Some(v) if v.is_array() => Some(Installed { pack: 0, files: names(&v) }),
        Some(v) => Some(Installed { pack: v["pack"].as_u64().unwrap_or(0), files: names(&v["files"]) }),
        None => {
            let entries = fs::read_dir(dir.join("mods")).ok()?;
            let imported = entries.flatten().any(|e| e.file_name().to_string_lossy().starts_with("psychos-edition"));
            imported.then(Installed::default)
        }
    }
}

/// The pack the server wants players to have.
#[derive(Clone)]
pub struct Manifest {
    pub pack: u64,
    pub minecraft: String,
    /// What changed in this pack, for showing to the player
    pub changes: String,
    value: Value,
}

pub fn latest(url: &str) -> Result<Manifest, String> {
    let value: Value = serde_json::from_slice(&download(url, 1 << 20)?).map_err(|_| "The mod list is not readable".to_string())?;
    let changes = value["history"][0]["changes"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    Ok(Manifest { pack: value["pack"].as_u64().unwrap_or(0), minecraft: value["minecraft"].as_str().unwrap_or_default().to_string(), changes, value })
}

/// Folders that have the pack but not this version of it.
pub fn outdated(targets: &[Target], pack: u64) -> Vec<Target> {
    let old = |t: &&Target| installed(&t.dir).is_some_and(|i| i.pack != pack || i.files.iter().any(|f| !t.dir.join("mods").join(f).is_file()));
    targets.iter().filter(old).cloned().collect()
}

/// Folders installed into before, so that ones chosen by hand are not forgotten.
fn folders_file() -> PathBuf {
    base_dirs().1.join("psychos/folders.json")
}

fn remembered(file: &Path) -> Vec<Target> {
    let list: Vec<Value> = fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    list.iter()
        .filter_map(|v| Some(Target { label: v["label"].as_str()?.into(), dir: v["dir"].as_str()?.into(), launcher: v["launcher"].as_bool()?, selected: true }))
        .filter(|t| t.dir.is_dir())
        .collect()
}

fn remember(file: &Path, targets: &[Target]) {
    let mut all = remembered(file);
    all.retain(|a| !targets.iter().any(|t| t.dir == a.dir));
    all.extend_from_slice(targets);
    let list: Vec<Value> = all.iter().map(|t| json!({"label": t.label, "dir": t.dir.to_string_lossy(), "launcher": t.launcher})).collect();
    if let Some(parent) = file.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(file, json!(list).to_string());
}

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub label: String,
    pub dir: PathBuf,
    /// Official launcher or TLauncher: also gets the "Psychos Edition" version
    pub launcher: bool,
    pub selected: bool,
}

/// Where each system keeps application data, and the user's home.
fn base_dirs() -> (PathBuf, PathBuf) {
    let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default());
    let data = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| home.join("AppData/Roaming"))
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else {
        home.join(".local/share")
    };
    (home, data)
}

pub fn detect() -> Vec<Target> {
    let (home, data) = base_dirs();
    let mut found = detect_in(&home, &data);
    for t in remembered(&folders_file()) {
        if !found.iter().any(|f| f.dir == t.dir) {
            found.push(t);
        }
    }
    // Once something is installed, tick exactly those
    if found.iter().any(|t| installed(&t.dir).is_some()) {
        for t in &mut found {
            t.selected = installed(&t.dir).is_some();
        }
    }
    found
}

fn detect_in(home: &Path, data: &Path) -> Vec<Target> {
    let minecraft = if cfg!(windows) {
        data.join(".minecraft")
    } else if cfg!(target_os = "macos") {
        data.join("minecraft")
    } else {
        home.join(".minecraft")
    };
    let mut found = Vec::new();
    let official = ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"].iter().any(|f| minecraft.join(f).is_file());

    let tl_config = if cfg!(windows) {
        data.join(".tlauncher")
    } else if cfg!(target_os = "macos") {
        data.join("tlauncher")
    } else {
        home.join(".tlauncher")
    };
    let tlauncher = tl_config.is_dir() || minecraft.join("TlauncherProfiles.json").is_file();
    // TLauncher may keep the game somewhere else
    let tl_dir = fs::read_to_string(tl_config.join("tlauncher-2.0.properties"))
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("minecraft.gamedir=").map(unescape)))
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| minecraft.clone());

    let mut add = |label: &str, dir: PathBuf, launcher: bool| found.push(Target { label: label.into(), dir, launcher, selected: launcher });
    match (official, tlauncher) {
        (true, true) if tl_dir == minecraft => add("Official launcher + TLauncher", minecraft.clone(), true),
        (true, true) => {
            add("Official launcher", minecraft.clone(), true);
            add("TLauncher", tl_dir, true);
        }
        (true, false) => add("Official launcher", minecraft.clone(), true),
        (false, true) => add("TLauncher", tl_dir, true),
        (false, false) => {}
    }
    if let Ok(entries) = fs::read_dir(data.join("ModrinthApp/profiles")) {
        let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for d in dirs {
            let name = d.file_name().unwrap_or_default().to_string_lossy().into_owned();
            add(&format!("Modrinth app: {name}"), d, false);
        }
    }
    found
}

/// Java ".properties" escapes, as used for Windows paths (C\:\\Games).
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.trim().chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            c => out.push(c),
        }
    }
    out
}

struct Jar {
    id: String,
    file: String,
    data: Vec<u8>,
}

fn download(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let resp = ureq::get(url).set("User-Agent", "psychos-app").timeout(std::time::Duration::from_secs(120)).call().map_err(|e| format!("Download failed: {e}"))?;
    let mut data = Vec::new();
    resp.into_reader().take(limit).read_to_end(&mut data).map_err(|e| e.to_string())?;
    Ok(data)
}

fn safe_name(name: &str) -> bool {
    name.ends_with(".jar") && !name.starts_with('.') && !name.contains(['/', '\\', ':'])
}

fn hex(data: &[u8]) -> String {
    Sha512::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// The mod id inside a jar, if it is a Fabric mod.
fn mod_id(path: &Path) -> Option<String> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).ok()?).ok()?;
    let mut text = String::new();
    zip.by_name("fabric.mod.json").ok()?.take(1 << 20).read_to_string(&mut text).ok()?;
    // Some mods put raw line breaks inside strings, which strict JSON refuses
    let cleaned: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    serde_json::from_str::<Value>(&cleaned).ok()?["id"].as_str().map(str::to_string)
}

fn write_file(path: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(data))
        .and_then(|()| fs::rename(&tmp, path))
        .map_err(|e| format!("Cannot write {}: {e}. Close Minecraft and try again.", path.display()))
}

/// Download everything first, then change the player's folders.
pub fn install(targets: &[Target], manifest_url: &str, progress: &dyn Fn(String)) -> Result<String, String> {
    if targets.is_empty() {
        return Err("Pick at least one place to install.".into());
    }
    progress("Asking the server which mods you need…".into());
    let wanted_pack = latest(manifest_url)?;
    let (pack, manifest) = (wanted_pack.pack, wanted_pack.value);
    let (mc, loader) = (manifest["minecraft"].as_str().unwrap_or_default(), manifest["loader"].as_str().unwrap_or_default());
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c));
    if !plain(mc) || !plain(loader) {
        return Err("The mod list is incomplete".into());
    }
    let mut wanted = Vec::new();
    if mc == EDITION_MC || mc.starts_with(&format!("{EDITION_MC}.")) {
        wanted.push(Jar { id: "psychos-edition".into(), file: EDITION_FILE.into(), data: EDITION_JAR.to_vec() });
    }
    for m in manifest["mods"].as_array().ok_or("The mod list is incomplete")? {
        let get = |k: &str| m[k].as_str().unwrap_or_default().to_string();
        let (id, file, url) = (get("id"), get("file"), get("url"));
        if !safe_name(&file) || !url.starts_with("https://cdn.modrinth.com/") {
            return Err(format!("Refusing an unexpected download: {file}"));
        }
        progress(format!("Downloading {}…", get("name")));
        let data = download(&url, 200 << 20)?;
        if hex(&data) != get("sha512") {
            return Err(format!("{file} arrived damaged. Try again."));
        }
        wanted.push(Jar { id, file, data });
    }

    let mut others = 0;
    for t in targets {
        progress(format!("Installing into {}…", t.label));
        others += install_mods(&t.dir, pack, &wanted)?;
        if t.launcher {
            let id = format!("Psychos-Edition-{mc}");
            let url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc}/{loader}/profile/json");
            let mut version: Value = serde_json::from_slice(&download(&url, 1 << 20)?).map_err(|_| "Fabric's answer is not readable".to_string())?;
            install_version(&t.dir, &id, &mut version)?;
        }
    }
    let mut done = format!("Pack {pack} installed. Restart your launcher and pick \"Psychos-Edition-{mc}\".");
    if targets.iter().any(|t| !t.launcher) {
        done += &format!(" In the Modrinth app, use a Fabric {mc} instance.");
    }
    if others > 0 {
        done += &format!(" {others} other mod(s) of yours are in the mods folder; if the game crashes, move them out.");
    }
    remember(&folders_file(), targets);
    Ok(done)
}

/// Returns how many mods that are not ours remain in the folder.
fn install_mods(dir: &Path, pack: u64, wanted: &[Jar]) -> Result<usize, String> {
    let mods = dir.join("mods");
    fs::create_dir_all(&mods).map_err(|e| format!("Cannot create {}: {e}", mods.display()))?;
    let before = installed(dir).unwrap_or_default().files;
    // Old versions that we installed earlier
    for old in before.iter().filter(|f| safe_name(f) && !wanted.iter().any(|w| &w.file == *f)) {
        match fs::remove_file(mods.join(old)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("Cannot remove {old}: {e}. Close Minecraft and try again.")),
            _ => {}
        }
    }
    // The player's own copy of a mod we install would clash: move it aside, never delete
    let mut others = 0;
    for entry in fs::read_dir(&mods).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".jar") || wanted.iter().any(|w| w.file == name) {
            continue;
        }
        if mod_id(&entry.path()).is_some_and(|id| wanted.iter().any(|w| w.id == id)) {
            let aside = dir.join("mods-moved-by-psychos");
            fs::create_dir_all(&aside).and_then(|()| fs::rename(entry.path(), aside.join(&name))).map_err(|e| format!("Cannot move {name}: {e}"))?;
        } else {
            others += 1;
        }
    }
    for w in wanted {
        write_file(&mods.join(&w.file), &w.data)?;
    }
    let names: Vec<&str> = wanted.iter().map(|w| w.file.as_str()).collect();
    write_file(&dir.join(STATE_FILE), json!({"pack": pack, "files": names}).to_string().as_bytes())?;
    Ok(others)
}

/// A version entry both the official launcher and TLauncher can start.
fn install_version(dir: &Path, id: &str, version: &mut Value) -> Result<(), String> {
    version["id"] = json!(id);
    let folder = dir.join("versions").join(id);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    write_file(&folder.join(format!("{id}.json")), version.to_string().as_bytes())?;
    // The official launcher also needs a profile to show it
    for name in ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"] {
        let path = dir.join(name);
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(mut profiles) = serde_json::from_slice::<Value>(&bytes) else { continue };
        if !profiles["profiles"].is_object() {
            continue;
        }
        profiles["profiles"]["psychos-edition"] = json!({"name": "Psychos Edition", "type": "custom", "lastVersionId": id, "icon": "Grass"});
        write_file(&path.with_extension("json.before-psychos"), &bytes)?;
        write_file(&path, serde_json::to_string_pretty(&profiles).map_err(|e| e.to_string())?.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("psychos-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn refuses_odd_names() {
        assert!(safe_name("a-1.0+26.4.jar"));
        for bad in ["../a.jar", "a\\b.jar", ".hidden.jar", "a.exe", "c:a.jar"] {
            assert!(!safe_name(bad), "{bad}");
        }
    }

    #[test]
    fn keeps_player_mods_and_replaces_only_ours() {
        let dir = temp("mods");
        let mods = dir.join("mods");
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join("my-own.jar"), b"not a zip").unwrap();
        fs::write(mods.join("old-ours.jar"), b"x").unwrap();
        fs::write(dir.join(STATE_FILE), r#"["old-ours.jar"]"#).unwrap();
        let others = install_mods(&dir, 3, &[Jar { id: "new".into(), file: "new.jar".into(), data: b"y".to_vec() }]).unwrap();
        assert_eq!(others, 1);
        assert!(mods.join("my-own.jar").exists() && mods.join("new.jar").exists());
        assert!(!mods.join("old-ours.jar").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn knows_when_a_folder_is_behind() {
        let dir = temp("behind");
        let t = [Target { label: "x".into(), dir: dir.clone(), launcher: false, selected: true }];
        assert!(outdated(&t, 2).is_empty(), "never installed");
        install_mods(&dir, 2, &[Jar { id: "a".into(), file: "a.jar".into(), data: b"y".to_vec() }]).unwrap();
        assert_eq!(installed(&dir), Some(Installed { pack: 2, files: vec!["a.jar".into()] }));
        assert!(outdated(&t, 2).is_empty());
        assert_eq!(outdated(&t, 3).len(), 1);
        fs::remove_file(dir.join("mods/a.jar")).unwrap();
        assert_eq!(outdated(&t, 2).len(), 1, "a mod went missing");
        // the 0.2.x state file is only a list
        fs::write(dir.join(STATE_FILE), r#"["a.jar"]"#).unwrap();
        assert_eq!(installed(&dir).unwrap().pack, 0);
        let list = dir.join("folders.json");
        remember(&list, &t);
        remember(&list, &t);
        assert_eq!(remembered(&list), t.to_vec());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn adds_version_and_profile() {
        let dir = temp("version");
        fs::write(dir.join("launcher_profiles.json"), r#"{"profiles":{"mine":{"name":"x"}}}"#).unwrap();
        install_version(&dir, "Psychos-Edition-26.4", &mut json!({"inheritsFrom": "26.4"})).unwrap();
        let p: Value = serde_json::from_slice(&fs::read(dir.join("launcher_profiles.json")).unwrap()).unwrap();
        assert_eq!(p["profiles"]["psychos-edition"]["lastVersionId"], "Psychos-Edition-26.4");
        assert_eq!(p["profiles"]["mine"]["name"], "x");
        assert!(dir.join("versions/Psychos-Edition-26.4/Psychos-Edition-26.4.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
