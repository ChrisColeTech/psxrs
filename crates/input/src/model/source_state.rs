use std::collections::{BTreeMap, HashSet};

use super::{Axes, Button};

use crate::constants::{CENTRE, CONTROL};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub buttons: HashSet<Button>,
    pub axes: Axes,
}

/// Independent physical sources; a release never clears another source's hold.
#[derive(Default, Debug)]
pub struct Sources {
    sources: BTreeMap<String, Snapshot>,
    pub modal: bool,
    pub focused: bool,
}

impl Sources {
    pub fn new(focused: bool) -> Self {
        Self {
            focused,
            ..Self::default()
        }
    }

    pub fn button(&mut self, source: &str, button: Button, down: bool) {
        if source != CONTROL && (!self.focused || self.modal) {
            return;
        }
        let state = self.sources.entry(source.to_owned()).or_default();
        if down {
            state.buttons.insert(button);
        } else {
            state.buttons.remove(&button);
        }
    }

    pub fn axes(&mut self, source: &str, axes: Axes) {
        if source == CONTROL || (self.focused && !self.modal) {
            self.sources.entry(source.to_owned()).or_default().axes = axes;
        }
    }

    pub fn remove(&mut self, source: &str) {
        self.sources.remove(source);
    }

    pub fn release_physical(&mut self) {
        self.sources.retain(|name, _| name == CONTROL);
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut result = Snapshot::default();
        if self.modal {
            return result;
        }
        for state in self.sources.values() {
            result.buttons.extend(&state.buttons);
            merge(&mut result.axes, state.axes);
        }
        result
    }
}

fn merge(into: &mut Axes, from: Axes) {
    for (to, value) in [
        (&mut into.left.0, from.left.0),
        (&mut into.left.1, from.left.1),
        (&mut into.right.0, from.right.0),
        (&mut into.right.1, from.right.1),
    ] {
        if value.abs_diff(CENTRE) > to.abs_diff(CENTRE) {
            *to = value;
        }
    }
    into.l2 = into.l2.max(from.l2);
    into.r2 = into.r2.max(from.r2);
}
