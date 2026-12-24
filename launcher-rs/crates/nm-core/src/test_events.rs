//! Test-only event log: off unless NATIVEMONS_TEST_EVENTS names a file. One JSON object per line, keys sorted,
//! appended as things happen: screen, job_start, job_end, save_check, backup.

use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();
static SEQ: AtomicU64 = AtomicU64::new(0);
static WRITE: Mutex<()> = Mutex::new(());

fn file() -> Option<&'static PathBuf> {
    FILE.get_or_init(|| std::env::var_os("NATIVEMONS_TEST_EVENTS").filter(|v| !v.is_empty()).map(PathBuf::from)).as_ref()
}
/// Whether events are logged; callers with costly fields can check first.
pub fn on() -> bool { file().is_some() }

/// The line for one event: its fields plus "event" and "seq", keys in sorted order.
pub fn line(event: &str, seq: u64, fields: &[(&str, Value)]) -> String {
    let mut m: BTreeMap<&str, Value> = fields.iter().map(|(k, v)| (*k, v.clone())).collect();
    m.insert("event", event.into());
    m.insert("seq", seq.into());
    serde_json::to_string(&m).unwrap_or_default()
}
pub fn append(path: &Path, line: &str) {
    let _g = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = writeln!(f, "{}", line); }
}

pub fn emit(event: &str, fields: &[(&str, Value)]) {
    let Some(f) = file() else { return };
    append(f, &line(event, SEQ.fetch_add(1, Ordering::SeqCst), fields));
}
/// A file's name only, so logs from different state folders compare.
pub fn name(p: &Path) -> Value { p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()).into() }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lines_have_sorted_keys() {
        let l = line("save_check", 3, &[("ok", json!(false)), ("file", json!("a.sav")), ("problem", json!("bad \"crc\""))]);
        assert_eq!(l, r#"{"event":"save_check","file":"a.sav","ok":false,"problem":"bad \"crc\"","seq":3}"#);
        assert_eq!(line("screen", 0, &[]), r#"{"event":"screen","seq":0}"#);
    }

    // stable-check's parser is tested on this file, so it must stay what the launcher writes.
    #[test]
    fn sample_for_stable_check_matches() {
        let f = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/stable-check/events-sample.jsonl");
        let sample = std::fs::read_to_string(f).unwrap();
        let (fr, ok) = (json!("firered"), json!(true));
        let check = |s| line("save_check", s, &[("file", json!("firered.sav")), ("ok", ok.clone()), ("problem", Value::Null)]);
        let want = [
            line("job_start", 0, &[("game", fr.clone()), ("job", json!("sync"))]),
            check(1),
            check(2),
            line("backup", 3, &[("damaged", json!(false)), ("game", fr.clone()), ("new", json!(true)), ("reason", json!("fulldex")), ("source", json!("firered.sav"))]),
            line("backup", 4, &[("game", fr.clone()), ("new", json!(false)), ("reason", json!("before-sync")), ("source", json!("export.sav"))]),
            line("job_end", 5, &[("game", fr), ("job", json!("sync")), ("result", json!("changed"))]),
        ];
        assert_eq!(sample.lines().collect::<Vec<_>>(), want.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    }

    #[test]
    fn append_writes_one_line_each() {
        let dir = std::env::temp_dir().join(format!("nm-test-events-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("events.jsonl");
        let _ = std::fs::remove_file(&p);
        append(&p, &line("job_start", 0, &[("job", json!("sync"))]));
        append(&p, &line("job_end", 1, &[("job", json!("sync")), ("result", json!("level"))]));
        let t = std::fs::read_to_string(&p).unwrap();
        let rows: Vec<serde_json::Value> = t.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["result"], "level");
        assert_eq!(name(Path::new("C:/x/firered.sav")), json!("firered.sav"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
