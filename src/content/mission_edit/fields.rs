//! # The simple fields, made from the schema
//!
//! The editor's field pages are not written out by hand: they are read from the schema that
//! checks mod files ([`crate::content::files`]). A key added to the engine therefore shows up
//! in the editor with its help text. A field is *simple* when one line holds its value: a
//! text, a number, a yes or no, one of a list, a few numbers or ids. Everything else (the
//! groups, waves, conditions …) belongs to pages of later stages and is kept as it is.

use crate::content::schema::{self, Field, Ty};
use crate::formats::yaml::{Node, Value};

/// The keys that hold texts: they have the briefing page.
const TEXTS: [&str; 5] = ["name", "briefing", "orders", "debrief", "chatter"];

/// A field of the simple pages.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    /// Where it is in the mission: `["timer", "after"]`.
    pub path: Vec<&'static str>,
    pub ty: Ty,
    /// The schema's help text.
    pub doc: &'static str,
}

impl Spec {
    /// `timer.after`.
    pub fn label(&self) -> String {
        self.path.join(".")
    }
}

/// The keys of a mission definition, from the schema.
fn mission_fields() -> Vec<Field> {
    // (`section` gives the type of one entry of the section: a definition.)
    match crate::content::files::section("missions") {
        Some(Ty::Def(fields)) => fields,
        _ => Vec::new(),
    }
}

fn is_simple(ty: &Ty) -> bool {
    match ty {
        Ty::Num | Ty::Qty(_) | Ty::Bool | Ty::Text | Ty::Name | Ty::Asset | Ty::Enum(_) | Ty::Numbers(_) => true,
        Ty::List(inner) => **inner == Ty::Name,
        Ty::Either(a, b) => is_simple(a) && is_simple(b),
        Ty::Condition | Ty::Dict(_) | Ty::Struct(_) | Ty::Def(_) => false,
    }
}

/// The fields of a key, if all of it can be edited: itself, or a struct of simple keys.
fn specs_of(field: &Field) -> Vec<Spec> {
    match &field.ty {
        Ty::Struct(inner) if inner.iter().all(|f| is_simple(&f.ty)) => {
            inner.iter().map(|f| Spec { path: vec![field.name, f.name], ty: f.ty.clone(), doc: f.doc }).collect()
        }
        ty if is_simple(ty) => vec![Spec { path: vec![field.name], ty: ty.clone(), doc: field.doc }],
        _ => Vec::new(),
    }
}

/// Every simple field of a mission, in the schema's order.
pub fn simple() -> Vec<Spec> {
    mission_fields().iter().filter(|f| !TEXTS.contains(&f.name)).flat_map(specs_of).collect()
}

/// The keys that cannot be edited yet: name and help text.
pub fn later() -> Vec<(&'static str, &'static str)> {
    let editable = |f: &Field| TEXTS.contains(&f.name) || !specs_of(f).is_empty();
    mission_fields().iter().filter(|f| !editable(f)).map(|f| (f.name, f.doc)).collect()
}

/// A value on one line, as the field shows it. `None`: it has a shape the field cannot show
/// (a value per difficulty level, say).
pub fn show(node: &Node) -> Option<String> {
    match &node.value {
        Value::Null => Some(String::new()),
        Value::Scalar { text, .. } => Some(text.clone()),
        Value::Seq(items) => {
            items.iter().map(|i| i.as_str().map(str::to_string)).collect::<Option<Vec<_>>>().map(|v| v.join(", "))
        }
        Value::Map(_) => None,
    }
}

/// A scalar, quoted if it would otherwise be read as something else than words.
fn word(text: &str) -> Node {
    let other = schema::boolean(text).is_some() || text.parse::<f64>().is_ok() || matches!(text, "~" | "null");
    Node { value: Value::Scalar { text: text.to_string(), quoted: other }, line: 0 }
}

/// What was typed into a field of type `ty`, as a value. `None`: the field was emptied.
pub fn read(ty: &Ty, typed: &str) -> Result<Option<Node>, String> {
    let t = typed.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let list = |items: Vec<Node>| Node { value: Value::Seq(items), line: 0 };
    let parts = || t.split(',').map(str::trim).filter(|p| !p.is_empty());
    let node = match ty {
        Ty::Numbers(n) => {
            let numbers: Vec<Node> = parts().map(|p| Node::text(p, 0)).collect();
            if numbers.len() != *n {
                return Err(format!("expected {n} numbers, with commas between them"));
            }
            list(numbers)
        }
        Ty::List(_) => list(parts().map(word).collect()),
        Ty::Either(a, b) => return read(a, t).or_else(|_| read(b, t)),
        Ty::Text | Ty::Asset => word(typed),
        Ty::Name => word(t),
        _ => Node::text(t, 0),
    };
    // The same check the game makes when it loads the file.
    let mut problems = Vec::new();
    schema::validate(&node, ty, "", &mut problems);
    match problems.into_iter().next() {
        Some(p) => Err(p.message),
        None if matches!(ty, Ty::Num) && !t.parse::<f32>().is_ok_and(f32::is_finite) => {
            Err(format!("'{t}' is not a number"))
        }
        None => Ok(Some(node)),
    }
}

/// The words a field can be stepped through, for yes/no and one-of-a-list types.
pub fn words(ty: &Ty) -> Option<Vec<String>> {
    match ty {
        Ty::Bool => Some(vec!["yes".into(), "no".into()]),
        Ty::Enum(w) => Some(w.iter().map(|w| w.to_string()).collect()),
        _ => None,
    }
}
