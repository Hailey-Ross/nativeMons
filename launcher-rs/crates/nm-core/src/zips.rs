//! Zip extraction as System.IO.Compression does it: each file keeps its entry's time (DOS time, read as local).
//! Also .NET's wording for a missing file, where the C# shows an exception's message.

use chrono::TimeZone;
use std::io::{Read, Seek};
use std::path::Path;

fn entry_time(e: &zip::read::ZipFile<'_>) -> Option<std::time::SystemTime> {
    let t = e.last_modified();
    let local = chrono::Local.with_ymd_and_hms(t.year() as i32, t.month() as u32, t.day() as u32, t.hour() as u32, t.minute() as u32, t.second() as u32).earliest()?;
    Some(std::time::SystemTime::from(local))
}
/// ExtractToFile: the entry's bytes, then its time on the file.
pub fn extract_entry<R: Read + Seek>(archive: &mut zip::ZipArchive<R>, i: usize, to: &Path) -> Result<(), String> {
    let mut e = archive.by_index(i).map_err(|x| x.to_string())?;
    // A stored link (macOS app bundles keep their frameworks' Versions/Current as links): made again as a link.
    #[cfg(unix)]
    if e.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
        let mut target = String::new();
        e.read_to_string(&mut target).map_err(|x| x.to_string())?;
        let _ = std::fs::remove_file(to);
        return std::os::unix::fs::symlink(target, to).map_err(|x| x.to_string());
    }
    let when = entry_time(&e);
    let mut out = std::fs::File::create(to).map_err(|x| x.to_string())?;
    std::io::copy(&mut e, &mut out).map_err(|x| x.to_string())?;
    if let Some(w) = when { let _ = out.set_modified(w); }
    // Programs stay runnable: the entry's Unix mode, when the zip was made on Linux.
    #[cfg(unix)]
    if let Some(m) = e.unix_mode() {
        use std::os::unix::fs::PermissionsExt;
        out.set_permissions(std::fs::Permissions::from_mode(m & 0o777)).map_err(|x| x.to_string())?;
    }
    Ok(())
}
/// ExtractToDirectory: every entry under `to`, folders made as needed.
pub fn extract_all(zip: &str, to: &Path) -> Result<(), String> {
    let mut a = zip::ZipArchive::new(std::fs::File::open(zip).map_err(|x| missing(&x, zip))?).map_err(|x| x.to_string())?;
    for i in 0..a.len() {
        let (name, dir) = {
            let e = a.by_index(i).map_err(|x| x.to_string())?;
            (e.enclosed_name().map(|p| p.to_path_buf()), e.is_dir())
        };
        let Some(name) = name else { continue };
        let target = to.join(name);
        if dir { std::fs::create_dir_all(&target).map_err(|x| x.to_string())?; continue; }
        if let Some(p) = target.parent() { std::fs::create_dir_all(p).map_err(|x| x.to_string())?; }
        extract_entry(&mut a, i, &target)?;
    }
    Ok(())
}
/// An io error in .NET's words when it's a missing file ("Could not find file '<full path>'.").
pub fn missing(e: &std::io::Error, path: &str) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        let full = crate::paths::full_path(Path::new(path));
        let parent_ok = full.parent().is_none_or(|p| p.is_dir());
        if parent_ok { format!("Could not find file '{}'.", full.display()) } else { format!("Could not find a part of the path '{}'.", full.display()) }
    } else {
        e.to_string()
    }
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn programs_stay_runnable() {
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("nm-zips-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        w.start_file("prog", zip::write::FileOptions::default().unix_permissions(0o755)).unwrap();
        w.write_all(b"#!/bin/sh\n").unwrap();
        w.start_file("data.txt", zip::write::FileOptions::default().unix_permissions(0o644)).unwrap();
        w.write_all(b"x").unwrap();
        let mut a = zip::ZipArchive::new(w.finish().unwrap()).unwrap();
        super::extract_entry(&mut a, 0, &dir.join("prog")).unwrap();
        super::extract_entry(&mut a, 1, &dir.join("data.txt")).unwrap();
        let mode = |n: &str| std::fs::metadata(dir.join(n)).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode("prog"), mode("data.txt")), (0o755, 0o644));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn links_stay_links() {
        let dir = std::env::temp_dir().join(format!("nm-zips-links-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Versions/A")).unwrap();
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        w.add_symlink("Current", "A", zip::write::FileOptions::default()).unwrap();
        let mut a = zip::ZipArchive::new(w.finish().unwrap()).unwrap();
        let to = dir.join("Versions/Current");
        super::extract_entry(&mut a, 0, &to).unwrap();
        // Again over the link already there, as an update does.
        super::extract_entry(&mut a, 0, &to).unwrap();
        assert_eq!(std::fs::read_link(&to).unwrap(), std::path::PathBuf::from("A"));
        assert!(to.is_dir());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
