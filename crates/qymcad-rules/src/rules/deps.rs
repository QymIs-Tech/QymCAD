//! The dependency table: every crate depends only on crates of lower layers ([`crate::LAYER_TABLE`]), or on the
//! crates of its own layer that [`crate::SAME_LAYER_SIGHT`] and the resources order allow; no crate of
//! layers 0-8 depends on the interface toolkit or on the words; only the program and the harness depend on the kernel
//! implementation; a workbench sees the modules below it and nothing else, the session left out. Dev-dependencies are
//! not checked: a test may reach for a higher crate without the product depending on it.

use crate::layers::{
    KERNEL_CRATE, KERNEL_USERS, Kind, LAST_TOOLKIT_FREE_LAYER, TOOLKIT_PREFIXES, WORDS_CRATE, WORKBENCH_BLIND, row_of,
    sight_in_layer,
};
use crate::{Breach, DepSection, Dependency, Manifest, Reads, Rule, SourceTree};

/// The prefix of this workspace's crate names.
const OWN_PREFIX: &str = "qymcad";

/// Every crate depends only on what the layer table allows it.
#[derive(Clone, Copy, Debug, Default)]
pub struct DependencyTable;

impl Rule for DependencyTable {
    fn name(&self) -> &'static str {
        "dependency table"
    }

    fn reads(&self) -> Reads {
        Reads::Manifests
    }

    fn check(&self, tree: &SourceTree) -> Vec<Breach> {
        let mut breaches = Vec::new();
        for manifest in tree.manifests() {
            check_manifest(manifest, &mut breaches);
        }
        breaches
    }
}

fn check_manifest(manifest: &Manifest, breaches: &mut Vec<Breach>) {
    let name = manifest.package();
    let Some(me) = row_of(name) else {
        breaches.push(Breach::new(manifest.path(), 0, format!("crate `{name}` is not in the layer table")));
        return;
    };
    for dep in manifest.dependencies().iter().filter(|dep| dep.section != DepSection::Dev) {
        let mut refuse = |why: String| breaches.push(Breach::new(manifest.path(), dep.line, why));
        let dep_name = dep.name.as_str();
        if me.layer <= LAST_TOOLKIT_FREE_LAYER && is_toolkit(dep) {
            refuse(format!("`{name}` (layer {}) depends on the interface toolkit `{dep_name}`", me.layer));
        }
        if !dep_name.starts_with(OWN_PREFIX) {
            continue;
        }
        if me.layer <= LAST_TOOLKIT_FREE_LAYER && dep_name == WORDS_CRATE && name != WORDS_CRATE {
            refuse(format!("`{name}` (layer {}) depends on `{WORDS_CRATE}`: return phrases instead", me.layer));
        }
        if dep_name == KERNEL_CRATE && !KERNEL_USERS.contains(&name) {
            refuse(format!("`{name}` depends on `{KERNEL_CRATE}`: only the program and the harness may"));
        }
        let Some(other) = row_of(dep_name) else {
            refuse(format!("`{name}` depends on `{dep_name}`, which is not in the layer table"));
            continue;
        };
        if me.kind == Kind::Workbench && (other.kind != Kind::Module || WORKBENCH_BLIND.contains(&dep_name)) {
            refuse(format!("workbench `{name}` depends on `{dep_name}`, which a workbench does not see"));
        }
        let lower = other.layer < me.layer
            || (other.layer == me.layer
                && (me.within.may_read(other.within) || sight_in_layer(name).contains(&dep_name)));
        if !lower {
            refuse(format!(
                "`{name}` (layer {}) depends on `{dep_name}` (layer {}): a crate depends on lower layers only",
                me.layer, other.layer
            ));
        }
    }
}

fn is_toolkit(dep: &Dependency) -> bool {
    TOOLKIT_PREFIXES.iter().any(|prefix| dep.name.starts_with(prefix))
}
