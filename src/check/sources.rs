//! # Where each definition is written
//!
//! The loader merges all packs' files into one ruleset and forgets where things stood. To say
//! "this is in `mypack/missions/a.yaml`, line 12", the validator reads the files of the active
//! packs once more and keeps the parsed trees, which carry line numbers.

use crate::content::{yaml_files, Content};
use crate::formats::yaml::Node;

/// The folders of a pack that hold definitions.
const FOLDERS: [&str; 6] = ["campaign", "rules", "missions", "strategy", "scenarios", "cutscenes"];

/// One parsed file.
pub struct SourceFile {
    /// Index of the pack in load order.
    pub pack: usize,
    /// `<pack id>/<folder>/<name>`, as the loader names it.
    pub name: String,
    /// The folder it is in.
    pub folder: &'static str,
    /// Its tree.
    pub doc: Node,
}

/// All the parsed files of the active packs, in load order.
pub struct Sources {
    /// The files; a later one wins over an earlier one.
    pub files: Vec<SourceFile>,
}

impl Sources {
    /// Reads them. A file that does not parse is left out: the loader has reported it.
    pub fn read(content: &Content) -> Sources {
        let mut files = Vec::new();
        for (pack, p) in content.packs.iter().enumerate() {
            for folder in FOLDERS {
                for path in yaml_files(&p.dir.join(folder)) {
                    let name = format!("{}/{folder}/{}", p.id, path.file_name().unwrap_or_default().to_string_lossy());
                    if let Ok(doc) = crate::content::read_yaml(&path) {
                        files.push(SourceFile { pack, name, folder, doc });
                    }
                }
            }
        }
        Sources { files }
    }

    /// The file and line of the place `section.id.path…`: of the file whose tree goes
    /// deepest along it, and among equals the last loaded (a mod over its base).
    pub fn find(&self, section: &str, id: &str, path: &str) -> Option<(&str, u32)> {
        let mut best: Option<(usize, &str, u32)> = None;
        // Scenarios and cutscenes are one definition a file, named by `id:`.
        let own_file = section == "scenarios" || section == "cutscenes";
        for file in &self.files {
            let start = if own_file {
                let is = file.doc.get("id").and_then(Node::as_str) == Some(id);
                (file.folder == section && is).then_some(&file.doc)
            } else {
                file.doc.get(section).and_then(|s| if id.is_empty() { Some(s) } else { child(s, id) })
            };
            let Some(mut node) = start else { continue };
            let mut depth = 0;
            for key in path.split(['.', '[', ']']).filter(|k| !k.is_empty()) {
                let next = match key.parse::<usize>() {
                    Ok(k) => node.as_seq().and_then(|s| s.get(k)),
                    Err(_) => child(node, key),
                };
                let Some(next) = next else { break };
                node = next;
                depth += 1;
            }
            if best.is_none_or(|(d, ..)| depth >= d) {
                best = Some((depth, &file.name, node.line));
            }
        }
        best.map(|(_, file, line)| (file, line))
    }
}

/// A map's entry by id (ids do not mind case).
fn child<'a>(node: &'a Node, key: &str) -> Option<&'a Node> {
    node.as_map()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
}
