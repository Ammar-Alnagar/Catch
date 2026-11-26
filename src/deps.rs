use anyhow::{anyhow, bail, Result};
use semver::{Version, VersionReq};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use which::which;

use crate::config::DependencyConfig;
use crate::runner::run_command;

/// Determine Catch's shared dependency cache root.
/// Respects `CATCH_CACHE_DIR` when set, otherwise defaults to `~/.cache/catch` (Unix)
/// or `%LOCALAPPDATA%\catch` (Windows).
pub fn global_cache_dir() -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os("CATCH_CACHE_DIR") {
        let path = PathBuf::from(custom);
        if !path.as_os_str().is_empty() {
            return Some(path);
        }
    }

    if cfg!(windows) {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            return Some(PathBuf::from(local_app_data).join("catch"));
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return Some(PathBuf::from(profile).join(".cache").join("catch"));
        }
        None
    } else {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache").join("catch"))
    }
}

pub fn cached_git_source_path(cache_root: &Path, dep_name: &str, commit: &str) -> PathBuf {
    let safe_name: String = dep_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let short_commit: String = commit.chars().take(16).collect();
    cache_root
        .join("sources")
        .join(format!("{}-{}", safe_name, short_commit))
}

/// Ensure a locked git commit is cached under `<cache_root>/sources/<name>-<commit>`.
/// Returns `Some(path)` if already cached or fetched successfully, or `None` if caching
/// could not be completed (letting CMake FetchContent handle it as fallback).
pub fn ensure_git_source_cached(
    dep_name: &str,
    url: &str,
    commit: &str,
    verbose: bool,
) -> Option<PathBuf> {
    if std::env::var_os("CATCH_NO_CACHE").is_some() {
        return None;
    }
    let cache_root = global_cache_dir()?;
    let target_dir = cached_git_source_path(&cache_root, dep_name, commit);
    if target_dir.is_dir() && target_dir.join("CMakeLists.txt").exists() {
        if verbose {
            println!(
                "Using cached dependency '{}' from {}",
                dep_name,
                target_dir.display()
            );
        }
        return Some(target_dir);
    }

    if which("git").is_err() {
        return None;
    }

    let sources_root = cache_root.join("sources");
    if std::fs::create_dir_all(&sources_root).is_err() {
        return None;
    }

    let tmp_dir = sources_root.join(format!(
        ".tmp-{}-{}",
        dep_name,
        &commit[..commit.len().min(8)]
    ));
    if tmp_dir.exists() {
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
    if std::fs::create_dir_all(&tmp_dir).is_err() {
        return None;
    }

    let ok = (|| -> Result<()> {
        run_command(["git", "init", "-q"], Some(&tmp_dir), verbose, true, true)?;
        run_command(
            ["git", "remote", "add", "origin", url],
            Some(&tmp_dir),
            verbose,
            true,
            true,
        )?;
        let shallow_ok = run_command(
            ["git", "fetch", "--depth", "1", "-q", "origin", commit],
            Some(&tmp_dir),
            verbose,
            true,
            true,
        )
        .is_ok();
        if !shallow_ok {
            run_command(
                ["git", "fetch", "-q", "origin"],
                Some(&tmp_dir),
                verbose,
                true,
                true,
            )?;
        }
        run_command(
            ["git", "checkout", "-q", "--detach", commit],
            Some(&tmp_dir),
            verbose,
            true,
            true,
        )?;
        Ok(())
    })();

    if ok.is_ok() {
        if target_dir.exists() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Some(target_dir);
        }
        if std::fs::rename(&tmp_dir, &target_dir).is_ok() {
            if verbose {
                println!(
                    "Cached dependency '{}' at {}",
                    dep_name,
                    target_dir.display()
                );
            }
            return Some(target_dir);
        }
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
    None
}

/// Select the highest `(tag, commit)` from `(tag, commit)` pairs that satisfies all `reqs`.
pub fn resolve_matching_tag_from_tags(
    tags: &[(String, String)],
    reqs: &[&VersionReq],
) -> Option<(String, String)> {
    let mut matches: Vec<(Version, String, String)> = Vec::new();
    for (tag, commit) in tags {
        let version_str = tag.strip_prefix('v').unwrap_or(tag);
        let Ok(version) = Version::parse(version_str) else {
            continue;
        };
        if reqs.iter().all(|req| req.matches(&version)) {
            matches.push((version, tag.clone(), commit.clone()));
        }
    }
    matches.sort_by(|a, b| a.0.cmp(&b.0));
    matches.pop().map(|(_, tag, commit)| (tag, commit))
}

/// Resolve multiple intersecting semver requirements against a remote git repository's tags.
pub fn resolve_version_tags_multi(url: &str, reqs: &[&VersionReq]) -> Result<(String, String)> {
    let output = run_command(
        ["git", "ls-remote", "--tags", "--refs", url],
        None,
        false,
        true,
        true,
    )
    .map_err(|e| {
        anyhow!(
            "Failed to query git tags from '{}': {}. Ensure 'git' is installed (run 'catch doctor') and the repository is reachable.",
            url,
            e
        )
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tags = Vec::new();
    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        let (Some(commit), Some(ref_name)) = (parts.next(), parts.next()) else {
            continue;
        };
        let Some(tag) = ref_name.strip_prefix("refs/tags/") else {
            continue;
        };
        tags.push((tag.to_string(), commit.to_string()));
    }

    resolve_matching_tag_from_tags(&tags, reqs).ok_or_else(|| {
        let reqs_str = reqs
            .iter()
            .map(|r| r.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        anyhow!(
            "No git tag matching all version requirements [{}] found for {}",
            reqs_str,
            url
        )
    })
}

/// Validate a collection of `(owner_package, dep_name, DependencyConfig)` declarations for conflicts.
/// Detects incompatible sources, targets, git refs, or incompatible semver ranges.
pub fn detect_dependency_conflicts(specs: &[(String, String, DependencyConfig)]) -> Result<()> {
    let mut by_name: BTreeMap<String, Vec<(String, DependencyConfig)>> = BTreeMap::new();
    for (owner, dep_name, dep) in specs {
        by_name
            .entry(dep_name.clone())
            .or_default()
            .push((owner.clone(), dep.clone()));
    }

    for (dep_name, entries) in &by_name {
        if entries.len() <= 1 {
            continue;
        }
        let (first_owner, first) = &entries[0];
        let mut version_reqs: Vec<(&str, VersionReq)> = Vec::new();
        if let Some(ref v) = first.version {
            version_reqs.push((first_owner.as_str(), VersionReq::parse(v)?));
        }

        for (owner, dep) in &entries[1..] {
            if first.kind_label() != dep.kind_label() || first.source_label() != dep.source_label()
            {
                bail!(
                    "Dependency conflict for '{}': '{}' requires {} '{}', while '{}' requires {} '{}'",
                    dep_name,
                    first_owner,
                    first.kind_label(),
                    first.source_label(),
                    owner,
                    dep.kind_label(),
                    dep.source_label()
                );
            }
            if first.target != dep.target {
                bail!(
                    "Dependency target conflict for '{}': '{}' uses target {:?}, while '{}' uses target {:?}",
                    dep_name,
                    first_owner,
                    first.target,
                    owner,
                    dep.target
                );
            }
            if first.tag != dep.tag || first.branch != dep.branch || first.rev != dep.rev {
                bail!(
                    "Dependency ref conflict for '{}': '{}' requests {:?}, while '{}' requests {:?}",
                    dep_name,
                    first_owner,
                    first.requested_ref(),
                    owner,
                    dep.requested_ref()
                );
            }
            if let Some(ref v) = dep.version {
                version_reqs.push((owner.as_str(), VersionReq::parse(v)?));
            }
        }

        // Check for disjoint semver ranges when multiple version specs exist
        if version_reqs.len() > 1 {
            for i in 0..version_reqs.len() {
                for j in (i + 1)..version_reqs.len() {
                    if !version_reqs_could_overlap(&version_reqs[i].1, &version_reqs[j].1) {
                        bail!(
                            "Incompatible version ranges for dependency '{}': '{}' requires '{}', while '{}' requires '{}'",
                            dep_name,
                            version_reqs[i].0,
                            version_reqs[i].1,
                            version_reqs[j].0,
                            version_reqs[j].1
                        );
                    }
                }
            }
        }
    }

    // Check same git URL aliased under different dependency names with conflicting refs
    let mut by_url: HashMap<String, Vec<(String, String, DependencyConfig)>> = HashMap::new();
    for (owner, dep_name, dep) in specs {
        if let Some(ref url) = dep.git {
            let norm = url.trim_end_matches('/').trim_end_matches(".git").to_string();
            by_url
                .entry(norm)
                .or_default()
                .push((owner.clone(), dep_name.clone(), dep.clone()));
        }
    }
    for (url, entries) in by_url {
        let first_name = &entries[0].1;
        let first_ref = entries[0].2.requested_ref();
        for (owner, dep_name, dep) in &entries[1..] {
            if dep_name != first_name && dep.requested_ref() != first_ref {
                bail!(
                    "Dependency conflict: '{}' (in '{}') and '{}' (in '{}') point to the same repository '{}' with different refs ({:?} vs {:?})",
                    first_name,
                    entries[0].0,
                    dep_name,
                    owner,
                    url,
                    first_ref,
                    dep.requested_ref()
                );
            }
        }
    }

    Ok(())
}

/// Heuristic check checking whether two semver requirements share at least one plausible version.
pub fn version_reqs_could_overlap(a: &VersionReq, b: &VersionReq) -> bool {
    for major in 0..=30 {
        for minor in [0, 1, 2, 5, 10, 20] {
            for patch in [0, 1, 2, 5, 10] {
                let v = Version::new(major, minor, patch);
                if a.matches(&v) && b.matches(&v) {
                    return true;
                }
            }
        }
    }
    // Check comparator bounds directly in case major > 30
    a.comparators.iter().all(|c| {
        let sample = Version::new(c.major, c.minor.unwrap_or(0), c.patch.unwrap_or(0));
        a.matches(&sample) && b.matches(&sample)
    }) || b.comparators.iter().all(|c| {
        let sample = Version::new(c.major, c.minor.unwrap_or(0), c.patch.unwrap_or(0));
        a.matches(&sample) && b.matches(&sample)
    })
}

/// Locate the vcpkg root directory if installed (`VCPKG_ROOT`, `vcpkg` in PATH, or `~/vcpkg`).
pub fn find_vcpkg_root() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(root) = std::env::var_os("VCPKG_ROOT") {
        let p = PathBuf::from(root);
        if !p.as_os_str().is_empty() {
            candidates.push(p);
        }
    }
    if let Ok(vcpkg_bin) = which("vcpkg") {
        if let Some(parent) = vcpkg_bin.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join("vcpkg"));
    }

    candidates.into_iter().find(|candidate| {
        candidate
            .join("scripts")
            .join("buildsystems")
            .join("vcpkg.cmake")
            .is_file()
    })
}

pub fn vcpkg_toolchain_file() -> Result<PathBuf> {
    let root = find_vcpkg_root().ok_or_else(|| {
        anyhow!(
            "vcpkg dependencies are configured, but vcpkg was not found. \
             Set VCPKG_ROOT or add 'vcpkg' to PATH, then run 'catch doctor'."
        )
    })?;
    Ok(root
        .join("scripts")
        .join("buildsystems")
        .join("vcpkg.cmake"))
}

/// Generate a `conanfile.txt` and invoke `conan install` for Conan binary dependencies.
/// Returns the generated `conan_toolchain.cmake` path.
pub fn prepare_conan_toolchain(
    build_dir: &Path,
    build_type: &str,
    conan_pkgs: &[String],
    verbose: bool,
) -> Result<PathBuf> {
    if which("conan").is_err() {
        bail!(
            "Conan dependencies are configured, but 'conan' was not found in PATH. \
             Install Conan 2.x and run 'catch doctor'."
        );
    }

    let conan_dir = build_dir.join(".catch-conan");
    std::fs::create_dir_all(&conan_dir)?;

    let mut content = String::from("[requires]\n");
    for pkg in conan_pkgs {
        content.push_str(pkg);
        content.push('\n');
    }
    content.push_str("\n[generators]\nCMakeDeps\nCMakeToolchain\n");

    let conanfile_path = conan_dir.join("conanfile.txt");
    let needs_install = !conan_dir.join("conan_toolchain.cmake").exists()
        || std::fs::read_to_string(&conanfile_path).ok().as_deref() != Some(content.as_str());

    std::fs::write(&conanfile_path, &content)?;

    if needs_install {
        let bt_arg = format!("build_type={}", build_type);
        let conan_dir_str = conan_dir.to_string_lossy().to_string();
        let cmd = vec![
            "conan",
            "install",
            &conan_dir_str,
            "--output-folder",
            &conan_dir_str,
            "--build=missing",
            "-s",
            &bt_arg,
        ];
        run_command(&cmd, Some(build_dir), verbose, true, false)?;
    }

    let toolchain = conan_dir.join("conan_toolchain.cmake");
    if !toolchain.exists() {
        bail!(
            "Conan did not produce '{}'. Verify your Conan profile ('conan profile detect').",
            toolchain.display()
        );
    }
    Ok(toolchain)
}
