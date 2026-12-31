//! # Missions as the editor handles them
//!
//! The logic of the mission editor ([`crate::app::editor`]), without any drawing, so that it
//! is tested on real folders:
//!
//! - [`Library`] is one mod or pack of the player's together with what it builds on: which
//!   missions there are, where each comes from, their texts; and the things done to whole
//!   missions (new, copy, rename, remove);
//! - [`Doc`] is one mission being edited: a tree with undo and redo, saved into the mod;
//! - [`fields`] tells from the schema which keys have a simple field;
//! - [`map`] and [`groups`] say what the map and the Groups page change, [`condition`] how a
//!   condition is taken apart for its builder;
//! - [`orders`] and [`waves`] say what the Orders and the Waves page show and change;
//! - [`ready`] suggests what the player needs for a mission, and times an enemy's way to it.
//! - [`offer`] is the Campaign page: how the campaign brings a mission up.
//!
//! ## Layers
//!
//! The game merges a definition key by key, later packs over earlier ones
//! ([`crate::content::rules::merge_into`]), and then applies `inherit:`. The editor does the
//! same, so that a page shows what will be flown. What the mod itself says about a mission is
//! its *own* entry; only that is written. A mission of the base that is saved for the first
//! time becomes an own entry holding all of it.
//!
//! ## What is never written
//!
//! Only a folder directly in the player's mods folder is opened for writing
//! ([`Library::open`]); the campaigns that came with the game are refused. Files are changed
//! with [`yaml_write::rewrite`], which keeps what was not edited, and saved beside and then
//! renamed ([`crate::settings::write_whole`]).

use super::pack::PackInfo;
use super::rules::merge_into;
use super::schema;
use crate::formats::yaml::{self, Node, Value};
use crate::formats::yaml_write;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub mod check;
pub mod condition;
mod doc;
pub mod fields;
pub mod goals;
pub mod groups;
pub mod map;
pub mod offer;
pub mod orders;
pub mod ready;
pub mod waves;
pub mod yaml_view;
pub use doc::{Change, Doc, Text};

/// The folders whose YAML files may hold a `missions:` section (as the loader reads them).
const FOLDERS: [&str; 4] = ["campaign", "rules", "missions", "strategy"];

/// How many `inherit:` steps are followed before it is taken for a circle.
const DEPTH: usize = 16;

/// Where a listed mission comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// Only this mod has it.
    Mine,
    /// One of the base, which this mod changes.
    Changed,
    /// Only the base has it: the name of the pack.
    Base(String),
}

/// One line of the list of missions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    /// Its name as the player sees it, else its id.
    pub title: String,
    pub origin: Origin,
}

/// A mission's entry in one of the mod's files.
#[derive(Debug, Clone)]
struct Own {
    file: PathBuf,
    /// The key as the file writes it (ids do not mind the case).
    key: String,
    node: Node,
}

/// What the base says about a mission, its packs merged.
#[derive(Debug, Clone)]
struct Below {
    node: Node,
    /// The last file that says something about it, and that pack's name.
    file: PathBuf,
    key: String,
    pack: String,
}

/// A mod or pack of the player's, and what it builds on.
#[derive(Debug)]
pub struct Library {
    /// The mod's folder, without links: everything written lies inside it.
    dir: PathBuf,
    mine_pack: PackInfo,
    /// The base campaign's chain, root first.
    base: Vec<PackInfo>,
    language: String,
    below: BTreeMap<String, Below>,
    own: BTreeMap<String, Vec<Own>>,
    base_texts: BTreeMap<String, String>,
    /// The mod's own texts: the file each stands in, and the text.
    own_texts: BTreeMap<String, (PathBuf, String)>,
    /// Files that could not be read, and why.
    pub problems: Vec<String>,
}

/// An empty mapping.
fn empty() -> Node {
    Node { value: Value::Map(Vec::new()), line: 0 }
}

fn map(entries: Vec<(&str, Node)>) -> Node {
    Node { value: Value::Map(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect()), line: 0 }
}

/// A text written between quotes, so that it is never read as a number or a yes.
fn quoted(text: &str) -> Node {
    Node { value: Value::Scalar { text: text.to_string(), quoted: true }, line: 0 }
}

/// The value at `path`; a number in the path counts in a list.
fn get<'a>(node: &'a Node, path: &[&str]) -> Option<&'a Node> {
    path.iter().try_fold(node, |n, p| match &n.value {
        Value::Seq(items) => items.get(p.parse::<usize>().ok()?),
        _ => n.get(p),
    })
}

/// Puts `value` at `key` of a mapping: in its place if the key is there, else at the end.
fn put(node: &mut Node, key: &str, value: Node) {
    if let Value::Map(m) = &mut node.value {
        match m.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value,
            None => m.push((key.to_string(), value)),
        }
    }
}

/// Reads a file of the mod or a base, saying which if it cannot.
fn read(file: &Path) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))
}

fn parse(file: &Path, text: &str) -> Result<Node, String> {
    yaml::parse(text).map_err(|e| format!("{}: {e}", file.display()))
}

/// The missions of one pack's files, in load order: `(file, key, definition)`.
fn missions_of(pack: &PackInfo, problems: &mut Vec<String>) -> Vec<(PathBuf, String, Node)> {
    let mut out = Vec::new();
    for folder in FOLDERS {
        for file in super::yaml_files(&pack.dir.join(folder)) {
            match read(&file).and_then(|text| parse(&file, &text)) {
                Ok(doc) => {
                    let all = doc.get("missions").and_then(Node::as_map).unwrap_or(&[]);
                    out.extend(all.iter().map(|(k, v)| (file.clone(), k.clone(), v.clone())));
                }
                Err(e) => problems.push(e),
            }
        }
    }
    out
}

/// The folder of a pack's texts that the loader would read for `language`.
fn text_folder(pack: &Path, language: &str) -> PathBuf {
    let wanted = pack.join("text").join(language);
    if wanted.is_dir() {
        wanted
    } else {
        pack.join("text").join("en")
    }
}

/// The texts of one pack: key, file and text.
fn texts_of(pack: &PackInfo, language: &str, problems: &mut Vec<String>) -> Vec<(String, PathBuf, String)> {
    let mut out = Vec::new();
    for file in super::yaml_files(&text_folder(&pack.dir, language)) {
        match read(&file).and_then(|text| parse(&file, &text)) {
            Ok(doc) => {
                let all = doc.get("text").and_then(Node::as_map).unwrap_or(&[]);
                out.extend(all.iter().filter_map(|(k, v)| Some((k.clone(), file.clone(), v.as_str()?.to_string()))));
            }
            Err(e) => problems.push(e),
        }
    }
    out
}

/// Every `@key` a definition names.
fn keys_of<'a>(node: &'a Node, out: &mut Vec<&'a str>) {
    match &node.value {
        Value::Scalar { text, .. } => out.extend(text.strip_prefix('@')),
        Value::Seq(items) => items.iter().for_each(|i| keys_of(i, out)),
        Value::Map(entries) => entries.iter().for_each(|(_, v)| keys_of(v, out)),
        Value::Null => {}
    }
}

/// A file about to be written.
struct Write {
    file: PathBuf,
    /// `None`: the file is removed.
    text: Option<String>,
}

impl Library {
    /// Opens the mod or pack `pack` for editing. `mods`: the player's mods folder; only a
    /// folder directly in it is taken, so that what came with the game is never written.
    /// `base`: the packs it builds on, root first.
    pub fn open(mods: &Path, pack: &PackInfo, base: &[PackInfo], language: &str) -> Result<Library, String> {
        let real = |p: &Path| p.canonicalize().map_err(|e| format!("{}: {e}", p.display()));
        let dir = real(&pack.dir)?;
        if dir.parent() != Some(real(mods)?.as_path()) {
            return Err(format!("{} came with the game, so it is not changed here", pack.name));
        }
        let mut library = Library {
            mine_pack: PackInfo { dir: dir.clone(), ..pack.clone() },
            dir,
            base: base.iter().filter(|p| p.id != pack.id).cloned().collect(),
            language: language.to_string(),
            below: BTreeMap::new(),
            own: BTreeMap::new(),
            base_texts: BTreeMap::new(),
            own_texts: BTreeMap::new(),
            problems: Vec::new(),
        };
        library.reload();
        Ok(library)
    }

    /// Reads everything from disk again.
    pub fn reload(&mut self) {
        let mut problems = Vec::new();
        self.below.clear();
        self.own.clear();
        self.base_texts.clear();
        self.own_texts.clear();
        for pack in &self.base {
            for (file, key, node) in missions_of(pack, &mut problems) {
                let id = key.to_ascii_lowercase();
                match self.below.get_mut(&id) {
                    Some(_) if node.is_null() => {}
                    Some(b) => {
                        merge_into(&mut b.node, &node);
                        (b.file, b.key, b.pack) = (file, key, pack.name.clone());
                    }
                    None => {
                        self.below.insert(id, Below { node, file, key, pack: pack.name.clone() });
                    }
                }
            }
            for (key, _, text) in texts_of(pack, &self.language, &mut problems) {
                self.base_texts.insert(key, text);
            }
        }
        for (file, key, node) in missions_of(&self.mine_pack, &mut problems) {
            self.own.entry(key.to_ascii_lowercase()).or_default().push(Own { file, key, node });
        }
        for (key, file, text) in texts_of(&self.mine_pack, &self.language, &mut problems) {
            self.own_texts.insert(key, (file, text));
        }
        self.problems = problems;
    }

    /// The mod's folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The mod or pack being edited.
    pub fn pack(&self) -> &PackInfo {
        &self.mine_pack
    }

    /// The packs it builds on, then itself.
    pub fn packs(&self) -> Vec<&PackInfo> {
        self.base.iter().chain([&self.mine_pack]).collect()
    }

    /// The string for a text key, the mod's own first.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.own_texts.get(key).map(|(_, t)| t.as_str()).or_else(|| self.base_texts.get(key).map(String::as_str))
    }

    /// What the mod's files say about a mission, merged.
    fn own_node(&self, id: &str) -> Node {
        let mut node = empty();
        for o in self.own.get(id).into_iter().flatten() {
            merge_into(&mut node, &o.node);
        }
        node
    }

    /// Every layer of a mission merged, `own` on top, before `inherit:`.
    fn layered(&self, id: &str, own: &Node) -> Node {
        let mut node = self.below.get(id).map_or_else(empty, |b| b.node.clone());
        // (An entry with nothing under it changes nothing.)
        if !own.is_null() {
            merge_into(&mut node, own);
        }
        node
    }

    /// The mission as the game would read it, with `own` as the mod's entry.
    pub fn effective(&self, id: &str, own: &Node) -> Node {
        self.inherited(self.layered(id, own), 0)
    }

    fn inherited(&self, mut node: Node, depth: usize) -> Node {
        let Some(parent) = node.get("inherit").and_then(Node::as_str).map(str::to_ascii_lowercase) else { return node };
        let parent = parent.strip_prefix("missions.").unwrap_or(&parent);
        if depth >= DEPTH || !(self.below.contains_key(parent) || self.own.contains_key(parent)) {
            return node; // (a broken chain: what the mission says itself is shown)
        }
        let mut out = self.inherited(self.layered(parent, &self.own_node(parent)), depth + 1);
        if let Value::Map(m) = &mut out.value {
            m.retain(|(k, _)| k != "delete" && k != "variants" && k != "offer");
        }
        if let Value::Map(m) = &mut node.value {
            m.retain(|(k, _)| k != "inherit");
        }
        merge_into(&mut out, &node);
        out
    }

    /// The ids of every mission.
    fn ids(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self.below.keys().chain(self.own.keys()).map(String::as_str).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    fn name_of(&self, id: &str, effective: &Node) -> String {
        let name = effective.get("name").and_then(Node::as_str).unwrap_or("");
        match name.strip_prefix('@') {
            Some(key) => self.text(key).map(str::to_string),
            None => Some(name.to_string()).filter(|n| !n.is_empty()),
        }
        .unwrap_or_else(|| id.to_string())
    }

    /// The mod's missions first, then those of the base, each part by name.
    pub fn list(&self) -> Vec<Listed> {
        let mut out: Vec<Listed> = self
            .ids()
            .into_iter()
            .filter_map(|id| {
                let node = self.effective(id, &self.own_node(id));
                if node.get("delete").and_then(Node::as_str).and_then(schema::boolean) == Some(true) {
                    return None;
                }
                let origin = match (self.own.contains_key(id), self.below.get(id)) {
                    (true, Some(_)) => Origin::Changed,
                    (false, Some(b)) => Origin::Base(b.pack.clone()),
                    _ => Origin::Mine,
                };
                Some(Listed { id: id.to_string(), title: self.name_of(id, &node), origin })
            })
            .collect();
        let rank = |o: &Origin| match o {
            Origin::Mine => 0,
            Origin::Changed => 1,
            Origin::Base(_) => 2,
        };
        out.sort_by_cached_key(|l| (rank(&l.origin), l.title.to_lowercase(), l.id.clone()));
        out
    }

    /// Whether a mission other than `id` names the text `key`: it is then not `id`'s to
    /// change.
    fn shared(&self, key: &str, id: &str) -> bool {
        self.ids().into_iter().filter(|other| *other != id).any(|other| {
            let node = self.layered(other, &self.own_node(other));
            let mut keys = Vec::new();
            keys_of(&node, &mut keys);
            keys.contains(&key)
        })
    }

    /// Where a file of this name belongs in the mod; refused if a link would lead it out.
    fn inside(&self, file: &Path) -> Result<(), String> {
        // The nearest folder that exists decides where the file really is.
        let real = file.ancestors().skip(1).find_map(|a| a.canonicalize().ok());
        let link = file.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink());
        if link || !real.is_some_and(|r| r.starts_with(&self.dir)) {
            return Err(format!("{}: a link that leads out of the mod is not written", file.display()));
        }
        Ok(())
    }

    /// Writes the files, each beside its place and then renamed. All are checked before the
    /// first is touched.
    fn commit(&mut self, writes: Vec<Write>) -> Result<Vec<String>, String> {
        for w in &writes {
            self.inside(&w.file)?;
        }
        let mut done = Vec::new();
        let result = writes.into_iter().try_for_each(|w| {
            let failed = |e: std::io::Error| format!("{}: {e}", w.file.display());
            match &w.text {
                Some(text) => {
                    std::fs::create_dir_all(w.file.parent().unwrap_or(&self.dir)).map_err(failed)?;
                    crate::settings::write_whole(&w.file, text.as_bytes()).map_err(failed)?;
                }
                None => std::fs::remove_file(&w.file).map_err(failed)?,
            }
            done.push(w.file.strip_prefix(&self.dir).unwrap_or(&w.file).to_string_lossy().replace('\\', "/"));
            Ok::<(), String>(())
        });
        self.reload();
        result.map(|()| done)
    }

    /// Whether an id is free for a new mission.
    fn free(&self, id: &str) -> bool {
        !self.below.contains_key(id) && !self.own.contains_key(id)
    }

    /// `wanted`, or `wanted_2`, `wanted_3` … : the first that no mission or file has.
    fn free_id(&self, wanted: &str) -> String {
        let taken = |id: &str| !self.free(id) || self.dir.join("missions").join(format!("{id}.yaml")).exists();
        (1..)
            .map(|n| if n == 1 { wanted.to_string() } else { format!("{wanted}_{n}") })
            .find(|id| !taken(id))
            .unwrap_or_else(|| wanted.to_string()) // (never: the numbers do not run out)
    }

    /// The source text of the base's definition, comments above it included, as a document
    /// of its own.
    fn snippet(file: &Path, key: &str) -> Option<String> {
        let text = std::fs::read_to_string(file).ok()?;
        let (_, _, block) = super::workshop::blocks(&text).into_iter().find(|(s, i, _)| s == "missions" && i == key)?;
        let document = format!("missions:\n{}\n", block.trim_end());
        yaml::parse(&document).ok().map(|_| document)
    }

    /// The writes that add a mission the mod does not have yet: into `missions/<id>.yaml`,
    /// from the source text it starts from if there is one.
    fn new_entry(&self, id: &str, own: Node, source: Option<String>, head: &str) -> Result<Write, String> {
        let file = self.dir.join("missions").join(format!("{id}.yaml"));
        let text = if file.exists() {
            let old = read(&file)?;
            let mut doc = parse(&file, &old)?;
            if doc.is_null() {
                doc = empty();
            }
            let mut all = doc.get("missions").filter(|m| m.as_map().is_some()).cloned().unwrap_or_else(empty);
            put(&mut all, id, own);
            put(&mut doc, "missions", all);
            yaml_write::rewrite(&old, &doc).map_err(|e| format!("{}: {e}", file.display()))?
        } else {
            let doc = map(vec![("missions", map(vec![(id, own)]))]);
            let body = match source {
                Some(s) => yaml_write::rewrite(&s, &doc).map_err(|e| format!("{}: {e}", file.display()))?,
                None => yaml_write::write(&doc),
            };
            format!("# {head}\n{body}")
        };
        Ok(Write { file, text: Some(text) })
    }

    /// The writes that put texts into the mod: each into the file that has the key, else into
    /// `text/<language>/<id>.yaml`.
    fn text_writes(&self, id: &str, texts: &BTreeMap<String, String>) -> Result<Vec<Write>, String> {
        let new_file = text_folder(&self.dir, &self.language).join(format!("{id}.yaml"));
        let mut files: BTreeMap<&Path, Vec<(&str, &str)>> = BTreeMap::new();
        for (key, text) in texts {
            if self.text(key) == Some(text) {
                continue;
            }
            let file = self.own_texts.get(key).map_or(new_file.as_path(), |(f, _)| f.as_path());
            files.entry(file).or_default().push((key, text));
        }
        let mut out = Vec::new();
        for (file, entries) in files {
            let old = if file.exists() { Some(read(file)?) } else { None };
            let mut doc = match &old {
                Some(t) => parse(file, t)?,
                None => empty(),
            };
            if doc.is_null() {
                doc = empty();
            }
            let mut all = doc.get("text").filter(|m| m.as_map().is_some()).cloned().unwrap_or_else(empty);
            entries.iter().for_each(|(k, t)| put(&mut all, k, quoted(t)));
            put(&mut doc, "text", all);
            let text = match old {
                Some(o) => yaml_write::rewrite(&o, &doc).map_err(|e| format!("{}: {e}", file.display()))?,
                None => yaml_write::write(&doc),
            };
            out.push(Write { file: file.to_path_buf(), text: Some(text) });
        }
        Ok(out)
    }

    /// The class most of the known missions' enemies fly: what an empty mission starts
    /// with. Taken from the data, so that no campaign's ship is named in the engine.
    fn usual_enemy(&self) -> Option<String> {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for id in self.ids() {
            let node = self.effective(id, &self.own_node(id));
            for (_, role) in node.get("roles").and_then(Node::as_map).unwrap_or(&[]) {
                let enemy = role.get("ai").and_then(Node::as_str).is_none_or(|a| a == "enemy");
                let guarded = role.get("protect").and_then(Node::as_str).and_then(schema::boolean) == Some(true);
                if let Some(class) = role.get("class").and_then(Node::as_str).filter(|_| enemy && !guarded) {
                    *seen.entry(class.to_string()).or_default() += 1;
                }
            }
        }
        // (Of equally common ones, the first by name: the same every time.)
        let most = seen.into_iter().rev().max_by_key(|(_, n)| *n).map(|(c, _)| c);
        most.or_else(|| {
            let found = super::workshop::find(&self.packs());
            found.into_iter().find(|p| p.group == "ships").map(|p| p.name)
        })
    }

    /// A new mission with the player's start, one jump point, an order, and one group to
    /// shoot at (a mission needs one). Returns its id.
    pub fn new_mission(&mut self) -> Result<String, String> {
        let id = self.free_id("new_mission");
        let class = self.usual_enemy().ok_or("the base has no ships to put into a mission")?;
        let template = format!(
            "name: \"@mission.{id}.name\"\nbriefing: \"@mission.{id}.brief\"\norders: \"@orders.{id}\"\n\
             player: {{class: choose}}\njump_points:\n  - {{distance: 5km}}\nroles:\n  \
             enemies: {{class: {class}, at: {{distance: 4km}}}}\nobjectives:\n  \
             win: destroyed_all(enemies)\n  lose: not player_alive\n",
        );
        let own = yaml::parse(&template).map_err(|e| format!("new mission: {e}"))?;
        let texts: BTreeMap<String, String> = [
            (format!("mission.{id}.name"), "New mission"),
            (format!("mission.{id}.brief"), "Describe the mission here."),
            (format!("orders.{id}"), "Destroy the enemy."),
        ]
        .into_iter()
        .map(|(k, v)| (k, v.to_string()))
        .collect();
        let mut writes = self.text_writes(&id, &texts)?;
        writes.push(self.new_entry(&id, own, None, "Made with the mission editor.")?);
        self.commit(writes)?;
        Ok(id)
    }

    /// A copy of the mission `from` under a new id, beside the original. Returns the id.
    pub fn copy(&mut self, from: &str) -> Result<String, String> {
        if self.free(from) {
            return Err(format!("there is no mission '{from}'"));
        }
        let id = self.free_id(&format!("{from}_copy"));
        let mut own = self.layered(from, &self.own_node(from));
        let title = self.name_of(from, &self.effective(from, &self.own_node(from)));
        let key = format!("mission.{id}.name");
        put(&mut own, "name", quoted(&format!("@{key}")));
        // Its comments come along when one file holds all of it.
        let source = match (self.own.get(from).map(Vec::as_slice), self.below.get(from)) {
            (Some([o]), None) => {
                Self::snippet(&o.file, &o.key).and_then(|s| yaml_write::rename_key(&s, &["missions", &o.key], &id))
            }
            (None, Some(b)) => {
                Self::snippet(&b.file, &b.key).and_then(|s| yaml_write::rename_key(&s, &["missions", &b.key], &id))
            }
            _ => None,
        };
        let mut writes = self.text_writes(&id, &BTreeMap::from([(key, format!("{title} (copy)"))]))?;
        writes.push(self.new_entry(&id, own, source, &format!("A copy of '{from}', made with the mission editor."))?);
        self.commit(writes)?;
        Ok(id)
    }

    /// The mod's missions that `inherit:` from `id`.
    fn heirs(&self, id: &str) -> Vec<&str> {
        let inherits = |node: &Node| {
            let p = node.get("inherit").and_then(Node::as_str).unwrap_or("");
            p.strip_prefix("missions.").unwrap_or(p).eq_ignore_ascii_case(id)
        };
        self.own.keys().filter(|other| inherits(&self.own_node(other))).map(String::as_str).collect()
    }

    /// Gives a mission of the mod another id. Its texts keep their keys.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        if self.below.contains_key(from) || !self.own.contains_key(from) {
            return Err("only a mission this mod made itself can be renamed".into());
        }
        if !schema::is_id(to) || to.contains('.') {
            return Err(format!("'{to}' is not an id (use a-z, 0-9, _ and -)"));
        }
        if !self.free(to) {
            return Err(format!("there is a mission '{to}' already"));
        }
        if let Some(heir) = self.heirs(from).first() {
            return Err(format!("'{heir}' inherits from '{from}': it would be left without it"));
        }
        let mut writes: Vec<Write> = Vec::new();
        for o in &self.own[from] {
            let at = writes.iter().position(|w| w.file == o.file);
            let old = match at.and_then(|i| writes[i].text.clone()) {
                Some(t) => t,
                None => read(&o.file)?,
            };
            let new = yaml_write::rename_key(&old, &["missions", &o.key], to)
                .ok_or(format!("{}: '{from}' cannot be found in its text", o.file.display()))?;
            match at {
                Some(i) => writes[i].text = Some(new),
                None => writes.push(Write { file: o.file.clone(), text: Some(new) }),
            }
        }
        self.commit(writes).map(|_| ())
    }

    /// Removes a mission from the mod. One of the base is then as the base has it again.
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let Some(entries) = self.own.get(id) else { return Err("the mod has no such mission to remove".into()) };
        if !self.below.contains_key(id) {
            if let Some(heir) = self.heirs(id).first() {
                return Err(format!("'{heir}' inherits from '{id}': it would be left without it"));
            }
        }
        let mut files: Vec<&Path> = entries.iter().map(|o| o.file.as_path()).collect();
        files.dedup();
        let mut writes = Vec::new();
        for file in files {
            let old = read(file)?;
            let mut doc = parse(file, &old)?;
            let mut all = doc.get("missions").cloned().unwrap_or_else(empty);
            if let Value::Map(m) = &mut all.value {
                m.retain(|(k, _)| !k.eq_ignore_ascii_case(id));
            }
            // A file that held only this mission goes with it.
            let nothing_left = all.as_map().is_some_and(<[_]>::is_empty)
                && doc.as_map().is_some_and(|m| m.iter().all(|(k, _)| k == "missions"));
            let text = if nothing_left {
                None
            } else {
                put(&mut doc, "missions", all);
                Some(yaml_write::rewrite(&old, &doc).map_err(|e| format!("{}: {e}", file.display()))?)
            };
            writes.push(Write { file: file.to_path_buf(), text });
        }
        self.commit(writes).map(|_| ())
    }

    /// The file a mission of the mod stands in, from the mod's folder; `None` for one that
    /// is only the base's.
    pub fn file_of(&self, id: &str) -> Option<String> {
        let file = &self.own.get(id)?.first()?.file;
        Some(file.strip_prefix(&self.dir).unwrap_or(file).to_string_lossy().replace('\\', "/"))
    }
}

#[cfg(test)]
mod tests;
