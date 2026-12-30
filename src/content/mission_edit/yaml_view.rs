//! # What will be saved, beside what was there
//!
//! For the editor's *Show YAML*: each file that *Save* would write
//! ([`Doc::files`]), compared line by line with what is on the disk. A mission of the base
//! that the mod has no file for yet is compared with the base's definition, so that it can be
//! seen what is taken and what is changed.

use super::*;

/// One line of the comparison. A side that has no line here is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Line number and text of what was there.
    pub old: Option<(usize, String)>,
    /// Line number and text of what will be there.
    pub new: Option<(usize, String)>,
    pub changed: bool,
}

/// One file, compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    /// The file, from the mod's folder.
    pub name: String,
    /// What the left side is, in words.
    pub was: String,
    pub rows: Vec<Row>,
}

/// Which lines of two texts are the same, as rows. Lines that were replaced stand side by
/// side.
///
/// This is the textbook *longest common subsequence*: `common[i][j]` is how many lines the two
/// texts can still have in common from line `i` of the old and `j` of the new on. Mission files
/// are a few hundred lines, so the whole table is cheap.
pub fn compare(old: &str, new: &str) -> Vec<Row> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let wide = b.len() + 1;
    let mut common = vec![0u32; (a.len() + 1) * wide];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i * wide + j] = if a[i] == b[j] {
                common[(i + 1) * wide + j + 1] + 1
            } else {
                common[(i + 1) * wide + j].max(common[i * wide + j + 1])
            };
        }
    }
    let mut rows = Vec::new();
    // Lines taken out and put in since the last line both have.
    let (mut out, mut into): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    let flush = |rows: &mut Vec<Row>, out: &mut Vec<usize>, into: &mut Vec<usize>| {
        for k in 0..out.len().max(into.len()) {
            rows.push(Row {
                old: out.get(k).map(|&i| (i + 1, a[i].to_string())),
                new: into.get(k).map(|&j| (j + 1, b[j].to_string())),
                changed: true,
            });
        }
        out.clear();
        into.clear();
    };
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            flush(&mut rows, &mut out, &mut into);
            rows.push(Row {
                old: Some((i + 1, a[i].to_string())),
                new: Some((j + 1, b[j].to_string())),
                changed: false,
            });
            (i, j) = (i + 1, j + 1);
        } else if j == b.len() || i < a.len() && common[(i + 1) * wide + j] >= common[i * wide + j + 1] {
            out.push(i);
            i += 1;
        } else {
            into.push(j);
            j += 1;
        }
    }
    flush(&mut rows, &mut out, &mut into);
    rows
}

/// The files of the mission `doc` as *Save* would leave them; if nothing is to be saved, the
/// mission's file (or the base's definition) as it is.
pub fn files(library: &Library, doc: &Doc) -> Result<Vec<Compared>, String> {
    let name = |file: &Path| file.strip_prefix(&library.dir).unwrap_or(file).to_string_lossy().replace('\\', "/");
    let base = library.below.get(&doc.id);
    let snippet = || base.and_then(|b| Library::snippet(&b.file, &b.key)).unwrap_or_default();
    let written = doc.files(library)?;
    if written.is_empty() {
        let (file, was, text) = match library.own.get(&doc.id).and_then(|o| o.first()) {
            Some(o) => (name(&o.file), "the file as it is".to_string(), read(&o.file)?),
            None => {
                let pack = base.map_or("the base", |b| b.pack.as_str());
                (doc.id.clone(), format!("as {pack} defines it"), snippet())
            }
        };
        return Ok(vec![Compared { name: file, was, rows: compare(&text, &text) }]);
    }
    let mut out = Vec::new();
    for (file, text) in written {
        let (was, old) = if file.exists() {
            ("in the file now".to_string(), read(&file)?)
        } else if file.parent().is_some_and(|p| p.ends_with("missions")) && base.is_some() {
            let pack = base.map_or("the base", |b| b.pack.as_str());
            (format!("as {pack} defines it (the file is new)"), snippet())
        } else {
            ("nothing: the file is new".to_string(), String::new())
        };
        out.push(Compared { name: name(&file), was, rows: compare(&old, &text) });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides(rows: &[Row]) -> Vec<(String, String, bool)> {
        let text = |s: &Option<(usize, String)>| s.as_ref().map_or(String::new(), |s| s.1.clone());
        rows.iter().map(|r| (text(&r.old), text(&r.new), r.changed)).collect()
    }

    fn row(a: &str, b: &str, changed: bool) -> (String, String, bool) {
        (a.into(), b.into(), changed)
    }

    #[test]
    fn replaced_lines_stand_side_by_side_and_new_ones_alone() {
        let rows = compare("a\nb\nc\nd\n", "a\nB\nc\nd\ne\n");
        let same = |t| row(t, t, false);
        assert_eq!(sides(&rows), [same("a"), row("b", "B", true), same("c"), same("d"), row("", "e", true)]);
        assert_eq!(rows[4].new.as_ref().map(|n| n.0), Some(5), "numbered as in the new text");
        assert!(compare("x\ny\n", "x\ny\n").iter().all(|r| !r.changed));
        assert_eq!(sides(&compare("", "n\n")), [row("", "n", true)]);
        assert_eq!(sides(&compare("o\n", "")), [row("o", "", true)]);
    }
}
