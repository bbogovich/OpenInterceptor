//! # What making a thing takes, in words
//!
//! The works screen's lists tell what an item or craft costs to make (money, and the parts
//! the supply chain brings), how long the base's workshops need for it, and what a job in
//! the queue is waiting for. The figures come from [`crate::campaign`]; this module only
//! words them.

use crate::campaign::production::{unit_cost, JobWait};
use crate::campaign::supplies::Source;
use crate::campaign::{parts_of, Campaign, Product};
use crate::content::strategy::StrategyDef;

use super::money;

/// What the screens call a product.
fn name(def: &StrategyDef, p: Product) -> String {
    match p {
        Product::Item(i) => def.items[i].name.clone(),
        Product::Hull(h) => def.hulls[h].name.clone(),
        Product::Pilot(_) | Product::Craft(_) => "pilot".into(),
    }
}

/// A resource's or component's name, in the middle of a sentence.
fn goods(def: &StrategyDef, id: &str) -> String {
    def.logistics.as_ref().map_or_else(|| id.to_string(), |l| l.goods_name(id)).to_lowercase()
}

/// An amount without needless decimals.
fn amount(n: f32) -> String {
    let tenths = (n * 10.0).round() / 10.0;
    format!("{tenths}")
}

/// `hours` in words: hours up to two days, then days.
fn time(hours: f32) -> String {
    match hours {
        h if h < 48.0 => format!("{:.0} h", h.ceil()),
        h => format!("{:.0} days", (h / 24.0).ceil()),
    }
}

/// How long `work` takes at base `b` with all its workers on it (`None`: it has none).
fn duration(c: &Campaign, def: &StrategyDef, b: usize, work: f32) -> Option<String> {
    let rate = c.work_rate(def, b);
    (rate > 0.0).then(|| time(work / rate))
}

fn work_of(def: &StrategyDef, p: Product) -> f32 {
    match p {
        Product::Item(i) => def.items[i].prod_time,
        Product::Hull(h) => def.hulls[h].prod_time,
        Product::Pilot(_) | Product::Craft(_) => 0.0,
    }
}

/// The cost column: the money, and whether parts are used too.
pub(super) fn cost_cell(c: &Campaign, def: &StrategyDef, p: Product) -> String {
    let cost = unit_cost(c, def, p);
    match (parts_of(def, p).is_empty(), cost > 0.0) {
        (true, _) => money(cost),
        (false, true) => format!("{} + parts", money(cost)),
        (false, false) => "materials only".into(),
    }
}

/// The time column.
pub(super) fn time_cell(c: &Campaign, def: &StrategyDef, b: usize, p: Product) -> String {
    duration(c, def, b, work_of(def, p)).unwrap_or_else(|| "-".into())
}

/// A plain list's row: name, cost and time.
pub(super) fn line(c: &Campaign, def: &StrategyDef, b: usize, p: Product) -> String {
    let craft = if matches!(p, Product::Hull(_)) { " (craft)" } else { "" };
    format!("{}{craft} - {}, {}", name(def, p), cost_cell(c, def, p), time_cell(c, def, b, p))
}

/// Where goods that a job lacks come from, in words; `None`: only from the player's own works.
fn whence(c: &Campaign, def: &StrategyDef, b: usize, id: &str) -> Option<String> {
    let firm = |k: usize| def.logistics.as_ref().map_or("", |l| l.corporations[k].name.as_str());
    Some(match c.source_of(def, b, id)? {
        Source::Coming(Some(h)) => format!("on the way, {}", time(h as f32)),
        Source::Coming(None) => "on the way".into(),
        Source::Own => "from your own works".into(),
        Source::Stock(k, each) => format!("from {}, {} each", firm(k), money(each)),
        Source::Made(k) => format!("{} is making it", firm(k)),
        Source::Earth(each, h) => format!("from Earth, {} each, {}", money(each), time(h as f32)),
        Source::Refused(k) => format!("unavailable: {} refuses to sell to you", firm(k)),
        Source::Nobody => "not to be had: it must be captured".into(),
        Source::CutOff => "nobody in the region has any".into(),
    })
}

/// What the missing `parts` for one will cost, and who sends them, in a line; `None`: only the
/// player's own works do.
fn bill(c: &Campaign, def: &StrategyDef, b: usize, parts: &[(String, f32)]) -> Option<String> {
    let l = def.logistics.as_ref()?;
    let (mut cost, mut from, mut notes) = (0.0, Vec::<String>::new(), Vec::new());
    for (g, n) in parts {
        let short = n - c.goods_at(def, b, g);
        if short <= 0.0 {
            continue;
        }
        let (each, who) = match c.source_of(def, b, g)? {
            Source::Stock(k, each) => (each, l.corporations[k].name.clone()),
            Source::Earth(each, h) => (each, format!("Earth ({})", time(h as f32))),
            _ => {
                notes.push(format!("{} {}", goods(def, g), whence(c, def, b, g)?));
                continue;
            }
        };
        cost += each * short.ceil() as f64;
        if !from.contains(&who) {
            from.push(who);
        }
    }
    if !from.is_empty() {
        notes.insert(0, format!("{} of parts from {}", money(cost), from.join(" and ")));
    }
    Some(format!("To come: {}", notes.join("; ")))
}

/// Everything making one takes, with what the base has of each part.
pub(super) fn needs(c: &Campaign, def: &StrategyDef, b: usize, p: Product) -> String {
    let parts = parts_of(def, p);
    let cost = unit_cost(c, def, p);
    let pay = match (cost > 0.0, parts.is_empty()) {
        (true, true) => money(cost),
        (true, false) => format!("{} for labour", money(cost)),
        (false, _) => "no labour cost".into(),
    };
    let takes = duration(c, def, b, work_of(def, p)).unwrap_or_else(|| "no workshop here to make it".into());
    let mut out = format!("{}: {pay}, {takes}", name(def, p));
    if let (Product::Item(i), true) = (p, def.logistics.as_ref().is_some_and(|l| l.trade.selling.is_some())) {
        out += &format!(". Sells for {}", money(c.sale_price(def, i)));
    }
    if !parts.is_empty() {
        let each: Vec<String> = parts
            .iter()
            .map(|(g, n)| format!("{} {} (here: {})", amount(*n), goods(def, g), amount(c.goods_at(def, b, g).floor())))
            .collect();
        out += &format!("\nNeeds {}", each.join(", "));
        if parts.iter().any(|(g, n)| c.goods_at(def, b, g) < *n) {
            out += "\n";
            out += &bill(c, def, b, parts)
                .unwrap_or_else(|| "Mines and manufacturing centers send what is missing.".into());
        }
    }
    out
}

/// How job `j` of base `b` stands: the time left on the unit being made, or what it waits for.
pub(super) fn progress(c: &Campaign, def: &StrategyDef, b: usize, j: usize) -> String {
    match c.job_wait(def, b, j) {
        Some(JobWait::Parts(missing)) => {
            let list: Vec<String> = missing
                .iter()
                .map(|(g, n)| {
                    let from = whence(c, def, b, g).map_or(String::new(), |w| format!(" ({w})"));
                    format!("{} {}{from}", amount(n.ceil()), goods(def, g))
                })
                .collect();
            format!("waiting for {}", list.join(", "))
        }
        Some(JobWait::Workshop) => "no workshop here to make it".into(),
        Some(JobWait::Room) => "waiting for room in the store".into(),
        Some(JobWait::Money) => "waiting for money".into(),
        None => {
            let left = c.bases.get(b).and_then(|b| b.jobs.get(j)).map_or(0.0, |j| j.left);
            duration(c, def, b, left)
                .map_or_else(|| "no workshop here to make it".into(), |t| format!("{t} of work left on this one"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_amounts_are_worded_shortly() {
        assert_eq!((time(0.2), time(47.5), time(600.0)), ("1 h".into(), "48 h".into(), "25 days".into()));
        assert_eq!((amount(8.0), amount(2.25)), ("8".into(), "2.3".into()));
    }
}
