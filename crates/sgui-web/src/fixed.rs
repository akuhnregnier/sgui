//! Shared lifecycle of the fixed layouts (radial, hierarchical): activate on a selection, remember the force-layout
//! positions, leave by restoring them. A layout module owns one `Fixed` plus its geometry and only does the placement.
use crate::ctx::Sim;

#[derive(Default)]
pub struct Fixed {
    pub active: bool,
    /// Force-layout positions to restore.
    saved: Vec<[f64; 2]>,
    pub centre: usize,
    /// View key of the last placement: a change wants a refit.
    key: [usize; 4],
}

impl Fixed {
    /// Start (or continue) the layout around `c`, remembering the force positions on activation.
    pub fn enter(&mut self, pos: &[[f64; 2]], c: usize) {
        if !self.active {
            self.active = true;
            self.saved = pos.to_vec();
        }
        self.centre = c;
    }
    /// After placing: refit when `key` differs from the last placement.
    pub fn rekey(&mut self, key: [usize; 4]) -> bool {
        std::mem::replace(&mut self.key, key) != key
    }
    /// Deactivate; the saved force positions when it was active.
    pub fn leave(&mut self) -> Option<Vec<[f64; 2]>> {
        std::mem::take(&mut self.active).then(|| std::mem::take(&mut self.saved))
    }
}

/// Shared exit of a fixed layout: put the force layout back.
pub fn finish_leave(s: &mut Sim, saved: Vec<[f64; 2]>) {
    s.restore_force(saved);
    s.bundle = None;
    s.bundle_job = None;
    s.fit_pending = true;
    s.dirty = true;
}
