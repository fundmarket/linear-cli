use std::path::Path;
use std::process::Command;

fn main() {
    let hash = git(&["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=BUILD_GIT_HASH={hash}");

    for path in watched_git_paths() {
        println!("cargo:rerun-if-changed={path}");
    }
}

/// Paths whose changes can move the commit that HEAD resolves to.
///
/// `--git-path` resolves paths inside worktrees (where `.git` is a file) and
/// returns them relative to the current directory, which for a build script is
/// the package root that cargo resolves relative rerun paths against.
///
/// Cargo reruns the build script on every build while a watched path is
/// missing, so only existing paths are returned.
fn watched_git_paths() -> Vec<String> {
    let mut paths: Vec<String> = ["HEAD", "packed-refs"]
        .into_iter()
        .filter_map(|name| git(&["rev-parse", "--git-path", name]))
        .filter(|path| Path::new(path).exists())
        .collect();

    // Fails on a detached HEAD, which has no ref to watch.
    let Some(head_ref) = git(&["symbolic-ref", "-q", "HEAD"]) else {
        return paths;
    };
    let Some(ref_path) = git(&["rev-parse", "--git-path", &head_ref]) else {
        return paths;
    };
    // A ref stored only in `packed-refs` has no file of its own until the next
    // commit creates it, so watch the nearest directory that will contain it.
    if let Some(existing) = Path::new(&ref_path).ancestors().find(|p| p.exists()) {
        paths.push(existing.display().to_string());
    }
    paths
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    Some(stdout.trim().to_owned())
}
