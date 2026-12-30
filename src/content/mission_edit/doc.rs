//! # One mission being edited
//!
//! A [`Doc`] holds the mod's own entry of the mission and the texts that were typed, as one
//! `State`. Every change keeps the state before it, which is all that undo and redo need: a
//! mission is small, so whole copies are simpler and safer than recorded operations.
//! Nothing reaches the disk before [`Doc::save`].

use super::*;

/// One value to change: where, and what (`None` takes the key away).
pub type Change = (Vec<String>, Option<Node>);

/// Undo goes back at most this many changes.
const HISTORY: usize = 200;

#[derive(Debug, Clone)]
struct State {
    /// The mod's entry of the mission (for one only the base has: a copy of all of it).
    own: Node,
    /// Texts typed in the editor, by key.
    texts: BTreeMap<String, String>,
}

impl State {
    /// Whether two states would be written the same.
    fn same(&self, other: &State) -> bool {
        yaml_write::same(&self.own, &other.own) && self.texts == other.texts
    }
}

/// A text of the mission as a page shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    /// The text key, if the mission names one (`@key`).
    pub key: Option<String>,
    /// The words; empty if there are none (or the key's text cannot be read here).
    pub words: String,
}

/// A mission being edited.
#[derive(Debug)]
pub struct Doc {
    pub id: String,
    now: State,
    saved: State,
    undo: Vec<State>,
    redo: Vec<State>,
    revision: u64,
    /// Groups renamed here, `(old, new)`: saving renames their keys in the file's text first,
    /// so that the comments inside them stay.
    renames: Vec<(String, String)>,
}

/// The key a new text of the field at `path` of mission `id` is saved under.
fn default_key(id: &str, path: &[&str]) -> String {
    match path {
        ["name"] => format!("mission.{id}.name"),
        ["briefing"] => format!("mission.{id}.brief"),
        ["orders"] => format!("orders.{id}"),
        ["secondary" | "tertiary", task, "text"] => format!("task.{id}.{task}"),
        ["debrief", result] => format!("debrief.{id}.{result}"),
        ["chatter", n, _] => format!("chat.{id}.{}", n.parse::<usize>().map_or(0, |n| n + 1)),
        _ => format!("{}.{id}", path.join(".")),
    }
}

/// Puts `value` at `path` below `node`, making the maps on the way. A list on the way that
/// the node does not have yet is first taken from `effective` (lists are replaced whole).
fn set_in(node: &mut Node, effective: Option<&Node>, path: &[&str], value: Option<Node>) {
    let Some((first, rest)) = path.split_first() else { return };
    let under = effective.and_then(|e| get(e, &[first]));
    match &mut node.value {
        Value::Seq(items) => {
            let Some(item) = first.parse::<usize>().ok().and_then(|i| items.get_mut(i)) else { return };
            if rest.is_empty() {
                *item = value.unwrap_or_else(|| Node::null(0));
            } else {
                set_in(item, under, rest, value);
            }
        }
        Value::Map(m) => {
            if rest.is_empty() {
                match value {
                    Some(v) => put(node, first, v),
                    None => m.retain(|(k, _)| k != first),
                }
                return;
            }
            if !m.iter().any(|(k, v)| k == first && matches!(v.value, Value::Map(_) | Value::Seq(_))) {
                if value.is_none() {
                    return; // nothing there to remove
                }
                let start = under.filter(|u| u.as_seq().is_some()).cloned().unwrap_or_else(empty);
                put(node, first, start);
            }
            if let Value::Map(m) = &mut node.value {
                if let Some((_, child)) = m.iter_mut().find(|(k, _)| k == first) {
                    set_in(child, under, rest, value);
                    // A map emptied by a removal goes too.
                    if child.as_map().is_some_and(<[_]>::is_empty) {
                        m.retain(|(k, _)| k != first);
                    }
                }
            }
        }
        _ => {}
    }
}

impl Doc {
    /// Opens a mission of the library.
    pub fn open(library: &Library, id: &str) -> Result<Doc, String> {
        let own = match library.own.get(id).map(Vec::as_slice) {
            Some([one]) => one.node.clone(),
            Some(several) => {
                let files: Vec<String> = several.iter().map(|o| o.file.display().to_string()).collect();
                return Err(format!("'{id}' stands in more than one file of the mod: {}", files.join(", ")));
            }
            None => library.below.get(id).map(|b| b.node.clone()).ok_or(format!("there is no mission '{id}'"))?,
        };
        let own = if own.as_map().is_some() { own } else { empty() };
        let now = State { own, texts: BTreeMap::new() };
        Ok(Doc {
            id: id.to_string(),
            saved: now.clone(),
            now,
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            renames: Vec::new(),
        })
    }

    /// The mission as the game would read it now.
    pub fn effective(&self, library: &Library) -> Node {
        library.effective(&self.id, &self.now.own)
    }

    /// The mission it `inherit:`s from, if it does. ([`Doc::effective`] has that applied.)
    pub fn parent(&self, library: &Library) -> Option<String> {
        library.layered(&self.id, &self.now.own).get("inherit").and_then(Node::as_str).map(str::to_string)
    }

    /// The value at `path` of the mission as it would be flown.
    pub fn get(&self, library: &Library, path: &[&str]) -> Option<Node> {
        get(&self.effective(library), path).cloned()
    }

    /// Whether the mod's entry itself says something at `path` (else it is inherited).
    pub fn says(&self, path: &[&str]) -> bool {
        get(&self.now.own, path).is_some_and(|n| !n.is_null())
    }

    /// The mod's entry, as it would be written.
    pub fn own(&self) -> &Node {
        &self.now.own
    }

    /// Whether there is something to save.
    pub fn dirty(&self) -> bool {
        !self.now.same(&self.saved)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Makes `new` the state, keeping the old one for undo.
    fn change(&mut self, new: State) {
        if new.same(&self.now) {
            return;
        }
        self.undo.push(std::mem::replace(&mut self.now, new));
        self.revision += 1;
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self) {
        if let Some(before) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.now, before));
            self.revision += 1;
        }
    }

    pub fn redo(&mut self) {
        if let Some(after) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.now, after));
            self.revision += 1;
        }
    }

    /// The state with `value` at `path`; `None` takes the key away.
    fn with(&self, library: &Library, path: &[&str], value: Option<Node>) -> State {
        self.applied(library, self.now.clone(), path, value)
    }

    /// The state `new` with `value` at `path`.
    fn applied(&self, library: &Library, mut new: State, path: &[&str], value: Option<Node>) -> State {
        let removing = value.is_none();
        let before = library.effective(&self.id, &new.own);
        set_in(&mut new.own, Some(&before), path, value);
        // If a base or a parent still says something there, only an empty value (`key: ~`)
        // takes it away.
        if removing && get(&library.effective(&self.id, &new.own), path).is_some_and(|n| !n.is_null()) {
            let effective = library.effective(&self.id, &new.own);
            set_in(&mut new.own, Some(&effective), path, Some(Node::null(0)));
        }
        new
    }

    /// The state with several values changed, one after the other.
    fn with_all(&self, library: &Library, changes: &[Change]) -> State {
        changes.iter().fold(self.now.clone(), |state, (path, value)| {
            let path: Vec<&str> = path.iter().map(String::as_str).collect();
            self.applied(library, state, &path, value.clone())
        })
    }

    /// Makes several changes that undo takes back together (one drag on the map).
    pub fn set_all(&mut self, library: &Library, changes: &[Change]) {
        let new = self.with_all(library, changes);
        self.change(new);
    }

    /// The mission as it would be flown with `changes` made, without making them: what the
    /// map shows while something is being dragged.
    pub fn tried(&self, library: &Library, changes: &[Change]) -> Node {
        library.effective(&self.id, &self.with_all(library, changes).own)
    }

    /// Makes what `changes` does one step to undo, however many calls it takes.
    pub fn together(&mut self, changes: impl FnOnce(&mut Doc)) {
        let (start, before) = (self.undo.len(), self.now.clone());
        changes(self);
        if self.undo.len() > start {
            self.undo.truncate(start);
            if !before.same(&self.now) {
                self.undo.push(before);
            }
        }
    }

    /// Calls the group `old` `new` in every place of the mission that names it, as one step
    /// to undo ([`groups::renamed`]).
    pub fn rename_role(&mut self, library: &Library, old: &str, new: &str) {
        let before = self.effective(library);
        let target = groups::renamed(&before, old, new);
        let mut state = self.now.clone();
        state.own = groups::renamed(&state.own, old, new);
        // What a base or a parent says is not in the mod's own entry: where the mission as
        // flown still differs from what is wanted, the entry says it.
        let have = library.effective(&self.id, &state.own);
        for (name, wanted) in target.as_map().unwrap_or(&[]) {
            let now = have.get(name);
            if name == "roles" {
                for (role, value) in wanted.as_map().unwrap_or(&[]) {
                    if !now.and_then(|r| r.get(role)).is_some_and(|n| yaml_write::same(n, value)) {
                        let path = ["roles", role.as_str()];
                        state = self.applied(library, state, &path, Some(value.clone()));
                    }
                }
            } else if !now.is_some_and(|n| yaml_write::same(n, wanted)) {
                state = self.applied(library, state, &[name.as_str()], Some(wanted.clone()));
            }
        }
        // The old name, if a base still has it.
        let left: Vec<String> = library
            .effective(&self.id, &state.own)
            .get("roles")
            .and_then(Node::as_map)
            .unwrap_or(&[])
            .iter()
            .filter(|(k, v)| k.eq_ignore_ascii_case(old) && !k.eq_ignore_ascii_case(new) && !v.is_null())
            .map(|(k, _)| k.clone())
            .collect();
        for key in left {
            state = self.applied(library, state, &["roles", &key], None);
        }
        self.renames.push((old.to_string(), new.to_string()));
        self.change(state);
    }

    /// `text` (a mod file, or a base's definition) with the keys of renamed groups renamed
    /// where the mission to be written has the new name and no longer the old.
    fn with_renames(&self, mut text: String, key: &str) -> String {
        let wanted = |role: &str| get(&self.now.own, &["roles", role]).is_some_and(|n| !n.is_null());
        // Both ways round: a rename may have been undone since the file was written.
        let back: Vec<(&str, &str)> = self.renames.iter().rev().map(|(a, b)| (b.as_str(), a.as_str())).collect();
        let forth = self.renames.iter().map(|(a, b)| (a.as_str(), b.as_str()));
        for (from, to) in forth.chain(back) {
            let has = |t: &str, role: &str| {
                let doc = yaml::parse(t).ok();
                doc.as_ref().and_then(|d| get(d, &["missions", key, "roles", role])).is_some()
            };
            if wanted(to) && !wanted(from) && !has(&text, to) {
                if let Some(new) = yaml_write::rename_key(&text, &["missions", key, "roles", from], to) {
                    text = new;
                }
            }
        }
        text
    }

    /// Counts the states gone through: a page that keeps something worked out from the
    /// mission knows by it when to work it out again.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Sets the value at `path`, or with `None` removes it.
    pub fn set(&mut self, library: &Library, path: &[&str], value: Option<Node>) {
        let new = self.with(library, path, value);
        self.change(new);
    }

    /// The text of the field at `path` (`["name"]`, `["debrief", "win"]`).
    pub fn text(&self, library: &Library, path: &[&str]) -> Text {
        let raw = self.get(library, path).and_then(|n| n.as_str().map(str::to_string)).unwrap_or_default();
        match raw.strip_prefix('@') {
            Some(key) => {
                let typed = self.now.texts.get(key).map(String::as_str);
                let words = typed.or_else(|| library.text(key)).unwrap_or("").to_string();
                Text { key: Some(key.to_string()), words }
            }
            None => Text { key: None, words: raw },
        }
    }

    /// Changes a text. A key that is the mission's alone gets the new words; a key that
    /// other missions name too is left to them, and this one gets a key of its own. A text
    /// written inline stays inline, and a new one is saved under a key.
    pub fn set_text(&mut self, library: &Library, path: &[&str], words: &str) {
        let old = self.text(library, path);
        if old.words == words {
            return;
        }
        match old.key {
            Some(key) if !library.shared(&key, &self.id) => {
                let mut new = self.now.clone();
                new.texts.insert(key, words.to_string());
                self.change(new);
            }
            None if !old.words.is_empty() => {
                let value = Some(words.to_string()).filter(|w| !w.is_empty()).map(|w| quoted(&w));
                self.set(library, path, value);
            }
            _ => {
                let base = default_key(&self.id, path);
                let key = (1..)
                    .map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") })
                    .find(|k| {
                        !library.shared(k, &self.id)
                            && library.text(k).is_none_or(|_| library.own_texts.contains_key(k))
                    })
                    .unwrap_or(base.clone());
                let mut new = self.with(library, path, Some(quoted(&format!("@{key}"))));
                new.texts.insert(key, words.to_string());
                self.change(new);
            }
        }
    }

    /// What the mod files' schema finds wrong with the mission's own entry.
    pub fn problems(&self) -> Vec<String> {
        let doc = map(vec![("missions", map(vec![(self.id.as_str(), self.now.own.clone())]))]);
        let mut found = Vec::new();
        schema::validate(&doc, &crate::content::files::rules(), "", &mut found);
        found.into_iter().map(|p| format!("{}: {}", p.path, p.message)).collect()
    }

    /// Writes the mission and its texts into the mod; returns the files written. Nothing is
    /// written if something is wrong.
    pub fn save(&mut self, library: &mut Library) -> Result<Vec<String>, String> {
        if !self.dirty() {
            return Ok(Vec::new());
        }
        if let Some(problem) = self.problems().first() {
            return Err(format!("not saved: {problem}"));
        }
        let written = library.commit(self.writes(library)?)?;
        self.saved = self.now.clone();
        Ok(written)
    }

    /// The files [`Doc::save`] would write and what would be in them; nothing is written.
    pub fn files(&self, library: &Library) -> Result<Vec<(PathBuf, String)>, String> {
        if !self.dirty() {
            return Ok(Vec::new());
        }
        Ok(self.writes(library)?.into_iter().filter_map(|w| Some((w.file, w.text?))).collect())
    }

    fn writes(&self, library: &Library) -> Result<Vec<Write>, String> {
        // Texts first: a mission must not name a key that is not there yet.
        let mut writes = library.text_writes(&self.id, &self.now.texts)?;
        match library.own.get(&self.id).and_then(|o| o.first()) {
            Some(o) => {
                let old = read(&o.file)?;
                let mut doc = parse(&o.file, &old)?;
                let mut all = doc.get("missions").cloned().unwrap_or_else(empty);
                // (The file may have been changed by hand since it was read.)
                if !all.get(&o.key).is_some_and(|n| yaml_write::same(n, &o.node)) && !o.node.is_null() {
                    return Err(format!("not saved: {} was changed by something else", o.file.display()));
                }
                put(&mut all, &o.key, self.now.own.clone());
                put(&mut doc, "missions", all);
                let from = self.with_renames(old.clone(), &o.key);
                let text = yaml_write::rewrite(&from, &doc).map_err(|e| format!("{}: {e}", o.file.display()))?;
                if text != old {
                    writes.push(Write { file: o.file.clone(), text: Some(text) });
                }
            }
            None => {
                let below = library.below.get(&self.id).ok_or("the mission is gone")?;
                let source = Library::snippet(&below.file, &below.key)
                    .and_then(|s| yaml_write::rename_key(&s, &["missions", &below.key], &self.id))
                    .map(|s| self.with_renames(s, &self.id));
                let head = format!("Taken from '{}' and changed with the mission editor.", below.pack);
                writes.push(library.new_entry(&self.id, self.now.own.clone(), source, &head)?);
            }
        }
        Ok(writes)
    }
}
