//! Cronologia Annulla/Ripeti: istantanee JSON di `AppConfig`, con tetto di passi.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const MAX_STEPS: usize = 50;
/// Le modifiche ravvicinate (digitazione, cursori) diventano un solo passo.
const SETTLE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct History {
    current: String,
    undo: VecDeque<String>,
    redo: Vec<String>,
    pending: Option<(String, Instant)>,
}

impl History {
    /// Da chiamare a ogni frame; `busy` = puntatore premuto (trascinamento in corso).
    pub fn observe(&mut self, state: &str, busy: bool, now: Instant) {
        if self.current.is_empty() { self.current = state.into(); return; }
        if state == self.current { self.pending = None; return; }
        match &self.pending {
            Some((seen, since)) if seen == state => {
                if !busy && now.duration_since(*since) >= SETTLE { self.commit(state); }
            }
            _ => self.pending = Some((state.into(), now)),
        }
    }

    /// Registra subito `state` come nuovo passo (e scarta il ramo "Ripeti").
    pub fn commit(&mut self, state: &str) {
        self.pending = None;
        if state == self.current { return; }
        if !self.current.is_empty() {
            self.undo.push_back(std::mem::replace(&mut self.current, state.into()));
            if self.undo.len() > MAX_STEPS { self.undo.pop_front(); }
        } else {
            self.current = state.into();
        }
        self.redo.clear();
    }

    pub fn can_undo(&self, state: &str) -> bool { !self.undo.is_empty() || (!self.current.is_empty() && state != self.current) }
    pub fn can_redo(&self, state: &str) -> bool { !self.redo.is_empty() && state == self.current }

    pub fn undo(&mut self, state: &str) -> Option<String> {
        self.commit(state);
        let previous = self.undo.pop_back()?;
        self.redo.push(std::mem::replace(&mut self.current, previous.clone()));
        Some(previous)
    }

    pub fn redo(&mut self, state: &str) -> Option<String> {
        self.commit(state);
        let next = self.redo.pop()?;
        self.undo.push_back(std::mem::replace(&mut self.current, next.clone()));
        Some(next)
    }

    /// Allinea lo stato corrente dopo un ripristino, senza creare passi.
    pub fn rebase(&mut self, state: &str) {
        self.current = state.into();
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_new_branch_and_limit() {
        let mut h = History::default();
        h.commit("0");
        assert!(!h.can_undo("0") && h.can_undo("1"));
        assert_eq!(h.undo("1").as_deref(), Some("0"));
        assert!(h.can_redo("0"));
        assert_eq!(h.redo("0").as_deref(), Some("1"));
        assert_eq!(h.undo("1").as_deref(), Some("0"));
        assert!(!h.can_redo("nuovo"));
        h.commit("nuovo");
        assert!(h.redo("nuovo").is_none());
        for i in 0..80 { h.commit(&i.to_string()); }
        assert_eq!(h.undo.len(), MAX_STEPS);
    }

    #[test]
    fn observe_coalesces_until_settled() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut h = History::default();
        h.observe("a", false, at(0));
        h.observe("b", true, at(10));
        h.observe("c", true, at(20));
        h.observe("c", true, at(900));
        assert!(h.undo.is_empty(), "trascinamento in corso");
        h.observe("c", false, at(910));
        assert_eq!(h.undo, ["a"]);
    }
}
