//! # The simple fields, and the parts that come later
//!
//! Both lists are made from the schema ([`crate::content::mission_edit::fields`]).

use super::mission::{Item, Kind};
use crate::content::mission_edit::{fields, Doc, Library};
use crate::formats::yaml::Node;

pub(super) fn items(doc: &Doc, library: &Library, specs: &[fields::Spec]) -> Vec<Item> {
    let effective = doc.effective(library);
    specs
        .iter()
        .map(|spec| {
            let node = spec.path.iter().try_fold(&effective, |n, p| n.get(p)).filter(|n| !n.is_null());
            let shown = node.map(fields::show);
            let note = match (&shown, node) {
                (None, _) => "not set".to_string(),
                (Some(None), _) => "set per difficulty level: not editable yet".to_string(),
                _ if !doc.says(&spec.path) => "inherited".to_string(),
                _ => String::new(),
            };
            let mut help = spec.doc.to_string();
            let locked = matches!(shown, Some(None));
            let shown = shown.flatten().unwrap_or_default();
            if matches!(spec.ty, crate::content::schema::Ty::Numbers(_)) {
                help += "\n\nNumbers with commas between them.";
            }
            let label = spec.label();
            let kind = if locked { Kind::Locked } else { Kind::Field(spec.clone()) };
            Item { label, shown, note, help, kind }
        })
        .collect()
}

/// The keys that have pages of their own in a later version. They are kept as they are.
pub(super) fn later(doc: &Doc, library: &Library, keys: &[(&'static str, &'static str)]) -> Vec<Item> {
    let effective = doc.effective(library);
    keys.iter()
        .map(|&(name, help)| {
            let used = effective.get(name).filter(|n| !n.is_null());
            let size = match used.map(|n| (n.as_map(), n.as_seq())) {
                Some((Some(m), _)) => format!("{} set", m.len()),
                Some((_, Some(s))) => format!("{} in the list", s.len()),
                Some(_) => "set".into(),
                None => "not used".into(),
            };
            let mut help = format!("{help}\n\nNot editable yet. Saving keeps it as it is; change it in the file.");
            if let Some(names) = used.and_then(Node::as_map) {
                let names: Vec<&str> = names.iter().map(|(k, _)| k.as_str()).collect();
                help += &format!("\n\nHere: {}", names.join(", "));
            }
            Item { label: name.to_string(), shown: size, note: "not editable yet".into(), help, kind: Kind::Locked }
        })
        .collect()
}
