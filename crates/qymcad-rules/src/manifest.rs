//! A crate manifest read for its package name and its dependencies, with the standard library only: the rules need
//! the names in the dependency tables, not the whole TOML language.

use std::path::{Path, PathBuf};

/// The table a dependency is declared in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepSection {
    /// `[dependencies]`, also under a `[target.*]` table.
    Normal,
    /// `[build-dependencies]`, also under a `[target.*]` table.
    Build,
    /// `[dev-dependencies]`, also under a `[target.*]` table.
    Dev,
}

/// One dependency of a crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    /// The dependency's name as the manifest writes it.
    pub name: String,
    /// The table it is declared in.
    pub section: DepSection,
    /// The line of the manifest, counted from 1.
    pub line: usize,
}

/// The parts of one `Cargo.toml` the rules read.
#[derive(Clone, Debug)]
pub struct Manifest {
    path: PathBuf,
    package: String,
    dependencies: Vec<Dependency>,
}

impl Manifest {
    /// Reads a manifest's text. A manifest without `[package] name` is named after its crate folder.
    #[must_use]
    pub fn parse(folder: &str, path: &Path, text: &str) -> Manifest {
        let mut package = None;
        let mut dependencies = Vec::new();
        let mut table = Table::Other;
        for (index, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            if let Some(header) = line.strip_prefix('[') {
                let header = header.trim_start_matches('[').trim_end_matches(']').trim();
                table = Table::of_header(header);
                if let Table::OneDependency(section) = table {
                    let name = header.rsplit('.').next().unwrap_or_default().trim_matches('"').to_owned();
                    dependencies.push(Dependency { name, section, line: index + 1 });
                }
                continue;
            }
            let Some(key) = line.split('=').next().map(str::trim) else { continue };
            match table {
                Table::Package if key == "name" => {
                    let value = line.split_once('=').map(|split| split.1.trim().trim_matches('"').to_owned());
                    package = package.or(value);
                }
                Table::Dependencies(section) => {
                    let name = key.split('.').next().unwrap_or_default().trim_matches('"').to_owned();
                    dependencies.push(Dependency { name, section, line: index + 1 });
                }
                Table::Package | Table::OneDependency(_) | Table::Other => {}
            }
        }
        Manifest { path: path.to_path_buf(), package: package.unwrap_or_else(|| folder.to_owned()), dependencies }
    }

    /// The manifest file, relative to the workspace root.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The package name.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// Every dependency, in the order the manifest declares them.
    #[must_use]
    pub fn dependencies(&self) -> &[Dependency] {
        &self.dependencies
    }
}

/// The table a line of the manifest belongs to.
#[derive(Clone, Copy)]
enum Table {
    Package,
    /// A table of dependencies, one per line.
    Dependencies(DepSection),
    /// A table for one dependency, `[dependencies.name]`.
    OneDependency(DepSection),
    Other,
}

impl Table {
    fn of_header(header: &str) -> Table {
        if header == "package" {
            return Table::Package;
        }
        let parts: Vec<&str> = header.split('.').collect();
        let inner = if parts.first() == Some(&"target") { parts.get(2..).unwrap_or_default() } else { &parts[..] };
        let section = match inner.first().copied() {
            Some("dependencies") => DepSection::Normal,
            Some("build-dependencies") => DepSection::Build,
            Some("dev-dependencies") => DepSection::Dev,
            _ => return Table::Other,
        };
        if inner.len() > 1 { Table::OneDependency(section) } else { Table::Dependencies(section) }
    }
}
