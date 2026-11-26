use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use crate::config::{parse_config, CatchConfig, DependencyConfig, PackageConfig};
use crate::deps::detect_dependency_conflicts;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WorkspaceConfig {
    #[serde(default)]
    pub members: Vec<String>,
    #[serde(default)]
    pub default_members: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceManifest {
    pub workspace: WorkspaceConfig,
    #[serde(default)]
    pub package: Option<PackageConfig>,
}

#[derive(Debug, Clone)]
pub struct WorkspaceMember {
    pub name: String,
    pub rel_path: String,
    pub dir: PathBuf,
    pub config: CatchConfig,
}

#[derive(Debug, Clone)]
pub struct LoadedWorkspace {
    #[allow(dead_code)]
    pub root_dir: PathBuf,
    pub manifest: WorkspaceManifest,
    pub members: Vec<WorkspaceMember>,
}

pub fn has_workspace_section(config_path: &Path) -> bool {
    let Ok(content) = std::fs::read_to_string(config_path) else {
        return false;
    };
    let Ok(val) = toml::from_str::<toml::Value>(&content) else {
        return false;
    };
    val.get("workspace").map(|w| w.is_table()).unwrap_or(false)
}

/// Expand a workspace member pattern (supports exact paths and trailing `/*` globs).
fn expand_member_pattern(root_dir: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
    let normalized = pattern.trim().trim_end_matches('/');
    if normalized.is_empty() {
        return Ok(Vec::new());
    }

    if let Some(prefix) = normalized.strip_suffix("/*") {
        let base = if prefix.is_empty() {
            root_dir.to_path_buf()
        } else {
            root_dir.join(prefix)
        };
        if !base.is_dir() {
            return Ok(Vec::new());
        }
        let mut dirs = Vec::new();
        for entry in std::fs::read_dir(&base)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() && path.join("catch.toml").is_file() {
                dirs.push(path);
            }
        }
        dirs.sort();
        Ok(dirs)
    } else {
        let dir = root_dir.join(normalized);
        if !dir.is_dir() {
            bail!(
                "Workspace member directory '{}' does not exist",
                dir.display()
            );
        }
        if !dir.join("catch.toml").is_file() {
            bail!(
                "Workspace member '{}' is missing catch.toml",
                dir.display()
            );
        }
        Ok(vec![dir])
    }
}

pub fn load_workspace(root_dir: &Path) -> Result<LoadedWorkspace> {
    let config_path = root_dir.join("catch.toml");
    let content = std::fs::read_to_string(&config_path)
        .with_context(|| format!("Failed to read {}", config_path.display()))?;
    let manifest: WorkspaceManifest = toml::from_str(&content)
        .map_err(|e| anyhow!("Failed to parse workspace {}: {}", config_path.display(), e))?;

    if manifest.workspace.members.is_empty() && manifest.package.is_none() {
        bail!(
            "Workspace in {} must define at least one member in [workspace].members",
            config_path.display()
        );
    }

    let exclude_set: HashSet<PathBuf> = manifest
        .workspace
        .exclude
        .iter()
        .map(|p| root_dir.join(p.trim_end_matches('/')))
        .collect();

    let mut seen_dirs = HashSet::new();
    let mut member_dirs = Vec::new();

    if manifest.package.is_some() {
        seen_dirs.insert(root_dir.to_path_buf());
        member_dirs.push(root_dir.to_path_buf());
    }

    for pattern in &manifest.workspace.members {
        for dir in expand_member_pattern(root_dir, pattern)? {
            if exclude_set.contains(&dir) {
                continue;
            }
            if seen_dirs.insert(dir.clone()) {
                member_dirs.push(dir);
            }
        }
    }

    if member_dirs.is_empty() {
        bail!("Workspace has no valid members in {}", root_dir.display());
    }

    let mut members = Vec::new();
    let mut seen_names = BTreeMap::new();
    for dir in member_dirs {
        let cfg = parse_config(&dir.join("catch.toml"))
            .with_context(|| format!("Invalid workspace member at {}", dir.display()))?;
        let rel_path = dir
            .strip_prefix(root_dir)
            .unwrap_or(&dir)
            .to_string_lossy()
            .replace('\\', "/");
        let rel_display = if rel_path.is_empty() {
            ".".to_string()
        } else {
            rel_path
        };

        if let Some(prev) = seen_names.insert(cfg.package.name.clone(), rel_display.clone()) {
            bail!(
                "Duplicate package name '{}' in workspace ('{}' and '{}')",
                cfg.package.name,
                prev,
                rel_display
            );
        }

        members.push(WorkspaceMember {
            name: cfg.package.name.clone(),
            rel_path: rel_display,
            dir,
            config: cfg,
        });
    }

    // Order members topologically when one member has a path dependency on another member
    let ordered = order_workspace_members(members)?;

    // Validate dependency consistency across the workspace
    let mut all_deps: Vec<(String, String, DependencyConfig)> = Vec::new();
    for m in &ordered {
        for (dep_name, dep) in &m.config.dependencies {
            all_deps.push((m.name.clone(), dep_name.clone(), dep.clone()));
        }
    }
    detect_dependency_conflicts(&all_deps)?;

    Ok(LoadedWorkspace {
        root_dir: root_dir.to_path_buf(),
        manifest,
        members: ordered,
    })
}

fn order_workspace_members(members: Vec<WorkspaceMember>) -> Result<Vec<WorkspaceMember>> {
    let dir_to_idx: BTreeMap<PathBuf, usize> = members
        .iter()
        .enumerate()
        .map(|(i, m)| {
            (
                std::fs::canonicalize(&m.dir).unwrap_or_else(|_| m.dir.clone()),
                i,
            )
        })
        .collect();

    let mut deps_for: Vec<Vec<usize>> = vec![Vec::new(); members.len()];
    for (i, m) in members.iter().enumerate() {
        for dep in m.config.dependencies.values() {
            if let Some(ref p) = dep.path {
                let raw = if Path::new(p).is_absolute() {
                    PathBuf::from(p)
                } else {
                    m.dir.join(p)
                };
                let canon = std::fs::canonicalize(&raw).unwrap_or(raw);
                if let Some(&dep_idx) = dir_to_idx.get(&canon) {
                    if dep_idx != i {
                        deps_for[i].push(dep_idx);
                    }
                }
            }
        }
    }

    let mut state = vec![0u8; members.len()]; // 0=unvisited, 1=visiting, 2=done
    let mut order = Vec::with_capacity(members.len());

    fn dfs(
        idx: usize,
        deps_for: &[Vec<usize>],
        members: &[WorkspaceMember],
        state: &mut [u8],
        order: &mut Vec<usize>,
    ) -> Result<()> {
        if state[idx] == 2 {
            return Ok(());
        }
        if state[idx] == 1 {
            bail!(
                "Cyclic path dependency detected involving workspace member '{}'",
                members[idx].name
            );
        }
        state[idx] = 1;
        for &dep in &deps_for[idx] {
            dfs(dep, deps_for, members, state, order)?;
        }
        state[idx] = 2;
        order.push(idx);
        Ok(())
    }

    for i in 0..members.len() {
        dfs(i, &deps_for, &members, &mut state, &mut order)?;
    }

    let mut opt_members: Vec<Option<WorkspaceMember>> = members.into_iter().map(Some).collect();
    Ok(order
        .into_iter()
        .filter_map(|i| opt_members[i].take())
        .collect())
}

pub fn select_workspace_members<'a>(
    ws: &'a LoadedWorkspace,
    package_filter: Option<&str>,
) -> Result<Vec<&'a WorkspaceMember>> {
    if let Some(pkg) = package_filter {
        let found = ws
            .members
            .iter()
            .find(|m| m.name == pkg)
            .ok_or_else(|| anyhow!("Package '{}' not found in workspace", pkg))?;
        return Ok(vec![found]);
    }

    if !ws.manifest.workspace.default_members.is_empty() {
        let mut selected = Vec::new();
        for def in &ws.manifest.workspace.default_members {
            let found = ws
                .members
                .iter()
                .find(|m| m.name == *def || m.rel_path == *def)
                .ok_or_else(|| anyhow!("default_members entry '{}' not found in workspace", def))?;
            selected.push(found);
        }
        return Ok(selected);
    }

    Ok(ws.members.iter().collect())
}
