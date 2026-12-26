//! A snapshot undo stack with no UI types.

const LIMIT: usize = 500;

/// Undo and redo over snapshots of the state `T`.
#[derive(Debug)]
pub struct Undo<T> {
    past: Vec<T>,
    future: Vec<T>,
    positions: Positions,
    /// The steps recorded and kept; undo and redo leave it.
    stored: u64,
}

/// The identity of every state of the history (`AppState` objects are
/// compared by identity): a state reached again by undo or redo is the same.
#[derive(Debug)]
struct Positions {
    past: Vec<u64>,
    current: u64,
    future: Vec<u64>,
}

/// The redo steps, out of the history for a while, and the state they
/// follow.
#[derive(Debug)]
pub struct Redo<T> {
    position: u64,
    future: Vec<T>,
    positions: Vec<u64>,
}

impl Positions {
    /// An identity no other state has, in this history or another one.
    fn fresh() -> u64 {
        static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }
}

impl Default for Positions {
    fn default() -> Self {
        Positions {
            past: Vec::new(),
            current: Positions::fresh(),
            future: Vec::new(),
        }
    }
}

impl<T> Default for Undo<T> {
    fn default() -> Self {
        Undo {
            past: Vec::new(),
            future: Vec::new(),
            positions: Positions::default(),
            stored: 0,
        }
    }
}

impl<T> Undo<T> {
    /// Records `before` (the state prior to a change) as one undo step and
    /// forgets the redo steps.
    pub fn record(&mut self, before: T) {
        self.push(before, |_| false, true);
    }

    /// Records a step that changed no object (a view-only one, told by
    /// `is_view`): the oldest view-only step but the newest is evicted
    /// when the history grows past its bound, and with none to take the
    /// history just grows — a run of view changes never evicts a step of
    /// the construction. The redo steps are forgotten all the same.
    pub fn record_view(&mut self, before: T, is_view: impl Fn(&T) -> bool + Copy) {
        self.push(before, is_view, false);
    }

    /// Puts `before` on the undo stack. Past the bound, the first
    /// view-only step that is not the one just recorded goes (`is_view`);
    /// none being there, `evict_any` takes the oldest step instead.
    fn push(&mut self, before: T, is_view: impl Fn(&T) -> bool + Copy, evict_any: bool) {
        self.past.push(before);
        self.stored += 1;
        let fresh = Positions::fresh();
        let before = std::mem::replace(&mut self.positions.current, fresh);
        self.positions.past.push(before);
        while self.past.len() > LIMIT {
            let oldest_view = self.past[..self.past.len() - 1].iter().position(is_view);
            match oldest_view.or_else(|| evict_any.then_some(0)) {
                Some(at) => {
                    self.past.remove(at);
                    self.positions.past.remove(at);
                }
                None => break,
            }
        }
        self.clear_redo();
    }

    /// The identity of the present state (`getCurrentUndoInfo`).
    pub fn position(&self) -> u64 {
        self.positions.current
    }

    /// How many steps were recorded and not discarded: what
    /// `UndoManager.notifyUnsaved` follows.
    pub fn stored(&self) -> u64 {
        self.stored
    }

    /// The newest step stays on the stack but no longer counts as stored:
    /// a change the reference stores no undo info for until later.
    pub fn unstore_last(&mut self) {
        if !self.past.is_empty() {
            self.stored = self.stored.saturating_sub(1);
        }
    }

    /// Whether the step `undo` would take changed no object (`is_view`):
    /// the state the stack keeps for the way back is of the same kind, so
    /// a view-only step does not replay the journal in either direction.
    pub fn undo_is_view_only(&self, is_view: impl Fn(&T) -> bool) -> bool {
        self.past.last().is_some_and(is_view)
    }

    /// Whether the step `redo` would take changed no object (`is_view`).
    pub fn redo_is_view_only(&self, is_view: impl Fn(&T) -> bool) -> bool {
        self.future.last().is_some_and(is_view)
    }

    /// The step that `undo` takes next.
    pub fn next_undo(&self) -> Option<&T> {
        self.past.last()
    }

    /// The step that `redo` takes next.
    pub fn next_redo(&self) -> Option<&T> {
        self.future.last()
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// The undo and redo steps held.
    pub fn depth(&self) -> (usize, usize) {
        (self.past.len(), self.future.len())
    }

    /// Steps back: returns the previous state and keeps `current` for redo.
    pub fn undo(&mut self, current: T) -> Option<T> {
        let prev = self.past.pop()?;
        self.future.push(current);
        let before = self.positions.past.pop().unwrap_or_default();
        let after = std::mem::replace(&mut self.positions.current, before);
        self.positions.future.push(after);
        Some(prev)
    }

    /// Steps forward: returns the next state and keeps `current` for undo.
    pub fn redo(&mut self, current: T) -> Option<T> {
        let next = self.future.pop()?;
        self.past.push(current);
        let after = self.positions.future.pop().unwrap_or_default();
        let before = std::mem::replace(&mut self.positions.current, after);
        self.positions.past.push(before);
        Some(next)
    }

    /// Drops the newest undo step without touching the redo steps, and
    /// gives it back.
    pub fn discard_last(&mut self) -> Option<T> {
        let last = self.past.pop();
        if last.is_some() {
            self.stored = self.stored.saturating_sub(1);
        }
        if let Some(before) = self.positions.past.pop() {
            self.positions.current = before;
        }
        last
    }

    /// Takes the redo steps out, for `put_redo`.
    pub fn take_redo(&mut self) -> Redo<T> {
        Redo {
            position: self.positions.current,
            future: std::mem::take(&mut self.future),
            positions: std::mem::take(&mut self.positions.future),
        }
    }

    /// Puts the redo steps back when the history is at the state they
    /// follow.
    pub fn put_redo(&mut self, redo: Redo<T>) {
        if redo.position == self.positions.current {
            self.future = redo.future;
            self.positions.future = redo.positions;
        }
    }

    /// The newest undo step.
    pub fn last(&self) -> Option<&T> {
        self.past.last()
    }

    /// The newest undo step.
    pub fn last_mut(&mut self) -> Option<&mut T> {
        self.past.last_mut()
    }

    /// Forgets the redo steps.
    pub fn clear_redo(&mut self) {
        self.future.clear();
        self.positions.future.clear();
    }

    pub fn clear(&mut self) {
        self.past.clear();
        self.positions.past.clear();
        self.positions.current = Positions::fresh();
        self.clear_redo();
    }

    /// Every state kept, undo steps then redo steps (for the tests that
    /// measure what the history holds).
    #[cfg(test)]
    pub fn states(&self) -> impl Iterator<Item = &T> {
        self.past.iter().chain(&self.future)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_the_history() {
        let mut u = Undo::default();
        // States 0 -> 1 -> 2.
        u.record(0);
        u.record(1);
        assert!(u.can_undo() && !u.can_redo());
        assert_eq!(u.undo(2), Some(1));
        assert_eq!(u.undo(1), Some(0));
        assert_eq!(u.undo(0), None);
        assert!(u.can_redo());
        assert_eq!(u.redo(0), Some(1));
        assert_eq!(u.redo(1), Some(2));
        assert_eq!(u.redo(2), None);
    }

    #[test]
    fn a_state_reached_again_keeps_its_identity() {
        let mut u = Undo::default();
        let first = u.position();
        u.record(0);
        let second = u.position();
        assert_ne!(first, second);
        u.undo(1);
        assert_eq!(u.position(), first);
        u.redo(0);
        assert_eq!(u.position(), second);
        u.undo(1);
        u.record(0);
        assert!(![first, second].contains(&u.position()));
        u.discard_last();
        assert_eq!(u.position(), first);
        u.clear();
        assert!(![first, second].contains(&u.position()));
        assert_ne!(u.position(), Undo::<()>::default().position());
    }

    #[test]
    fn a_new_change_drops_the_redo_steps() {
        let mut u = Undo::default();
        u.record(0);
        assert_eq!(u.undo(1), Some(0));
        assert!(u.can_redo());
        u.record(0);
        assert!(!u.can_redo());
    }

    #[test]
    fn history_is_bounded() {
        let mut u = Undo::default();
        for i in 0..(LIMIT + 10) {
            u.record(i);
        }
        let mut n = 0;
        let mut cur = 0;
        while let Some(prev) = u.undo(cur) {
            cur = prev;
            n += 1;
        }
        assert_eq!(n, LIMIT);
        // The oldest steps were dropped.
        assert_eq!(cur, 10);
    }

    /// A run of view-only steps never evicts a step of the construction:
    /// the oldest view-only step goes first, and none being left to take,
    /// the history grows past the bound rather than dropping one.
    #[test]
    fn view_steps_are_evicted_before_construction_steps() {
        // States are numbers; 1000 and up are view-only.
        let is_view = |s: &usize| *s >= 1000;
        let mut u = Undo::default();
        for i in 0..LIMIT {
            u.record(i);
        }
        for k in 0..600 {
            u.record_view(1000 + k, is_view);
        }
        // Every construction step is still there, under the one view step
        // that stayed past the bound.
        assert_eq!(u.depth(), (LIMIT + 1, 0));
        let mut cur = LIMIT + 600;
        assert_eq!(u.undo(cur), Some(1599), "the newest view step");
        cur = 1599;
        for want in (0..LIMIT).rev() {
            match u.undo(cur) {
                Some(prev) => {
                    assert_eq!(prev, want);
                    cur = prev;
                }
                None => panic!("construction step {want} was evicted"),
            }
        }
        assert!(!u.can_undo());
        // View steps alone stay bounded.
        let mut u = Undo::default();
        for k in 0..600 {
            u.record_view(1000 + k, is_view);
        }
        assert_eq!(u.depth(), (LIMIT, 0));
        // A construction step takes the oldest step's place, which here is
        // a view-only one; the construction step stays.
        let mut u = Undo::default();
        for i in 0..LIMIT {
            u.record_view(1000 + i, is_view);
        }
        u.record(7);
        assert_eq!(u.depth(), (LIMIT, 0));
        let mut cur = 0;
        let mut saw = false;
        while let Some(prev) = u.undo(cur) {
            saw |= prev == 7;
            cur = prev;
        }
        assert!(saw, "the construction step was evicted");
        // The oldest view step (1000) went instead.
        assert_eq!(cur, 1001);
    }
}
