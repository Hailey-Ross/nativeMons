//! Dialogs: the C#'s FolderBrowserDialog, OpenFileDialog and the save-name box (AskText) as effects the platform
//! answers (SDL3's system pickers, a native prompt); the answer comes back through `dialog_done`. RunExport on top.

use crate::input::Effect;
use crate::launcher::Launcher;

pub type Then = Box<dyn FnOnce(&mut Launcher, Option<String>)>;

/// A WinForms filter ("Name|*.a;*.b|All files (*.*)|*.*") as (name, patterns without "*.") pairs, for SDL's pickers.
pub fn winforms_filter(f: &str) -> Vec<(String, String)> {
    let parts: Vec<&str> = f.split('|').collect();
    parts.chunks(2).filter(|c| c.len() == 2).map(|c| {
        let pats: Vec<String> = c[1].split(';').map(|p| p.trim().trim_start_matches("*.").to_string()).collect();
        (c[0].to_string(), if pats.iter().any(|p| p == "*") { "*".to_string() } else { pats.join(";") })
    }).collect()
}

pub fn pick_request(title: &str, prompt: &str, filter: Option<&str>, then: Then) -> crate::pages::BrowseRequest {
    crate::pages::BrowseRequest {
        title: title.into(),
        hint: prompt.into(),
        folders: filter.is_none(),
        groups: filter.map(|f| winforms_filter(f).into_iter().map(|x| x.1).collect()).unwrap_or_default(),
        then: Some(crate::pages::PickThen(std::rc::Rc::new(std::cell::RefCell::new(Some(then))))),
        ..Default::default()
    }
}

impl Launcher {
    pub(crate) fn ask(&mut self, e: Effect, then: Then) {
        // A replay answers from its `answer` lines (none left: Cancel), noted as the C# replay notes it.
        if self.hooks.replay {
            let what = match &e { Effect::PickFolder { title } => format!("PickFolder: {}", title), Effect::PickFile { title, .. } => format!("OpenFile: {}", title), _ => String::new() };
            self.effects.push(Effect::Dialog(what));
            let a = self.jobs.answers.pop_front().flatten();
            then(self, a);
            self.dirty = true;
            return;
        }
        // One at a time: a dialog is modal in the C#.
        if self.jobs.dialog.is_some() { return; }
        self.jobs.dialog = Some(then);
        self.effects.push(e);
    }
    /// PickFolder(prompt).
    pub fn pick_folder(&mut self, prompt: &str, then: Then) {
        if !self.hooks.replay && self.wants_keys() { self.pick_here("Choose a folder", prompt, None, then); return; }
        self.ask(Effect::PickFolder { title: prompt.into() }, then);
    }
    /// OpenFileDialog { Filter, Title }.
    pub fn pick_file(&mut self, title: &str, filter: &str, then: Then) {
        if !self.hooks.replay && self.wants_keys() { self.pick_here("Choose a file", title, Some(filter), then); return; }
        self.ask(Effect::PickFile { title: title.into(), filters: winforms_filter(filter) }, then);
    }
    /// The launcher's own browser, for a controller: the system's picker may not take one.
    fn pick_here(&mut self, title: &str, prompt: &str, filter: Option<&str>, then: Then) {
        self.browse(pick_request(title, prompt, filter, then));
    }
    /// AskText(title, prompt, start): the answer with line breaks as spaces, trimmed; None when canceled.
    pub fn ask_text(&mut self, title: &str, prompt: &str, start: &str, then: Then) {
        // The C# replay notes the box instead of showing it.
        if self.hooks.replay { self.todo(&format!("AskText: {}", title)); return; }
        let then: Then = Box::new(|l, v| then(l, v.map(|s| s.replace(['\r', '\n'], " ").trim().to_string())));
        if self.wants_keys() { self.open_keys(title, prompt, start, then); return; }
        self.ask(Effect::AskText { title: title.into(), prompt: prompt.into(), start: start.into() }, then);
    }
    /// The platform's answer to the open dialog (None: canceled or closed).
    pub fn dialog_done(&mut self, answer: Option<String>) {
        if let Some(t) = self.jobs.dialog.take() { t(self, answer); }
        self.dirty = true;
    }
    /// SaveAction: the work on a Busy card with the saves list read again, then back `pop` pages, the fresh list, and
    /// what went wrong if anything did.
    pub fn save_action(&mut self, id: &str, title: &str, work: impl FnOnce(&[nm_core::game_entry::GameEntry], &nm_core::game_entry::GameEntry) -> Option<String> + Send + 'static, pop: usize) {
        if self.hooks.replay { self.todo(&format!("SaveAction: {}", title)); return; }
        let Some(g) = self.game(id) else { return };
        let games = self.ctx().lib.games.clone();
        let id = id.to_string();
        // Pages hold UI-thread pointers, so the fresh list is read on the UI thread after the work (the C# reads it on
        // the worker).
        self.busy(title, move || Ok(work(&games, &g)), move |l, r| {
            let problem = match r { Ok(p) => p, Err(e) => Some(e) };
            let fresh = l.game(&id).and_then(|g| crate::pages::saves_page(&g));
            for _ in 0..pop { if l.pages.len() > 1 { l.pages.pop(); } }
            if let Some(f) = fresh { l.push(f); }
            l.replace_main();
            if let Some(p) = problem { l.show_text("That didn't work", &p); }
        });
    }
    /// RunExport: where the export goes, then the copy on a Busy card, then what happened.
    pub fn run_export(&mut self, id: &str, checkpoint: bool, backup: Option<String>) {
        if self.hooks.replay { self.todo(&format!("RunExport: {}", if checkpoint { "checkpoint" } else { "plain" })); return; }
        let id = id.to_string();
        self.pick_folder("Where should the export go?", Box::new(move |l, out| {
            let (Some(out), Some(g)) = (out, l.game(&id)) else { return };
            let title = g.title.clone();
            l.busy(&format!("Exporting {}", title), move || Ok(nm_core::saves::export_save(&g, checkpoint, &out, backup.as_deref())), |l, r| {
                match r { Ok((m, ok)) => l.show_text(if ok { "Exported" } else { "Not exported" }, &m), Err(e) => l.show_text("Not exported", &e) }
            });
        }));
    }
    /// The third export item: a Checkpoint backup chosen first (the C# asks before RunExport).
    pub fn run_export_from_backup(&mut self, id: &str) {
        if self.hooks.replay { self.todo("RunExport: PickFolder"); return; }
        let Some(g) = self.game(id) else { return };
        let id = id.to_string();
        self.pick_folder(&format!("Choose a Checkpoint backup of {} from your 3DS", g.title), Box::new(move |l, backup| {
            // Without the backup there is nothing to match, so Cancel stops here.
            if backup.is_some() { l.run_export(&id, true, backup); }
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters() {
        assert_eq!(winforms_filter("Cartridge save (*.sav)|*.sav|All files (*.*)|*.*"), vec![("Cartridge save (*.sav)".to_string(), "sav".to_string()), ("All files (*.*)".to_string(), "*".to_string())]);
        assert_eq!(winforms_filter("Pictures (*.png, *.jpg)|*.png;*.jpg;*.jpeg"), vec![("Pictures (*.png, *.jpg)".to_string(), "png;jpg;jpeg".to_string())]);
        assert_eq!(winforms_filter("OpenHome|OpenHome*.exe|Programs (*.exe)|*.exe")[0].1, "OpenHome*.exe");
    }
    #[test]
    fn a_controller_picks_a_file_then_a_folder_then_backs_out() {
        if std::env::var("NATIVEMONS_FONTS_DIR").is_err() { eprintln!("skipped: NATIVEMONS_FONTS_DIR not set"); return; }
        let d = std::env::temp_dir().join(format!("nm-pick-{}", std::process::id()));
        std::env::set_var("NATIVEMONS_STATE", d.join("state"));
        let at = d.join("files");
        std::fs::create_dir_all(at.join("Sub")).unwrap();
        std::fs::create_dir_all(d.join("state")).unwrap();
        for f in ["a-other.exe", "OpenHome 1.2.exe", "notes.txt"] { std::fs::write(at.join(f), b"x").unwrap(); }
        nm_core::config::write("pick-last.txt", &at.to_string_lossy());
        let mut l = Launcher::new(600, 1000, crate::launcher::Host::new((1920, 1040)));
        l.pages = vec![crate::model::Page::new("Asks")];
        let got = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (a, b) = (got.clone(), got.clone());
        l.input.last_from_pad = true;
        l.pick_file("Where is OpenHome?", "OpenHome|OpenHome*.exe|Programs (*.exe)|*.exe", Box::new(move |l, v| {
            a.borrow_mut().push(v);
            l.pick_folder("Where to?", Box::new(move |_, v| b.borrow_mut().push(v)));
        }));
        let names = |l: &Launcher| l.pages.last().unwrap().items.iter().map(|i| i.text.clone()).collect::<Vec<_>>();
        let press = |l: &mut Launcher, name: &str| { let r = l.pages.last().unwrap().items.iter().find(|i| i.text == name).unwrap().run.clone().unwrap(); r.call(l); };
        // The likeliest file first, other programs after it, nothing else.
        assert_eq!(names(&l), ["Sub", "OpenHome 1.2.exe", "a-other.exe"]);
        press(&mut l, "OpenHome 1.2.exe");
        assert_eq!(*got.borrow(), vec![Some(at.join("OpenHome 1.2.exe").to_string_lossy().into_owned())]);
        // The folder question opens at the same place, without files; Back walks up and out.
        assert_eq!(names(&l), ["Use this folder", "Sub"]);
        assert!(l.pages.last().unwrap().body.as_deref().unwrap().starts_with("Where to?"));
        for _ in 0..40 { if l.pages.len() > 1 { l.input.last_action.clear(); l.act("back", true); } }
        assert_eq!(l.pages.len(), 1);
        assert_eq!(got.borrow().len(), 2);
        assert_eq!(got.borrow()[1], None);
        l.pick_folder("Again?", { let c = got.clone(); Box::new(move |_, v| c.borrow_mut().push(v)) });
        press(&mut l, "Use this folder");
        assert_eq!(got.borrow()[2], Some(at.to_string_lossy().into_owned()));
        assert!(l.pages.len() == 1 && !l.effects.iter().any(|e| matches!(e, Effect::PickFile { .. } | Effect::PickFolder { .. })));
        let _ = std::fs::remove_dir_all(&d);
    }
}
