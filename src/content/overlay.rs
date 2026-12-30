//! # Files that are read from memory
//!
//! The content loader can be given files that stand in for those on disk, or that are not
//! there yet ([`super::ContentConfig::overlay`]). The mission editor uses this to load the
//! game with a mission exactly as *Save* would write it, without writing anything: the same
//! loader then reads it, so a trial run or a test flight flies what a saved mission would.
//!
//! Only the files of the packs' `campaign/`, `rules/`, `missions/`, `strategy/` and `text/`
//! folders are looked up here.

use crate::formats::yaml::Node;
use std::path::{Path, PathBuf};

/// `path` with its links resolved, as far as it exists. Two names of one file then compare
/// equal, also for a file or folder that is yet to be made.
fn real(path: &Path) -> PathBuf {
    if let Ok(found) = path.canonicalize() {
        return found;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => real(parent).join(name),
        _ => path.to_path_buf(),
    }
}

/// [`super::yaml_files`] with the files of `overlay` that lie in `dir` but not on the disk,
/// all in the order of their names.
pub fn yaml_files(overlay: &[(PathBuf, String)], dir: &Path) -> Vec<PathBuf> {
    let mut files = super::yaml_files(dir);
    if overlay.is_empty() {
        return files;
    }
    let here = real(dir);
    for (file, _) in overlay {
        let Some(name) = file.file_name() else { continue };
        let inside = file.parent().is_some_and(|p| real(p) == here);
        if inside && !files.iter().any(|f| f.file_name() == Some(name)) {
            files.push(dir.join(name));
        }
    }
    files.sort();
    files
}

/// [`super::read_yaml`], but of the text in `overlay` when it has this file.
pub fn read_yaml(overlay: &[(PathBuf, String)], path: &Path) -> Result<Node, String> {
    if !overlay.is_empty() {
        let wanted = real(path);
        if let Some((_, text)) = overlay.iter().find(|(file, _)| real(file) == wanted) {
            return crate::formats::yaml::parse(text).map_err(|e| format!("{}: {}", e.line, e.message));
        }
    }
    super::read_yaml(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_in_memory_stands_in_for_one_on_disk_and_adds_one_that_is_not_there() {
        let dir = std::env::temp_dir().join(format!("oi-overlay-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("b.yaml"), "x: disk\n").unwrap();
        let overlay =
            vec![(dir.join("b.yaml"), "x: memory\n".to_string()), (dir.join("a.yaml"), "x: new\n".to_string())];
        let names: Vec<_> = yaml_files(&overlay, &dir).iter().map(|f| f.file_name().unwrap().to_owned()).collect();
        assert_eq!(names, ["a.yaml", "b.yaml"]);
        let x = |f: &str, o: &[(PathBuf, String)]| {
            read_yaml(o, &dir.join(f)).unwrap().get("x").and_then(Node::as_str).map(str::to_string)
        };
        assert_eq!(x("b.yaml", &overlay).as_deref(), Some("memory"));
        assert_eq!(x("a.yaml", &overlay).as_deref(), Some("new"));
        assert_eq!(x("b.yaml", &[]).as_deref(), Some("disk"));
        // A folder that does not exist yet holds what is given for it.
        let later = dir.join("later");
        let overlay = vec![(later.join("c.yaml"), "x: 1\n".to_string())];
        assert_eq!(yaml_files(&overlay, &later).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
