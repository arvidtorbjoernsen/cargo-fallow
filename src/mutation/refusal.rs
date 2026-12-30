//! Finds the removed mutants that do not compile in a rebuild.
//!
//! The removal loop also removes a mutant when only its switch does not compile, so
//! a removed mutant usually needs a rebuild. The arm of a return value holds only
//! text of cargo-fallow, and its type is the return type of the function. If that
//! type has no `Default`, `Default::default()` gives the same error in the arm and in
//! the rebuild. An attribute macro can put the body in a closure with another type,
//! so a function with such an attribute needs a rebuild.
//!
//! Cargo can make two builds of one library: one for its unit tests, and one for the
//! other targets. A type can have a `Default` in only one of them, for example with
//! `#[cfg_attr(test, derive(Default))]`. So each build of the target must give the
//! error.

use std::collections::{BTreeMap, BTreeSet};

use crate::mutation::files::CrateFile;
use crate::mutation::removal::{Build, Target, owner_of_chain};
use crate::mutation::schema::{Owner, Rendered};
use crate::mutation::sites::{Shape, attribute_macro_ranges};

/// The compiler error for a type that does not implement a trait.
const TRAIT_NOT_IMPLEMENTED: &str = "E0277";

/// The targets that do not compile with one mutant.
pub struct Refusal {
    targets: BTreeSet<Target>,
    /// The compiler message.
    pub message: String,
}

impl Refusal {
    /// True when a rebuild with these target flags compiles one of the targets. A
    /// rebuild with no flags compiles each target.
    pub fn applies_to(&self, flags: &[String]) -> bool {
        flags.is_empty() || self.targets.iter().any(|target| is_built(target, flags))
    }
}

/// True when a build with these target flags compiles `target`.
fn is_built(target: &Target, flags: &[String]) -> bool {
    target.kind.iter().any(|kind| match kind.as_str() {
        // Each other target of the package links to this library.
        "lib" | "rlib" | "dylib" => true,
        // No Rust target links to this library, so only its unit tests compile it.
        "cdylib" | "staticlib" => flags.iter().any(|flag| flag == "--lib"),
        "bin" => flags
            .windows(2)
            .any(|pair| pair[0] == "--bin" && pair[1] == target.name),
        _ => false,
    })
}

/// The errors in the arms of return values, from each build of a removal loop.
pub struct Refusals<'a> {
    files: &'a [CrateFile],
    /// The mutants of a return value.
    bodies: BTreeSet<u64>,
    /// The number of builds of each target that gave one error for a mutant, and the
    /// message of that error.
    refused: BTreeMap<(u64, Target), (usize, String)>,
    /// The builds of each target, from the last build that passed.
    built: BTreeMap<Target, usize>,
}

impl<'a> Refusals<'a> {
    pub fn new(files: &'a [CrateFile]) -> Self {
        let mut bodies = BTreeSet::new();
        for file in files {
            let macros = attribute_macro_ranges(&file.original, file.edition);
            let sites = file.found.sites.iter().filter(|site| {
                let in_macro = macros.iter().any(|range| range.contains(&site.range.start));
                site.shape == Shape::Block && !in_macro
            });
            bodies.extend(sites.flat_map(|site| &site.mutants).map(|mutant| mutant.id));
        }
        Self {
            files,
            bodies,
            refused: BTreeMap::new(),
            built: BTreeMap::new(),
        }
    }

    /// Reads the result of one build of the schema in `rendered`.
    pub fn read(&mut self, rendered: &[Rendered], build: &Build) {
        if build.success {
            self.built.clone_from(&build.built);
            return;
        }
        // One build gives an error at one place one time. The engine does not use the
        // result when a crate can compile one file two times.
        let mut counts = BTreeMap::new();
        for (index, error) in build.errors.iter().enumerate() {
            let (Some(TRAIT_NOT_IMPLEMENTED), Some(target)) =
                (error.code.as_deref(), &error.target)
            else {
                continue;
            };
            for chain in &error.spans {
                if let Some((_, Owner::Arm(id))) = owner_of_chain(self.files, rendered, chain)
                    && self.bodies.contains(&id)
                {
                    let (_, count) = counts
                        .entry((id, target, chain, &error.message))
                        .or_insert((index, 0));
                    *count += 1;
                }
            }
        }
        let mut counts: Vec<_> = counts.into_iter().collect();
        counts.sort_by_key(|&(_, (index, _))| index);
        for ((id, target, _, message), (_, count)) in counts {
            let known = self.refused.entry((id, target.clone())).or_default();
            if count > known.0 {
                *known = (count, message.clone());
            }
        }
    }

    /// The mutants with a target that does not compile in any build.
    pub fn finish(self) -> BTreeMap<u64, Refusal> {
        let mut refusals = BTreeMap::new();
        for ((id, target), (count, message)) in self.refused {
            if self.built.get(&target) == Some(&count) {
                let refusal = refusals.entry(id).or_insert_with(|| Refusal {
                    targets: BTreeSet::new(),
                    message,
                });
                refusal.targets.insert(target);
            }
        }
        refusals
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mutation::plan::move_into_schema;
    use crate::mutation::removal::{CompilerError, SpanAt, render_all, site_mutants};
    use crate::mutation::schema::Mode;
    use crate::mutation::sites::find_sites;
    use crate::parse::Edition;

    const PATH: &str = "src/lib.rs";

    fn target(kind: &str) -> Target {
        Target {
            kind: vec![kind.to_owned()],
            name: "a".to_owned(),
        }
    }

    /// The number of refused mutants of `source`. A round has an error at each `needle`
    /// in each of `paths`, and then two builds of the library pass.
    fn refused(source: &str, needle: &str, paths: &[&str]) -> usize {
        let Ok(found) = find_sites(source, Edition::Edition2024, PATH) else {
            panic!("the source parses");
        };
        let mut files = [CrateFile {
            path: PATH.to_owned(),
            original: source.to_owned(),
            edition: Edition::Edition2024,
            found,
            is_root: true,
            under_cfg: false,
        }];
        move_into_schema(&mut files);
        let rendered = render_all(&files, &site_mutants(&files).collect(), Mode::Schema);
        let mut round = Build::default();
        for path in paths {
            for (start, _) in rendered[0].text.match_indices(needle) {
                round.errors.push(CompilerError {
                    code: Some(TRAIT_NOT_IMPLEMENTED.to_owned()),
                    message: "no such trait".to_owned(),
                    spans: vec![vec![SpanAt {
                        file: (*path).to_owned(),
                        start,
                        end: start + needle.len(),
                    }]],
                    target: Some(target("lib")),
                });
            }
        }
        assert!(!round.errors.is_empty(), "{}", rendered[0].text);
        let mut refusals = Refusals::new(&files);
        refusals.read(&rendered, &round);
        refusals.read(
            &rendered,
            &Build {
                success: true,
                built: [(target("lib"), 2)].into(),
                ..Build::default()
            },
        );
        refusals.finish().len()
    }

    #[test]
    fn each_build_must_give_the_same_error_in_a_return_value() {
        let value = "Default::default()";
        let both = &[PATH, PATH];
        for (source, needle, paths, count) in [
            ("fn f() -> T { g() }", value, &both[..], 1),
            // One build gives two errors in this arm, and the other build none.
            ("fn f() -> (T, T) { g() }", value, &both[..1], 0),
            // One build reads the file as two modules, and the other build has no error.
            ("fn f() -> T { g() }", value, &[PATH, "src/m/../lib.rs"], 0),
            ("fn f(a: T, b: T) { g(a + b); }", "a - b", both, 0),
            // A macro can put the body in a closure. `must_use` is no macro.
            ("#[wrap]\nimpl S { fn f() -> T { g() } }", value, both, 0),
            ("#[must_use]\nfn f() -> T { g() }", value, both, 1),
        ] {
            assert_eq!(refused(source, needle, paths), count, "{source} {paths:?}");
        }
    }

    #[test]
    fn a_refusal_applies_only_to_a_rebuild_that_compiles_the_target() {
        for (kind, flags, applies) in [
            ("lib", ["--test", "a"], true),
            ("cdylib", ["--bin", "a"], false),
            ("cdylib", ["--lib", "--test"], true),
            ("bin", ["--bin", "a"], true),
            ("bin", ["--bin", "b"], false),
        ] {
            let refusal = Refusal {
                targets: [target(kind)].into(),
                message: String::new(),
            };
            let flags = flags.map(str::to_owned);
            assert_eq!(refusal.applies_to(&flags), applies, "{kind} {flags:?}");
        }
    }
}
