//! Emu3ds: the 3DS emulators the launcher offers (Azahar, AzaharPlus) and Zakuro. So far what the library needs:
//! which are installed, the player's pick, and which one plays a game. Install and remove come with their modes.

use crate::config;
use crate::game_entry::GameEntry;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Emu3ds {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
    pub exe: &'static str,
    pub native: bool,
    /// The pinned release of our fork: repo, asset, tag and the zip's sha256. None: not offered yet.
    pub repo: Option<&'static str>,
    pub asset: Option<&'static str>,
    pub tag: Option<&'static str>,
    pub sha256: Option<&'static str>,
}

pub const ZAKURO: Emu3ds = Emu3ds { id: "zakuro", name: "3DSrecomp+Zakuro (native, recommended)", short: "3DSrecomp+Zakuro", exe: if cfg!(windows) { "zakuro.exe" } else { "zakuro" }, native: true, repo: None, asset: None, tag: None, sha256: None };
#[cfg(windows)]
pub const ALL: [Emu3ds; 2] = [
    Emu3ds { id: "azaharplus", name: "AzaharPlus-modified (nativeMons)", short: "AzaharPlus", exe: "azahar.exe", native: false, repo: Some("Hailey-Ross/AzaharPlus"), asset: Some("azaharplus-nativemons-windows-x64.zip"), tag: Some("windows-8109394d8"), sha256: Some("c88201f8523f899259f40ef05a30d98ea87ba2032c8d72f1a08a466691a7c8b5") },
    Emu3ds { id: "azahar", name: "Azahar-modified (nativeMons)", short: "Azahar", exe: "azahar.exe", native: false, repo: Some("Hailey-Ross/azahar"), asset: Some("azahar-nativemons-windows-x64.zip"), tag: Some("windows-05b73af5e"), sha256: Some("183ee1076cdf9daad80fb44bab29de222263b90329e77bfa7af0c4f3165d7349") },
];
/// macOS: no nativeMons build of either yet, so neither is offered.
#[cfg(target_os = "macos")]
pub const ALL: [Emu3ds; 2] = [
    Emu3ds { id: "azaharplus", name: "AzaharPlus-modified (nativeMons)", short: "AzaharPlus", exe: "azahar", native: false, repo: Some("Hailey-Ross/AzaharPlus"), asset: None, tag: None, sha256: None },
    Emu3ds { id: "azahar", name: "Azahar-modified (nativeMons)", short: "Azahar", exe: "azahar", native: false, repo: Some("Hailey-Ross/azahar"), asset: None, tag: None, sha256: None },
];
/// Linux: the forks' AppImages, unpacked on install (no FUSE needed); AppRun starts the emulator.
#[cfg(not(any(windows, target_os = "macos")))]
pub const ALL: [Emu3ds; 2] = [
    Emu3ds { id: "azaharplus", name: "AzaharPlus-modified (nativeMons)", short: "AzaharPlus", exe: "AppRun", native: false, repo: Some("Hailey-Ross/AzaharPlus"), asset: Some("azaharplus-nativemons-linux-x64.AppImage"), tag: Some("windows-8109394d8"), sha256: Some("185c418ca5ecea4fcd3fd558268ccb501fe05acbaae9cb2ee19e36a761b48b3d") },
    Emu3ds { id: "azahar", name: "Azahar-modified (nativeMons)", short: "Azahar", exe: "AppRun", native: false, repo: Some("Hailey-Ross/azahar"), asset: Some("azahar-nativemons-linux-x64.AppImage"), tag: Some("windows-05b73af5e"), sha256: Some("693c467519f98e5be661fab9b53c96600b9e643a2e8879f18922e8939ee4d0c6") },
];

impl Emu3ds {
    pub fn dir(&self) -> PathBuf { if self.native { config::zakuro().parent().map(|p| p.to_path_buf()).unwrap_or_default() } else { config::emulators().join(self.id) } }
    pub fn exe_path(&self) -> PathBuf { self.dir().join(self.exe) }
    pub fn installed(&self) -> bool { self.exe_path().is_file() }
    pub fn url(&self) -> String { format!("https://github.com/{}/releases/download/{}/{}", self.repo.unwrap_or(""), self.tag.unwrap_or(""), self.asset.unwrap_or("")) }
    pub fn installed_tag(&self) -> Option<String> { crate::save_sets::read_trim(&self.dir().join("nativemons-tag.txt")) }
    /// The running program's name: an unpacked AppImage's AppRun starts azahar.
    pub fn process(&self) -> &'static str { if self.exe == "AppRun" { "azahar" } else { self.exe.trim_end_matches(".exe") } }
}

pub fn can_download(e: &Emu3ds) -> bool { e.tag.is_some() && e.sha256.is_some() }
/// An emulator's own data folder ("user" beside it in portable mode) survives updates and removal.
const KEPT: [&str; 1] = ["user"];
/// The folders of `dir` an update or a removal keeps: its data, and any the launcher set aside from a run by hand.
fn kept_in(dir: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(dir).ok().into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| KEPT.contains(&n.as_str()) || KEPT.iter().any(|k| n.starts_with(&format!("{}.kept-", k)))).collect()
}
fn kept_dir(e: &Emu3ds, k: &str) -> PathBuf { config::emulators().join(format!("{}-{}", e.id, k.replace(' ', "-").to_lowercase())) }
fn sibling(e: &Emu3ds, suffix: &str) -> PathBuf { PathBuf::from(format!("{}{}", e.dir().display(), suffix)) }
/// Download, check, unpack beside, then swap in. None when done, or why not.
pub fn install(e: &Emu3ds) -> Option<String> {
    let (zip, temp, old) = (sibling(e, ".download.zip"), sibling(e, ".new"), sibling(e, ".old"));
    let r = (|| -> Result<Option<String>, String> {
        let io = |x: std::io::Error| x.to_string();
        // The link to its data goes first, so nothing below can reach the saves through it.
        crate::ctr3ds_saves::unlink(e).map_err(io)?;
        std::fs::create_dir_all(config::emulators()).map_err(io)?;
        crate::net::download_file(&e.url(), &zip, None, &mut |_| {})?;
        let hash = crate::save_guard::hash_of(&zip).to_lowercase();
        if hash != crate::test_hooks::sha(e.sha256.unwrap_or("")) { return Ok(Some("The download wasn't the expected file, so it wasn't used.".into())); }
        if temp.is_dir() { std::fs::remove_dir_all(&temp).map_err(io)?; }
        if e.asset.is_some_and(|a| a.ends_with(".AppImage")) { unpack_appimage(&zip, &temp)?; } else { crate::zips::extract_all(&zip.to_string_lossy(), &temp)?; }
        // The zip holds one folder (azahar\) with the program inside; an AppImage unpacks to squashfs-root.
        let entries: Vec<PathBuf> = std::fs::read_dir(&temp).map_err(io)?.flatten().map(|d| d.path()).collect();
        let dirs: Vec<&PathBuf> = entries.iter().filter(|p| p.is_dir()).collect();
        let top = if dirs.len() == 1 && entries.len() == 1 { dirs[0].clone() } else { temp.clone() };
        if !top.join(e.exe).is_file() { return Ok(Some(format!("The download was missing {}.", e.exe))); }
        std::fs::write(top.join("nativemons-tag.txt"), e.tag.unwrap_or("")).map_err(io)?;
        // A swap cut short left the whole emulator, its data folder too, in .old.
        if old.is_dir() && !e.dir().is_dir() { std::fs::rename(&old, e.dir()).map_err(io)?; }
        if old.is_dir() {
            for k in kept_in(&old) { if !e.dir().join(&k).exists() { std::fs::rename(old.join(&k), e.dir().join(&k)).map_err(io)?; } }
            std::fs::remove_dir_all(&old).map_err(io)?;
        }
        if e.dir().is_dir() { std::fs::rename(e.dir(), &old).map_err(io)?; }
        if let Err(x) = std::fs::rename(&top, e.dir()) {
            if old.is_dir() { let _ = std::fs::rename(&old, e.dir()); }
            return Err(io(x));
        }
        for k in kept_in(&old) { std::fs::rename(old.join(&k), e.dir().join(&k)).map_err(io)?; }
        if old.is_dir() { std::fs::remove_dir_all(&old).map_err(io)?; }
        // Data kept from an earlier Remove comes back.
        for k in KEPT { if kept_dir(e, k).is_dir() && !e.dir().join(k).is_dir() { std::fs::rename(kept_dir(e, k), e.dir().join(k)).map_err(io)?; } }
        Ok(None)
    })();
    let _ = std::fs::remove_file(&zip);
    if temp.is_dir() { let _ = std::fs::remove_dir_all(&temp); }
    match r { Ok(x) => x, Err(x) => Some(format!("{} couldn't be installed: {}", e.short, x)) }
}
/// An AppImage's files, by its own --appimage-extract (no FUSE needed), into `to`/squashfs-root.
fn unpack_appimage(file: &std::path::Path, to: &std::path::Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).map_err(|x| x.to_string())?;
    }
    std::fs::create_dir_all(to).map_err(|x| x.to_string())?;
    let out = std::process::Command::new(file).arg("--appimage-extract").current_dir(to).stdout(std::process::Stdio::null()).output().map_err(|x| x.to_string())?;
    if !out.status.success() || !to.join("squashfs-root").is_dir() { return Err(format!("it didn't unpack ({})", String::from_utf8_lossy(&out.stderr).trim())); }
    Ok(())
}
/// Deletes the program; its own data folder is kept, beside the others, for a later install.
pub fn remove(e: &Emu3ds) -> Option<String> {
    let r = (|| -> std::io::Result<()> {
        if !e.dir().is_dir() { return Ok(()); }
        crate::ctr3ds_saves::unlink(e)?;
        for k in kept_in(&e.dir()) {
            let (from, to) = (e.dir().join(&k), kept_dir(e, &k));
            if from.is_dir() && !to.is_dir() { std::fs::rename(&from, &to)?; }
        }
        std::fs::remove_dir_all(e.dir())?;
        // A removed emulator stops being the pick, so the next install becomes it.
        if config::read("3ds-emulator.txt", "") == e.id { config::write("3ds-emulator.txt", ""); }
        Ok(())
    })();
    r.err().map(|x| x.to_string())
}

/// Only this emulator's own program blocks replacing its folder; other games and background jobs don't.
pub fn running(e: &Emu3ds) -> bool {
    let name = e.process();
    let dir = format!("{}{}", e.dir().display(), std::path::MAIN_SEPARATOR).to_lowercase();
    crate::proc::by_name(&crate::proc::processes(), name).iter().any(|p| p.exe.as_ref().is_none_or(|x| x.to_lowercase().starts_with(&dir)))
}

pub fn enabled() -> bool { config::read("3ds-games.txt", "off") == "on" }
pub fn default() -> Option<Emu3ds> {
    let id = config::read("3ds-emulator.txt", "");
    ALL.iter().copied().find(|e| e.id == id && e.installed()).or_else(|| ALL.iter().copied().find(|e| e.installed()))
}
pub fn plus() -> Emu3ds { ALL[0] }
/// An encrypted dump goes to AzaharPlus, whichever is picked: Azahar can't open it.
pub fn for_game(g: Option<&GameEntry>) -> Option<Emu3ds> {
    let d = default();
    match g {
        Some(g) if g.ctr_encrypted && d != Some(plus()) => if plus().installed() { Some(plus()) } else { None },
        _ => d,
    }
}
