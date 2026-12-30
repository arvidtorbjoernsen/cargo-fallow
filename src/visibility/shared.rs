//! One finding for an item in a file that more than one crate holds.
//!
//! Each target is its own crate in the graph, with its own copy of the item. The
//! rules judge each copy, because a change of the keyword must be correct in each
//! crate. The file has one keyword, so the report has one finding.

use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::live::Live;
use super::{Finding, FindingKind};
use crate::graph::{Graph, ItemId};

/// The file, the line and the column of the name of an item.
pub(super) type Place<'a> = (&'a str, u32, u32);

pub(super) fn place(graph: &Graph, item: ItemId) -> Place<'_> {
    let entry = &graph.items[item];
    (graph.item_file(entry), entry.line, entry.column)
}

/// Removes the step `#[cfg(test)]` from an item when a build without tests needs a
/// copy of it. The copy can have no finding: the public rules do not judge a `pub`
/// item of an example.
pub(super) fn correct_steps(graph: &Graph, live: &Live, findings: &mut [Finding]) {
    let places: FxHashSet<Place<'_>> = findings
        .iter()
        .filter(|finding| finding.test_only)
        .map(|finding| place(graph, finding.item))
        .collect();
    if places.is_empty() {
        return;
    }
    let needed: FxHashSet<(Place<'_>, &str)> = live
        .production
        .iter()
        .map(|&item| (place(graph, item), graph.items[item].name.as_str()))
        .filter(|(place, _)| places.contains(place))
        .collect();
    for finding in findings {
        let name = graph.items[finding.item].name.as_str();
        if finding.test_only && needed.contains(&(place(graph, finding.item), name)) {
            finding.test_only = false;
            finding.named_outside_tests = false;
        }
    }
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
