//! # Where the modules of a base stand
//!
//! A base's class says which attachment points it has and what each is made for
//! ([`BaseView`], in the content layer). Which of them are taken depends on the modules a
//! base has *now*, which only the campaign knows, so that part is worked out here. Rust lets
//! a type have several `impl` blocks, in any module of its crate: the methods below belong to
//! [`BaseView`] like its own, without the content layer having to know the campaign's types.

use super::ModuleInst;
use crate::content::strategy::{BaseView, ModuleDef};

impl BaseView {
    /// Whether a base with these modules has room for one more: always, unless the points are
    /// made for certain modules (`takes`) and none of those left is made for this one. A
    /// module without a class to show stands inside the hub and needs no point.
    pub fn has_room(&self, defs: &[ModuleDef], modules: &[ModuleInst], m: &ModuleDef) -> bool {
        if self.takes.is_empty() || self.class_of(m).is_none_or(|c| c == "none") {
            return true;
        }
        let used = self.places(defs, modules);
        (0..self.slots.len()).any(|s| self.takes(s, m) && !used.contains(&Some(s)))
    }

    /// Where each module of a base stands, as indices into `slots`: where it was put (if the
    /// point takes it: an older save may know better places than its pack), else the first
    /// point free that takes it. A module without a class to show, or left over when the
    /// points run out, has none.
    pub fn places(&self, defs: &[ModuleDef], modules: &[ModuleInst]) -> Vec<Option<usize>> {
        let mut used = vec![false; self.slots.len()];
        let mut out = vec![None; modules.len()];
        // Those with a point of their own first, so nobody else is given it.
        for (k, m) in modules.iter().enumerate() {
            if let Some(s) = m.slot.filter(|&s| self.takes(s, &defs[m.module]) && !used[s]) {
                (used[s], out[k]) = (true, Some(s));
            }
        }
        for (k, m) in modules.iter().enumerate() {
            let def = &defs[m.module];
            if out[k].is_some() || self.class_of(def).is_none_or(|c| c == "none") {
                continue;
            }
            if let Some(s) = (0..used.len()).find(|&s| !used[s] && self.takes(s, def)) {
                (used[s], out[k]) = (true, Some(s));
            }
        }
        out
    }
}
