//! winget deletes a zip package's whole folder when it updates or uninstalls it, saves and all. Started from there, the
//! launcher sets itself up in a folder of its own and runs, and updates itself, from that one.

use std::path::{Path, PathBuf};

const EXE: &str = "NativeMonsLauncher.exe";

/// Starts the launcher's own copy, made the first time. Some(exit code) when this one is done; None: carry on here.
pub fn start_own_copy(args: &[String]) -> Option<i32> {
    // winget's nativemons command can be a link to the program: its real place counts.
    let here = std::env::current_exe().ok()?.canonicalize().ok()?.parent()?.to_path_buf();
    if !crate::updater::winget_folder(&here) { return None; }
    let own = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("nativeMons");
    if !own.join(EXE).is_file() {
        if let Err(e) = set_up(&here, &own) { eprintln!("nativemons: {} could not be set up: {}", own.display(), e); return None; }
    }
    let mut run = std::process::Command::new(own.join(EXE)).args(args).spawn().ok()?;
    // A command-line mode's caller waits for its result; a window doesn't need this one.
    if args.is_empty() || args[0] == "--game" { return Some(0); }
    Some(run.wait().ok().and_then(|s| s.code()).unwrap_or(1))
}

/// Everything in `from`, with the program last: it being there means the copy is whole. What `to` already has stays.
fn set_up(from: &Path, to: &Path) -> std::io::Result<()> {
    put(from, to, true)?;
    one(&from.join(EXE), &to.join(EXE))
}
fn put(from: &Path, to: &Path, top: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() { put(&e.path(), &t, false)?; continue; }
        // winget's own "nativemons.exe" beside the program is a second name for it.
        if top && e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) { continue; }
        one(&e.path(), &t)?;
    }
    Ok(())
}
/// A hard link (no extra space, and it outlives winget's), else a copy.
fn one(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() || std::fs::hard_link(from, to).is_ok() { return Ok(()); }
    let part = to.with_extension("part");
    std::fs::copy(from, &part)?;
    std::fs::rename(&part, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn its_own_copy_outlives_wingets() {
        let d = std::env::temp_dir().join(format!("nm-winget-{}", std::process::id()));
        let (from, to) = (d.join("pkg"), d.join("own"));
        std::fs::create_dir_all(from.join("engines").join("a")).unwrap();
        for (f, t) in [(EXE, "program"), ("nativemons.exe", "program"), ("games.json", "{}"), ("engines/a/a.exe", "engine")] { std::fs::write(from.join(f), t).unwrap(); }
        // A save left from before stays as it is.
        std::fs::create_dir_all(to.join("state")).unwrap();
        std::fs::write(to.join("state").join("x.sav"), "save").unwrap();
        set_up(&from, &to).unwrap();
        std::fs::remove_dir_all(&from).unwrap();
        let read = |f: &str| std::fs::read_to_string(to.join(f)).unwrap();
        assert_eq!((read(EXE), read("games.json"), read("engines/a/a.exe"), read("state/x.sav")), ("program".into(), "{}".into(), "engine".into(), "save".into()));
        assert!(!to.join("nativemons.exe").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
