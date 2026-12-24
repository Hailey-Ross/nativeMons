//! Companion: a Pokemon that hatches from an egg and evolves with the play time the launcher measures. Cosmetic
//! only: it never reads or writes a save. Kept in state\companion.json.

use crate::dex_data;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Evolution lines from these generations hatch.
pub const MAX_GEN: u8 = 5;
/// Seconds of play since the egg came: it hatches, may evolve twice, then graduates and a new egg comes.
pub const HATCH: f64 = 30.0 * 60.0;
pub const EVOLVE: [f64; 2] = [3.0 * 3600.0, 8.0 * 3600.0];
pub const GRADUATE: f64 = 12.0 * 3600.0;
pub const SHINY_ODDS: u32 = 64;
/// One tick never counts more than this: a stalled or sleeping PC isn't play.
pub const MAX_STEP: f64 = 5.0;
/// The graduates kept, newest first.
pub const MAX_GRADUATES: usize = 60;

/// Play time per running game, one count at a time: each tick credits the game that ran since the last tick.
#[derive(Default)]
pub struct Stopwatch { at: Option<(String, f64)> }
impl Stopwatch {
    /// `game`: the game running now, if any; `now`: seconds on a steady clock. Returns the game and seconds to credit.
    pub fn tick(&mut self, game: Option<&str>, now: f64) -> Option<(String, f64)> {
        let out = self.at.take().and_then(|(g, t)| { let d = (now - t).clamp(0.0, MAX_STEP); (d > 0.0).then_some((g, d)) });
        self.at = game.map(|g| (g.to_string(), now));
        out
    }
    pub fn running(&self) -> Option<&str> { self.at.as_ref().map(|a| a.0.as_str()) }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Buddy {
    pub species: u16,
    pub shiny: bool,
    /// Seconds of play since its egg came.
    pub grown: f64,
    /// Evolution steps passed (whether it had one to take or not).
    pub steps: u8,
}
impl Buddy {
    pub fn is_egg(&self) -> bool { self.grown < HATCH }
    /// The next milestone in seconds of play: hatching, an evolution it can still take, or graduating.
    pub fn next_at(&self) -> f64 {
        if self.is_egg() { return HATCH; }
        let can = !evolutions(self.species).is_empty();
        match EVOLVE.get(self.steps as usize) { Some(at) if can => *at, _ => GRADUATE }
    }
    /// Where the last milestone was, for a progress bar.
    pub fn last_at(&self) -> f64 {
        if self.is_egg() { return 0.0; }
        let passed = EVOLVE.iter().take(self.steps as usize).copied().filter(|at| *at <= self.grown).fold(HATCH, f64::max);
        passed.min(self.next_at())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Graduate { pub species: u16, pub shiny: bool, pub date: String }

#[derive(Clone, Debug, PartialEq)]
pub enum Event { NewEgg, Hatched(u16), Evolved(u16, u16), Graduated(u16) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Seconds of play by game id.
    pub played: BTreeMap<String, f64>,
    pub buddy: Option<Buddy>,
    pub graduates: Vec<Graduate>,
}

/// Evolutions up to MAX_GEN.
pub fn evolutions(species: u16) -> Vec<u16> { dex_data::evolves_into(species).into_iter().filter(|s| (1..=MAX_GEN).contains(&dex_data::species_generation(*s))).collect() }

/// A line's first species, weighted by its capture rate (easy to catch, common in eggs).
pub fn pick_line(roll: &mut dyn FnMut(u32) -> u32) -> u16 {
    let starts = dex_data::line_starts(MAX_GEN);
    let weight = |s: u16| dex_data::rarity(s).0.max(1) as u32;
    let total: u32 = starts.iter().map(|s| weight(*s)).sum();
    let mut r = roll(total.max(1));
    for s in &starts { let w = weight(*s); if r < w { return *s; } r -= w; }
    starts.last().copied().unwrap_or(1)
}

fn new_egg(roll: &mut dyn FnMut(u32) -> u32) -> Buddy {
    let species = pick_line(roll);
    Buddy { species, shiny: roll(SHINY_ODDS) == 0, grown: 0.0, steps: 0 }
}

impl State {
    pub fn total_played(&self) -> f64 { self.played.values().sum() }
    /// Credits play to a game and grows the companion by it; `today` dates a graduate.
    pub fn add_play(&mut self, game: &str, secs: f64, today: &str, roll: &mut dyn FnMut(u32) -> u32) -> Vec<Event> {
        if secs <= 0.0 { return Vec::new(); }
        *self.played.entry(game.to_string()).or_default() += secs;
        self.grow(secs, today, roll)
    }
    /// The companion's milestones, in order, for this much more play. A first egg comes if there's none.
    pub fn grow(&mut self, secs: f64, today: &str, roll: &mut dyn FnMut(u32) -> u32) -> Vec<Event> {
        let mut out = Vec::new();
        let mut left = secs.max(0.0);
        loop {
            if self.buddy.is_none() { self.buddy = Some(new_egg(roll)); out.push(Event::NewEgg); }
            let b = self.buddy.as_mut().unwrap();
            let before = b.grown;
            let step = left.min((GRADUATE - before).max(0.0));
            b.grown += step;
            left -= step;
            if before < HATCH && b.grown >= HATCH { out.push(Event::Hatched(b.species)); }
            while EVOLVE.get(b.steps as usize).is_some_and(|at| b.grown >= *at) {
                let next = evolutions(b.species);
                if !next.is_empty() {
                    let to = next[roll(next.len() as u32) as usize % next.len()];
                    out.push(Event::Evolved(b.species, to));
                    b.species = to;
                }
                b.steps += 1;
            }
            if b.grown < GRADUATE { break; }
            let done = self.buddy.take().unwrap();
            out.push(Event::Graduated(done.species));
            self.graduates.insert(0, Graduate { species: done.species, shiny: done.shiny, date: today.to_string() });
            self.graduates.truncate(MAX_GRADUATES);
            if left <= 0.0 { self.buddy = Some(new_egg(roll)); out.push(Event::NewEgg); break; }
        }
        out
    }

    pub fn to_json(&self) -> Value {
        json!({
            "played": self.played,
            "buddy": self.buddy.as_ref().map(|b| json!({ "species": b.species, "shiny": b.shiny, "grown": b.grown, "steps": b.steps })),
            "graduates": self.graduates.iter().map(|g| json!({ "species": g.species, "shiny": g.shiny, "date": g.date })).collect::<Vec<_>>(),
        })
    }
    pub fn from_json(v: &Value) -> State {
        let n = |x: &Value| x.as_u64().unwrap_or(0) as u16;
        State {
            played: v["played"].as_object().map(|o| o.iter().map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(0.0).max(0.0))).collect()).unwrap_or_default(),
            buddy: v["buddy"].as_object().map(|_| { let b = &v["buddy"]; Buddy { species: n(&b["species"]), shiny: b["shiny"].as_bool().unwrap_or(false), grown: b["grown"].as_f64().unwrap_or(0.0).max(0.0), steps: b["steps"].as_u64().unwrap_or(0) as u8 } }).filter(|b| b.species > 0),
            graduates: v["graduates"].as_array().map(|a| a.iter().map(|g| Graduate { species: n(&g["species"]), shiny: g["shiny"].as_bool().unwrap_or(false), date: g["date"].as_str().unwrap_or("").to_string() }).filter(|g| g.species > 0).collect()).unwrap_or_default(),
        }
    }
    pub fn load(f: &Path) -> State {
        std::fs::read_to_string(f).ok().and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()).map(|v| State::from_json(&v)).unwrap_or_default()
    }
    /// Written beside a temporary name and moved over the old file; unchanged files aren't touched.
    pub fn save(&self, f: &Path) -> std::io::Result<()> { crate::overlay::write_if_changed(f, serde_json::to_string_pretty(&self.to_json()).unwrap_or_default().as_bytes()) }
}

pub fn file() -> PathBuf { crate::config::state().join("companion.json") }

/// A roll from 0 to n - 1 from the system's randomness.
pub fn roll(n: u32) -> u32 {
    use rand_core::RngCore;
    if n <= 1 { 0 } else { rand_core::OsRng.next_u32() % n }
}

/// "2h 05m" or "25 min".
pub fn duration_text(secs: f64) -> String {
    let m = (secs.max(0.0) / 60.0).ceil() as i64;
    if m < 60 { format!("{} min", m) } else { format!("{}h {:02}m", m / 60, m % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(seq: Vec<u32>) -> impl FnMut(u32) -> u32 { let mut i = 0; move |n| { let v = seq.get(i).copied().unwrap_or(0); i += 1; v % n.max(1) } }

    #[test]
    fn stopwatch_counts_each_moment_once() {
        let mut w = Stopwatch::default();
        assert_eq!(w.tick(Some("red"), 10.0), None);
        assert_eq!(w.tick(Some("red"), 10.25), Some(("red".into(), 0.25)));
        // The same moment again credits nothing: never doubled.
        assert_eq!(w.tick(Some("red"), 10.25), None);
        assert_eq!(w.tick(Some("red"), 11.0), Some(("red".into(), 0.75)));
        // A switch credits the game that ran until now, then the new one runs.
        assert_eq!(w.tick(Some("blue"), 12.0), Some(("red".into(), 1.0)));
        assert_eq!(w.running(), Some("blue"));
        assert_eq!(w.tick(None, 13.0), Some(("blue".into(), 1.0)));
        assert_eq!(w.tick(None, 20.0), None);
        // A stall (PC asleep) counts at most MAX_STEP; a clock going back counts nothing.
        w.tick(Some("red"), 100.0);
        assert_eq!(w.tick(Some("red"), 400.0), Some(("red".into(), MAX_STEP)));
        assert_eq!(w.tick(Some("red"), 300.0), None);
    }

    #[test]
    fn many_ticks_add_up_without_doubling() {
        let (mut w, mut s) = (Stopwatch::default(), State::default());
        let mut r = fixed(vec![0; 64]);
        for i in 0..=14400 { if let Some((g, d)) = w.tick(Some("red"), i as f64 * 0.25) { s.add_play(&g, d, "2026-12-24", &mut r); } }
        assert!((s.played["red"] - 3600.0).abs() < 1e-6);
        assert!((s.buddy.as_ref().unwrap().grown - 3600.0).abs() < 1e-6);
    }

    #[test]
    fn line_starts_are_first_stages_up_to_gen_5() {
        let starts = dex_data::line_starts(MAX_GEN);
        for s in [1u16, 4, 7, 172, 133, 610] { assert!(starts.contains(&s), "{} missing", s); }
        // Later stages, legendaries, mythicals and gen 6+ never hatch.
        for s in [2u16, 25, 26, 144, 150, 151, 494, 650] { assert!(!starts.contains(&s), "{} should not hatch", s); }
        assert_eq!(dex_data::rarity(25), (190, false));
        assert_eq!(dex_data::rarity(144), (3, true));
        assert!(dex_data::rarity(151).1);
    }

    #[test]
    fn capture_rate_weights_the_pick() {
        let starts = dex_data::line_starts(MAX_GEN);
        let mut first = fixed(vec![0]);
        assert_eq!(pick_line(&mut first), starts[0]);
        // A roll just past the first line's weight lands on the second.
        let w0 = dex_data::rarity(starts[0]).0 as u32;
        let mut second = fixed(vec![w0]);
        assert_eq!(pick_line(&mut second), starts[1]);
    }

    #[test]
    fn hatches_evolves_and_graduates_at_the_thresholds() {
        let mut s = State { buddy: Some(Buddy { species: 4, shiny: false, grown: 0.0, steps: 0 }), ..Default::default() };
        let mut r = fixed(vec![0; 16]);
        assert!(s.grow(HATCH - 1.0, "d", &mut r).is_empty());
        assert!(s.buddy.as_ref().unwrap().is_egg());
        assert_eq!(s.grow(1.0, "d", &mut r), vec![Event::Hatched(4)]);
        assert_eq!(s.buddy.as_ref().unwrap().next_at(), EVOLVE[0]);
        assert_eq!(s.grow(EVOLVE[0] - HATCH, "d", &mut r), vec![Event::Evolved(4, 5)]);
        assert_eq!(s.buddy.as_ref().unwrap().next_at(), EVOLVE[1]);
        assert_eq!(s.grow(EVOLVE[1] - EVOLVE[0], "d", &mut r), vec![Event::Evolved(5, 6)]);
        assert_eq!(s.buddy.as_ref().unwrap().next_at(), GRADUATE);
        let ev = s.grow(GRADUATE - EVOLVE[1], "2026-12-24", &mut r);
        assert_eq!(ev[0], Event::Graduated(6));
        assert_eq!(ev[1], Event::NewEgg);
        assert_eq!(s.graduates, vec![Graduate { species: 6, shiny: false, date: "2026-12-24".into() }]);
        assert!(s.buddy.as_ref().unwrap().is_egg() && s.buddy.as_ref().unwrap().grown == 0.0);
    }

    #[test]
    fn a_single_stage_waits_for_graduation_and_a_long_step_carries_over() {
        let mut s = State { buddy: Some(Buddy { species: 128, shiny: true, grown: 0.0, steps: 0 }), ..Default::default() };
        let mut r = fixed(vec![0; 16]);
        assert_eq!(s.grow(HATCH, "d", &mut r), vec![Event::Hatched(128)]);
        assert_eq!(s.buddy.as_ref().unwrap().next_at(), GRADUATE);
        assert_eq!(s.grow(EVOLVE[1], "d", &mut r), Vec::<Event>::new());
        let ev = s.grow(GRADUATE, "d", &mut r);
        assert_eq!(ev[0], Event::Graduated(128));
        assert!(s.graduates[0].shiny);
        // The rest carried into the next egg (Bulbasaur at roll 0), which grew through two evolutions.
        assert_eq!(ev, vec![Event::Graduated(128), Event::NewEgg, Event::Hatched(1), Event::Evolved(1, 2), Event::Evolved(2, 3)]);
        assert!((s.buddy.as_ref().unwrap().grown - (HATCH + EVOLVE[1])).abs() < 1e-6);
    }

    #[test]
    fn eevee_picks_one_branch_and_a_first_egg_comes() {
        let mut s = State { buddy: Some(Buddy { species: 133, shiny: false, grown: HATCH, steps: 0 }), ..Default::default() };
        let mut r = fixed(vec![1]);
        let ev = s.grow(EVOLVE[0] - HATCH, "d", &mut r);
        assert_eq!(ev, vec![Event::Evolved(133, evolutions(133)[1])]);
        assert!(evolutions(133).iter().all(|x| dex_data::species_generation(*x) <= MAX_GEN));
        let mut fresh = State::default();
        let mut r = fixed(vec![0, 0]);
        assert_eq!(fresh.grow(1.0, "d", &mut r), vec![Event::NewEgg]);
        assert!(fresh.buddy.as_ref().unwrap().shiny);
    }

    #[test]
    fn json_round_trip_and_atomic_save() {
        let s = State {
            played: [("red".to_string(), 125.5)].into_iter().collect(),
            buddy: Some(Buddy { species: 25, shiny: true, grown: 4000.0, steps: 1 }),
            graduates: vec![Graduate { species: 6, shiny: false, date: "2026-12-24".into() }],
        };
        assert_eq!(State::from_json(&s.to_json()), s);
        let dir = std::env::temp_dir().join(format!("nm-companion-{}", crate::proc::new_guid()));
        let f = dir.join("companion.json");
        s.save(&f).unwrap();
        assert_eq!(State::load(&f), s);
        assert!(!dir.join("companion.json.part").exists());
        assert_eq!(State::load(&dir.join("none.json")), State::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn durations() {
        assert_eq!(duration_text(30.0), "1 min");
        assert_eq!(duration_text(25.0 * 60.0), "25 min");
        assert_eq!(duration_text(2.0 * 3600.0 + 5.0 * 60.0), "2h 05m");
    }
}
