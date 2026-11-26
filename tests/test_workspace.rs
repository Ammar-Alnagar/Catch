use catch::workspace::{load_workspace, WorkspaceManifest};
use tempfile::TempDir;

fn write_member(root: &std::path::Path, name: &str, member_name: &str) {
    let dir = root.join(name);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("catch.toml"),
        format!(
            "[package]\nname = \"{member_name}\"\nversion = \"0.1.0\"\n",
        ),
    )
    .unwrap();
    std::fs::write(dir.join("src").join("main.cpp"), "int main(){}\n").unwrap();
}

fn write_workspace_toml(root: &std::path::Path, content: &str) {
    std::fs::write(root.join("catch.toml"), content).unwrap();
}

// ── Basic loading ────────────────────────────────────────────────────────────

#[test]
fn test_workspace_load_basic() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    write_member(root, "app", "app");
    write_member(root, "lib", "mylib");
    write_workspace_toml(
        root,
        "[workspace]\nmembers = [\"app\", \"lib\"]\n",
    );

    let ws = load_workspace(root).unwrap();
    assert_eq!(ws.members.len(), 2);
    let names: Vec<&str> = ws.members.iter().map(|m| m.name.as_str()).collect();
    assert!(names.contains(&"app"));
    assert!(names.contains(&"mylib"));
}

#[test]
fn test_workspace_glob_expansion() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    // packages/foo, packages/bar
    write_member(root, "packages/foo", "foo");
    write_member(root, "packages/bar", "bar");
    write_workspace_toml(
        root,
        "[workspace]\nmembers = [\"packages/*\"]\n",
    );

    let ws = load_workspace(root).unwrap();
    assert_eq!(ws.members.len(), 2);
    let names: Vec<&str> = ws.members.iter().map(|m| m.name.as_str()).collect();
    assert!(names.contains(&"foo"));
    assert!(names.contains(&"bar"));
}

#[test]
fn test_workspace_exclude() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    write_member(root, "packages/keep", "keep");
    write_member(root, "packages/skip", "skip");
    write_workspace_toml(
        root,
        "[workspace]\nmembers = [\"packages/*\"]\nexclude = [\"packages/skip\"]\n",
    );

    let ws = load_workspace(root).unwrap();
    assert_eq!(ws.members.len(), 1);
    assert_eq!(ws.members[0].name, "keep");
}

// ── Duplicate name detection ─────────────────────────────────────────────────

#[test]
fn test_workspace_duplicate_name_error() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    write_member(root, "a", "same_name");
    write_member(root, "b", "same_name");
    write_workspace_toml(
        root,
        "[workspace]\nmembers = [\"a\", \"b\"]\n",
    );

    let result = load_workspace(root);
    assert!(result.is_err());
    let msg = result.unwrap_err().to_string().to_lowercase();
    assert!(
        msg.contains("duplicate") || msg.contains("same_name"),
        "expected 'duplicate' or 'same_name' in: {msg}"
    );
}

// ── Empty workspace ──────────────────────────────────────────────────────────

#[test]
fn test_workspace_empty_members_errors() {
    // The implementation requires at least one member
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    write_workspace_toml(root, "[workspace]\nmembers = []\n");

    let result = load_workspace(root);
    assert!(result.is_err(), "empty members should return an error");
    let msg = result.unwrap_err().to_string().to_lowercase();
    assert!(
        msg.contains("member") || msg.contains("empty") || msg.contains("least"),
        "unexpected error: {msg}"
    );
}

// ── Manifest parsing ─────────────────────────────────────────────────────────

#[test]
fn test_workspace_manifest_parses_default_members() {
    let content = r#"
[workspace]
members = ["a", "b"]
default_members = ["a"]
"#;
    let manifest: WorkspaceManifest = toml::from_str(content).unwrap();
    assert_eq!(manifest.workspace.members, vec!["a", "b"]);
    assert_eq!(manifest.workspace.default_members, vec!["a"]);
}
