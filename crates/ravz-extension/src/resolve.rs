//! Dependency graph validation and deterministic topological ordering (`Phase 5 §8.4`).
//!
//! Order-independent guarantee: for any valid set of manifests, every permutation of registration
//! order yields the exact same resolved order (`dependencies` first; ties broken by
//! `(priority DESC, id_ascii ASC)`).

use std::collections::{BTreeMap, BTreeSet};

use ravz_doc::codes;

use crate::compat::{SemVer, VersionRange};
use crate::diagnostics::{DiagnosticSink, ExtDiag};
use crate::limits::ExtensionLimits;

/// Minimal manifest projection consumed by [`resolve_extension_order`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolvableExtension {
    pub id: String,
    pub version: SemVer,
    pub priority: i32,
    pub dependencies: Vec<DependencySpec>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DependencySpec {
    pub id: String,
    pub range: VersionRange,
    pub optional: bool,
}

/// Resolves dependencies, checks cycles (`EXT-006`), missing/unsatisfied required dependencies
/// (`EXT-005`), optional-dependency warnings, and depth ceilings (`LIM-EXT-DEPTH`), returning the
/// canonical deterministic activation order.
pub fn resolve_extension_order(
    manifests: &[ResolvableExtension],
    limits: &ExtensionLimits,
    sink: &mut DiagnosticSink,
) -> Result<Vec<String>, ExtDiag> {
    let mut by_id: BTreeMap<String, &ResolvableExtension> = BTreeMap::new();
    for m in manifests {
        if m.dependencies.len() > limits.max_dependencies {
            return Err(ExtDiag::error(
                codes::LIM_EXT_DEPENDENCIES,
                &m.id,
                format!(
                    "extension declares {} dependencies > limit {}",
                    m.dependencies.len(),
                    limits.max_dependencies
                ),
            ));
        }
        by_id.insert(m.id.clone(), m);
    }

    // Build directed edges `dep -> dependent` and in-degrees in deterministic BTree order.
    let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut direct_deps: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for id in by_id.keys() {
        dependents.insert(id.clone(), BTreeSet::new());
        in_degree.insert(id.clone(), 0);
        direct_deps.insert(id.clone(), Vec::new());
    }

    for m in by_id.values() {
        let mut seen_deps = BTreeSet::new();
        for dep in &m.dependencies {
            if dep.id == m.id {
                return Err(ExtDiag::error(
                    codes::EXT_006,
                    &m.id,
                    "extension cannot depend on itself",
                ));
            }
            if !seen_deps.insert(dep.id.clone()) {
                continue;
            }
            match by_id.get(&dep.id) {
                None => {
                    if dep.optional {
                        sink.push(
                            ExtDiag::warning(
                                codes::EXT_005,
                                &m.id,
                                format!("optional dependency '{}' is not installed", dep.id),
                            )
                            .with_related(&dep.id),
                        );
                    } else {
                        return Err(ExtDiag::error(
                            codes::EXT_005,
                            &m.id,
                            format!("required dependency '{}' is missing", dep.id),
                        )
                        .with_related(&dep.id));
                    }
                }
                Some(target) => {
                    if !dep.range.matches(target.version) {
                        if dep.optional {
                            sink.push(
                                ExtDiag::warning(
                                    codes::EXT_005,
                                    &m.id,
                                    format!(
                                        "optional dependency '{}' version {} does not satisfy '{}'",
                                        dep.id,
                                        target.version,
                                        dep.range.raw()
                                    ),
                                )
                                .with_related(&dep.id),
                            );
                        } else {
                            return Err(ExtDiag::error(
                                codes::EXT_005,
                                &m.id,
                                format!(
                                    "required dependency '{}' version {} does not satisfy '{}'",
                                    dep.id,
                                    target.version,
                                    dep.range.raw()
                                ),
                            )
                            .with_related(&dep.id));
                        }
                    } else {
                        if let Some(set) = dependents.get_mut(&dep.id) {
                            if set.insert(m.id.clone()) {
                                if let Some(deg) = in_degree.get_mut(&m.id) {
                                    *deg += 1;
                                }
                            }
                        }
                        if let Some(dd) = direct_deps.get_mut(&m.id) {
                            dd.push(dep.id.clone());
                        }
                    }
                }
            }
        }
    }

    // Deterministic Kahn topological sort picking `(priority DESC, id ASC)` among ready nodes.
    let mut ready: Vec<String> = in_degree
        .iter()
        .filter_map(|(id, &deg)| if deg == 0 { Some(id.clone()) } else { None })
        .collect();

    let sort_ready = |list: &mut Vec<String>| {
        // Sort ascending by `(priority ASC, id DESC)` so `.pop()` yields `(priority DESC, id ASC)`!
        list.sort_by(|a, b| {
            let pa = by_id.get(a).map_or(0, |m| m.priority);
            let pb = by_id.get(b).map_or(0, |m| m.priority);
            pa.cmp(&pb).then_with(|| b.cmp(a))
        });
    };
    sort_ready(&mut ready);

    let mut ordered: Vec<String> = Vec::with_capacity(by_id.len());
    let mut depth_map: BTreeMap<String, usize> = BTreeMap::new();

    while let Some(next_id) = ready.pop() {
        let my_depth = direct_deps.get(&next_id).map_or(0, |deps| {
            deps.iter()
                .filter_map(|d| depth_map.get(d))
                .copied()
                .max()
                .map_or(0, |m| m + 1)
        });
        if my_depth > limits.max_dependency_depth {
            return Err(ExtDiag::error(
                codes::LIM_EXT_DEPTH,
                &next_id,
                format!(
                    "dependency chain depth {my_depth} exceeds limit {}",
                    limits.max_dependency_depth
                ),
            ));
        }
        depth_map.insert(next_id.clone(), my_depth);
        ordered.push(next_id.clone());

        if let Some(children) = dependents.get(&next_id) {
            for child in children {
                if let Some(deg) = in_degree.get_mut(child) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.push(child.clone());
                    }
                }
            }
            sort_ready(&mut ready);
        }
    }

    if ordered.len() != by_id.len() {
        let cycle_member = in_degree
            .iter()
            .find(|(_, &deg)| deg > 0)
            .map_or_else(|| "-".to_owned(), |(id, _)| id.clone());
        return Err(ExtDiag::error(
            codes::EXT_006,
            cycle_member,
            "dependency cycle detected among extensions",
        ));
    }

    Ok(ordered)
}
