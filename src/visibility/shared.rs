//! One finding for an item in a file that more than one crate holds.
//!
//! Each target is its own crate in the graph, with its own copy of the item. The
//! rules judge each copy, because a change of the keyword must be correct in each
//! crate. The file has one keyword, so the report has one finding.

use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::live::Live;
use super::{Finding, FindingKind, Surface};
use crate::graph::{Graph, ItemId};

/// The file, the line and the column of the name of an item.
pub(super) type Place<'a> = (&'a str, u32, u32);

pub(super) fn place(graph: &Graph, item: ItemId) -> Place<'_> {
    let entry = &graph.items[item];
    (graph.item_file(entry), entry.line, entry.column)
}

/// Corrects the step of a finding that only tests need for the copies of the item in
/// other crates. A copy can have no finding: the public rules do not judge a `pub`
/// item of an example.
///
/// `#[cfg(test)]` is correct when no build without tests needs a copy. A copy that
/// nothing reaches does not change that, but code that names it needs the attribute
/// too.
pub(super) fn correct_steps(graph: &Graph, live: &Live, findings: &mut [Finding]) {
    let tested: FxHashSet<Key<'_>> = findings
        .iter()
        .filter(|finding| finding.test_only)
        .map(|finding| key(graph, finding))
        .collect();
    if tested.is_empty() {
        return;
    }
    let mut copies: FxHashMap<Place<'_>, Vec<ItemId>> = FxHashMap::default();
    for (file, line, column, ..) in &tested {
        copies.entry((*file, *line, *column)).or_default();
    }
    for item in 0..graph.items.len() {
        if let Some(copies) = copies.get_mut(&place(graph, item)) {
            copies.push(item);
        }
    }
    for finding in findings {
        if !tested.contains(&key(graph, finding)) {
            continue;
        }
        let name = &graph.items[finding.item].name;
        let others = || {
            copies[&place(graph, finding.item)]
                .iter()
                .filter(|&&copy| copy != finding.item && graph.items[copy].name == *name)
        };
        let own = !finding.test_only && live.production.contains(&finding.item);
        if own || others().any(|copy| live.production.contains(copy)) {
            finding.test_only = false;
            finding.named_outside_tests = false;
        } else {
            finding.test_only = true;
            finding.named_outside_tests |= others().any(|copy| live.named.contains(copy));
        }
    }
}

/// Removes the public findings on an item when another crate that is no library holds
/// a copy and re-exports it with `pub use`. rustc rejects that `use` when the item is
/// not `pub`. In a library, the finding on the re-export comes first.
pub(super) fn keep_reexported(graph: &Graph, surface: &Surface, findings: &mut Vec<Finding>) {
    let places: FxHashSet<(Place<'_>, &str)> = surface
        .pub_use_targets
        .iter()
        .filter(|&&item| !graph.crates[graph.items[item].krate].kind.is_library())
        .map(|&item| (place(graph, item), graph.items[item].name.as_str()))
        .collect();
    findings.retain(|finding| {
        let name = graph.items[finding.item].name.as_str();
        finding.kind == FindingKind::UnnecessaryRestricted
            || !places.contains(&(place(graph, finding.item), name))
    });
}

/// What the findings on the copies of one item have in common: the file, the
/// line, the column, the name and the kind. An `automod::dir!` call gives each of
/// its modules the same place, so the place alone is not sufficient.
pub(super) type Key<'a> = (&'a str, u32, u32, &'a str, FindingKind);

pub(super) fn key<'a>(graph: &'a Graph, finding: &Finding) -> Key<'a> {
    let item = &graph.items[finding.item];
    (
        graph.item_file(item),
        item.line,
        item.column,
        &item.name,
        finding.kind,
    )
}

/// The findings of one kind on the copies of one item.
pub(super) struct Group {
    /// The finding of the report, on the copy whose item path is first in
    /// alphabetical order.
    pub finding: Finding,
    /// The other copies.
    pub copies: Vec<ItemId>,
}

impl From<Finding> for Group {
    fn from(finding: Finding) -> Self {
        Self {
            finding,
            copies: Vec::new(),
        }
    }
}

/// Joins the findings on the copies of each item, in the order of `findings`.
/// The step `#[cfg(test)]` stays only when it is correct for each copy.
pub(super) fn groups(graph: &Graph, findings: &[Finding]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut known: FxHashMap<Key<'_>, usize> = FxHashMap::default();
    for finding in findings {
        match known.entry(key(graph, finding)) {
            Entry::Vacant(entry) => {
                entry.insert(groups.len());
                groups.push(Group::from(*finding));
            }
            Entry::Occupied(entry) => {
                let Group {
                    finding: first,
                    copies,
                } = &mut groups[*entry.get()];
                first.test_only &= finding.test_only;
                first.named_outside_tests |= finding.named_outside_tests;
                copies.push(finding.item);
            }
        }
    }
    for Group { finding, copies } in &mut groups {
        finding.named_outside_tests &= finding.test_only;
        if !copies.is_empty() {
            // The paths differ when a target also has the shared file as its root,
            // as Cargo does for `benches/data.rs`. The rows have the same order.
            copies.insert(0, finding.item);
            copies.sort_by_cached_key(|&item| graph.item_path(item));
            finding.item = copies.remove(0);
        }
    }
    groups
}
