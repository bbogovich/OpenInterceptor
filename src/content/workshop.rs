//! # The workshop: making mods and packs, and taking things from their base
//!
//! The logic behind the options' *Mods* and *Packs* pages ([`crate::app::workshop`]), without
//! any drawing, so that it is tested on real folders:
//!
//! - [`create`] writes the folder of a new mod (an addon for one campaign) or a new pack (a
//!   campaign of its own that extends another);
//! - [`find`] lists what a base offers: every definition in its YAML files, and its files of
//!   art, sound and script;
//! - [`take`] copies one of them into a mod, where the copy replaces the original.
//!
//! A copied definition is the *text* of the original, comments and all, because a person is
//! going to edit it. So definitions are found by their indentation ([`blocks`]) rather than by
//! parsing the file and writing it out again.

use super::pack::{PackInfo, PackKind};
use std::path::{Path, PathBuf};

/// The folders a new mod or pack starts with.
const FOLDERS: [&str; 7] = ["missions", "models", "rules", "sounds", "strategy", "text/en", "textures"];
/// The folders whose YAML files hold definitions.
const DEFINED_IN: [&str; 4] = ["missions", "rules", "strategy", "campaign"];
/// The folders whose files are taken whole.
const FILES_IN: [&str; 8] = ["models", "textures", "images", "sounds", "music", "scripts", "scenarios", "cutscenes"];

/// What the player fills in for a new mod or pack.
#[derive(Debug, Clone, PartialEq)]
pub struct New {
    pub name: String,
    /// A mod (an addon) or a pack (a campaign).
    pub kind: PackKind,
    /// The campaign it changes or extends.
    pub base: String,
    /// The base can only be played with the original's data.
    pub requires_original: bool,
}

/// The id a name gives: `My 2nd Mod!` becomes `my-2nd-mod`. Empty when nothing is left.
pub fn id_from(name: &str) -> String {
    let plain = name.to_ascii_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), " ");
    plain.split_whitespace().collect::<Vec<_>>().join("-")
}

/// Writes a new mod or pack into `mods` and returns its folder. `taken`: ids in use already.
pub fn create(mods: &Path, new: &New, taken: &[String]) -> Result<PathBuf, String> {
    let id = id_from(&new.name);
    if id.is_empty() {
        return Err("Give it a name with at least one letter or digit".into());
    }
    let dir = mods.join(&id);
    if dir.exists() || taken.iter().any(|t| t.eq_ignore_ascii_case(&id)) {
        return Err(format!("There is already a mod or pack '{id}'"));
    }
    // (Quoted for YAML: a name may hold a colon or a quotation mark.)
    let name = new.name.trim().replace('\\', "\\\\").replace('"', "\\\"");
    let (kind, base) = match new.kind {
        PackKind::Campaign => ("campaign", format!("parent: {}", new.base)),
        _ => ("addon", format!("targets: [{}]", new.base)),
    };
    let text = format!(
        "# Made with the game's workshop. The keys: docs site, Modding > Packs.\n\
         id: {id}\nname: \"{name}\"\nversion: \"0.1\"\nkind: {kind}\n{base}\n\
         requires_original: {}\nformat: {}\n",
        new.requires_original,
        super::pack::FORMAT
    );
    // Read back before anything is written: what is made here must load.
    PackInfo::parse(&text, &dir)?;
    let made = FOLDERS
        .iter()
        .try_for_each(|f| std::fs::create_dir_all(dir.join(f)))
        .map_err(|e| format!("{}: {e}", dir.display()))
        .and_then(|()| {
            crate::settings::write_whole(&dir.join("pack.yaml"), text.as_bytes()).map_err(|e| e.to_string())
        });
    if let Err(e) = made {
        // Half a mod would stand in the way of the next try. (The folder is new: see above.)
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(dir)
}

/// Something a base offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// What it is listed under: a section (`missions`, `ships` …) or a folder (`textures` …).
    pub group: String,
    /// The definition's id, or the file's path in the pack.
    pub name: String,
    /// The pack it comes from.
    pub pack: String,
    /// The file it is in.
    file: PathBuf,
    /// Its folder in the pack, for a definition; `None`: the file itself is taken.
    folder: Option<&'static str>,
}

/// The entries of the sections of a rules file: `(section, id, the entry's lines)`, comments
/// right above an entry included. Sections that hold no entries (a list, a plain value) and
/// entries written in one line with their section are left out.
pub fn blocks(text: &str) -> Vec<(String, String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let blank = |l: &str| l.trim().is_empty() || l.trim_start().starts_with('#');
    // `key:` at the start of a line, with nothing or something after it.
    let key = |l: &str| {
        let (k, rest) = l.trim_start().split_once(':')?;
        let plain = !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || "_-.+".contains(c));
        (plain && (rest.is_empty() || rest.starts_with(' '))).then(|| k.to_string())
    };
    let mut out: Vec<(String, String, String)> = Vec::new();
    // The section, and how far its entries are indented (known from the first).
    let mut section: Option<(String, Option<usize>)> = None;
    let mut open: Option<(String, usize)> = None; // the entry being read, and its first line
    let mut above = 0; // where the comments right above the next line begin
    let mut close = |section: &Option<(String, Option<usize>)>, open: &mut Option<(String, usize)>, end: usize| {
        if let (Some((s, _)), Some((id, from))) = (section, open.take()) {
            out.push((s.clone(), id, lines[from..end].join("\n")));
        }
    };
    for (i, l) in lines.iter().enumerate() {
        if blank(l) {
            continue;
        }
        // Comments belong to what follows them, back to a blank line.
        let own = (above..i).rev().take_while(|k| lines[*k].trim_start().starts_with('#')).last().unwrap_or(i);
        above = i + 1;
        if indent(l) == 0 {
            close(&section, &mut open, own);
            section = key(l).filter(|_| l.trim_end().ends_with(':')).map(|k| (k, None));
            continue;
        }
        let Some((_, depth)) = &mut section else { continue };
        if indent(l) == *depth.get_or_insert(indent(l)) {
            close(&section, &mut open, own);
            open = key(l).map(|k| (k, own));
        }
    }
    close(&section, &mut open, lines.len());
    out
}

/// Every file under `dir`, with `/` between its folders, sorted.
fn files(dir: &Path, below: &str, out: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = format!("{below}/{}", e.file_name().to_string_lossy());
        // (`file_type` does not follow links: a link out of the pack is not offered.)
        match e.file_type() {
            Ok(t) if t.is_dir() => files(&e.path(), &name, out),
            Ok(t) if t.is_file() && !name.contains("/.") => out.push(name),
            _ => {}
        }
    }
}

/// What `packs` offer (a base's parent chain, root first), sorted by group and name. Of a
/// thing in more than one of them, the last one's: it is what is played.
pub fn find(packs: &[&PackInfo]) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for p in packs {
        let mut add = |piece: Piece| {
            out.retain(|x| (&x.group, &x.name) != (&piece.group, &piece.name));
            out.push(piece);
        };
        for folder in DEFINED_IN {
            for path in super::yaml_files(&p.dir.join(folder)) {
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                for (group, name, _) in blocks(&text) {
                    add(Piece { group, name, pack: p.id.clone(), file: path.clone(), folder: Some(folder) });
                }
            }
        }
        for folder in FILES_IN {
            let mut found = Vec::new();
            files(&p.dir.join(folder), folder, &mut found);
            for name in found {
                let file = p.dir.join(&name);
                add(Piece { group: folder.into(), name, pack: p.id.clone(), file, folder: None });
            }
        }
    }
    out.sort_by(|a, b| (&a.group, &a.name).cmp(&(&b.group, &b.name)));
    out
}

/// A definition's text as its file has it, or what a file is, to show before it is taken.
pub fn text_of(piece: &Piece) -> String {
    let size = || std::fs::metadata(&piece.file).map_or(0, |m| m.len().div_ceil(1024));
    if piece.folder.is_none() {
        return format!("{}\n{} KB, from '{}'", piece.name, size(), piece.pack);
    }
    let text = std::fs::read_to_string(&piece.file).unwrap_or_default();
    let found = blocks(&text).into_iter().find(|(g, n, _)| (g, n) == (&piece.group, &piece.name));
    found.map_or(String::new(), |(_, _, t)| t)
}

/// Where in the mod at `dir` a piece goes.
fn place(dir: &Path, piece: &Piece) -> PathBuf {
    match piece.folder {
        Some(folder) => dir.join(folder).join(format!("{}-{}.yaml", piece.group, piece.name)),
        None => dir.join(&piece.name),
    }
}

/// Whether the mod at `dir` has taken this piece already.
pub fn has(dir: &Path, piece: &Piece) -> bool {
    place(dir, piece).exists()
}

/// Copies a piece into the mod at `dir`; returns the files written, relative to it. A
/// definition gets a file of its own. A model brings its materials and their textures along.
/// Nothing that is there already is replaced.
pub fn take(dir: &Path, piece: &Piece) -> Result<Vec<String>, String> {
    let to = place(dir, piece);
    if to.exists() {
        return Err(format!("{} is in the mod already", piece.name));
    }
    let shown = |p: &Path| p.strip_prefix(dir).unwrap_or(p).to_string_lossy().replace('\\', "/");
    let write = |to: &Path, bytes: &[u8]| -> Result<String, String> {
        let folder = to.parent().unwrap_or(dir);
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        crate::settings::write_whole(to, bytes).map_err(|e| format!("{}: {e}", to.display()))?;
        Ok(shown(to))
    };
    let read = |p: &Path| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()));
    if piece.folder.is_some() {
        let text = String::from_utf8_lossy(&read(&piece.file)?).into_owned();
        let found = blocks(&text).into_iter().find(|(g, n, _)| (g, n) == (&piece.group, &piece.name));
        let (_, _, block) = found.ok_or(format!("{} is no longer in {}", piece.name, piece.file.display()))?;
        let text = format!(
            "# Taken from '{}'. What stands here replaces the original, key by key: keys you delete\n\
             # keep the original's value.\n{}:\n{}\n",
            piece.pack,
            piece.group,
            block.trim_end()
        );
        return Ok(vec![write(&to, text.as_bytes())?]);
    }
    let bytes = read(&piece.file)?;
    let mut done = vec![write(&to, &bytes)?];
    if piece.name.ends_with(".obj") {
        // The model's material libraries, and the textures those name.
        let named = |text: &[u8], key: &str| -> Vec<String> {
            let text = String::from_utf8_lossy(text).into_owned();
            text.lines().filter_map(|l| l.trim().strip_prefix(key)).map(|s| s.trim().to_string()).collect()
        };
        let mut beside = |from: &Path, to: &Path, name: &str| -> Option<(PathBuf, PathBuf, Vec<u8>)> {
            // Checked: a name in a model must not lead out of the pack or the mod.
            // (`join` with an absolute path would forget the folder it starts from.)
            if Path::new(name).has_root() || name.contains(':') {
                return None;
            }
            let base = shown(to.parent()?);
            let inside = super::vfs::pack_path(&format!("{base}/{name}")).ok()?;
            let (src, dst) = (from.parent()?.join(name), dir.join(inside));
            let bytes = std::fs::read(&src).ok()?;
            if !dst.exists() {
                done.push(write(&dst, &bytes).ok()?);
            }
            Some((src, dst, bytes))
        };
        for lib in named(&bytes, "mtllib ") {
            let Some((src, dst, text)) = beside(&piece.file, &to, &lib) else { continue };
            for texture in named(&text, "map_Kd ") {
                beside(&src, &dst, &texture);
            }
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of the test's own.
    fn root(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("oi-workshop-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    const RULES: &str = "# File.\n\nbeams:\n  # Short.\n  ray:\n    damage: 5\n    # inside\n    range: 1km\n\n  # Long,\n  # very.\n  lance: {damage: 9}\n\nmessage: hello\nlist: [a]\nships:\n  dart:\n    model: models/dart.obj\n";

    #[test]
    fn a_name_makes_an_id() {
        assert_eq!(id_from("  My 2nd Mod!  "), "my-2nd-mod");
        assert_eq!(id_from("../../etc"), "etc", "no way out of the folder");
        assert_eq!(id_from("!?"), "");
    }

    #[test]
    fn definitions_are_found_with_their_comments() {
        let b = blocks(RULES);
        let names: Vec<_> = b.iter().map(|(s, n, _)| format!("{s}.{n}")).collect();
        assert_eq!(names, ["beams.ray", "beams.lance", "ships.dart"]);
        assert!(b[0].2.starts_with("  # Short.\n  ray:\n") && b[0].2.contains("range: 1km"), "{}", b[0].2);
        assert!(!b[0].2.contains("Long"), "the next one's comment is not its own");
        assert_eq!(b[1].2.trim_end(), "  # Long,\n  # very.\n  lance: {damage: 9}");
    }

    #[test]
    fn every_definition_of_the_default_campaign_can_be_taken() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/default");
        let p = PackInfo::load(&dir).unwrap();
        let all = find(&[&p]);
        let of = |g: &str| all.iter().filter(|x| x.group == g).count();
        assert!(of("missions") > 50 && of("ships") > 20 && of("textures") > 20, "{}", all.len());
        for path in DEFINED_IN.iter().flat_map(|f| super::super::yaml_files(&dir.join(f))) {
            for (section, id, block) in blocks(&std::fs::read_to_string(&path).unwrap()) {
                let doc = crate::formats::yaml::parse(&format!("{section}:\n{block}\n"));
                let doc = doc.unwrap_or_else(|e| panic!("{}: {section}.{id}: {e}", path.display()));
                let entry = super::super::schema::Get(&doc).node(&section).cloned();
                assert!(entry.is_some_and(|n| super::super::schema::Get(&n).node(&id).is_some()), "{section}.{id}");
            }
        }
    }

    #[test]
    fn new_mods_and_packs_load() {
        let mods = root("new");
        let new = |name: &str, kind| New { name: name.into(), kind, base: "base".into(), requires_original: false };
        let dir = create(&mods, &new("Fast: \"Darts\"", PackKind::Addon), &[]).unwrap();
        let p = PackInfo::load(&dir).unwrap();
        assert_eq!((p.id.as_str(), p.name.as_str(), p.kind), ("fast-darts", "Fast: \"Darts\"", PackKind::Addon));
        assert_eq!(p.targets, ["base"]);
        let dir = create(&mods, &new("War", PackKind::Campaign), &[]).unwrap();
        assert_eq!(PackInfo::load(&dir).unwrap().parent.as_deref(), Some("base"));
        assert!(create(&mods, &new("war!", PackKind::Addon), &[]).unwrap_err().contains("already"));
        assert!(create(&mods, &new("Base", PackKind::Addon), &["base".into()]).unwrap_err().contains("already"));
        assert!(create(&mods, &new(" ", PackKind::Addon), &[]).is_err());
        std::fs::remove_dir_all(&mods).unwrap();
    }

    /// Taken into a mod and changed there, a definition and a model are what the game plays.
    #[test]
    fn what_a_mod_takes_replaces_the_original() {
        let root = root("take");
        let (packs, mods) = (root.join("packs"), root.join("mods"));
        let base = packs.join("base");
        put(base.join("pack.yaml"), "id: base\nkind: campaign\n");
        put(base.join("rules/all.yaml"), RULES);
        put(base.join("models/dart.obj"), "mtllib dart.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl m\nf 1 2 3\n");
        put(base.join("models/dart.mtl"), "newmtl m\nmap_Kd ../textures/skin.png\nmap_Kd ../../../secret.png\n");
        put(base.join("textures/skin.png"), "png");
        put(root.join("secret.png"), "private");
        let new = New { name: "M".into(), kind: PackKind::Addon, base: "base".into(), requires_original: false };
        let dir = create(&mods, &new, &[]).unwrap();
        let all = find(&[&PackInfo::load(&base).unwrap()]);
        let piece = |n: &str| all.iter().find(|p| p.name == n).unwrap();
        assert!(!has(&dir, piece("dart")));
        assert_eq!(take(&dir, piece("dart")).unwrap(), ["rules/ships-dart.yaml"]);
        assert!(has(&dir, piece("dart")) && take(&dir, piece("dart")).is_err(), "never replaced");
        assert_eq!(
            take(&dir, piece("models/dart.obj")).unwrap(),
            ["models/dart.obj", "models/dart.mtl", "textures/skin.png"],
            "with its materials and textures, and nothing from outside the pack"
        );
        let changed = "mtllib dart.mtl\nv 0 0 0\nv 7 0 0\nv 0 7 0\nusemtl m\nf 1 2 3\n";
        put(dir.join("models/dart.obj"), changed);
        let cfg = super::super::ContentConfig { pack_dirs: vec![packs], mods_dir: Some(mods), ..Default::default() };
        let c = super::super::Content::load(&cfg).unwrap();
        assert_eq!(c.packs.len(), 2);
        // The rule is the base's; the file it names is the mod's.
        assert_eq!(c.read_pack_file(0, "models/dart.obj").unwrap(), changed.as_bytes());
        // A definition taken into a mod still finds the files that stayed in the base.
        std::fs::remove_file(dir.join("models/dart.obj")).unwrap();
        assert!(c.read_pack_file(1, "models/dart.obj").unwrap().starts_with(b"mtllib"));
        assert!(c.read_pack_file(1, "models/none.obj").is_err());
        // And the model of another mod, although the definition is now this mod's.
        let other = New { name: "N".into(), kind: PackKind::Addon, base: "base".into(), requires_original: false };
        put(create(&root.join("mods"), &other, &[]).unwrap().join("models/dart.obj"), changed);
        let cfg = super::super::ContentConfig {
            pack_dirs: vec![root.join("packs")],
            mods_dir: Some(root.join("mods")),
            ..Default::default()
        };
        let c = super::super::Content::load(&cfg).unwrap();
        assert_eq!((c.packs.len(), c.packs[1].id.as_str()), (3, "m"));
        assert_eq!(c.read_pack_file(1, "models/dart.obj").unwrap(), changed.as_bytes());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
