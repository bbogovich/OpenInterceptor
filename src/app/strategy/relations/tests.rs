//! Tests of the RELATIONS report's rows and layout.

use super::*;
use crate::content::strategy::tests::{build, SAMPLE};

/// The sample campaign with relations that move: two factions and two corporations.
fn def() -> StrategyDef {
    let text = format!(
        "{SAMPLE}\nrelations: {{dynamic: true, start: {{senate: 40, raiders: -70}}, drift: 0, \
         stances: {{hostile: -40, wary: -10, neutral: 20, friendly: 60}}}}\n"
    );
    build(&text).0.expect("the sample builds")
}

fn face(id: &str) -> Face {
    Face { id: id.into(), name: format!("The {id}"), colour: [0.5, 0.5, 0.5] }
}

/// Moves a standing as a battle would, without its announcements.
fn set(c: &mut Campaign, id: &str, v: f32) {
    c.story.standing.retain(|(f, _)| f != id);
    c.story.standing.push((id.into(), v));
}

#[test]
fn a_source_names_its_group() {
    assert_eq!(Group::of_list("report_relations_factions"), Some(Group::Factions));
    assert_eq!(Group::of_graph("relations_companies"), Some(Group::Companies));
    assert_eq!(Group::of_graph("relations"), Some(Group::All));
    assert_eq!((Group::of_list("report_income"), Group::of_graph("income")), (None, None));
    assert_eq!(super::super::tab_of("report_relations"), Some(Tab::Relations(Group::All)));
}

#[test]
fn rows_give_the_reputation_stance_and_the_months_change() {
    let def = def();
    let mut c = Campaign::new(&def, 0, 1);
    let faces = [face("senate")];
    let all = sides(&c, &def, &faces, &[], Group::Factions);
    let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["The senate", "Raiders"], "an id without a name is made readable");
    // Six weeks in: the senate has been at 40, then 60.
    set(&mut c, "senate", 60.0);
    c.hours = 24.0 * 42.0;
    let r = rows(&c, &def, &all, None);
    assert_eq!(r[0].cells, ["", "The senate", "80%", "friendly", "+10"]);
    assert_eq!(r[1].cells, ["", "Raiders", "15%", "hostile", "0"]);
    assert_eq!(r[0].swatch, Some([0.5, 0.5, 0.5]));
}

#[test]
fn a_past_month_is_read_from_the_diary() {
    let def = def();
    let mut c = Campaign::new(&def, 0, 1);
    for (month, hour, v) in [(1, 720.0, 0.0), (2, 1440.0, -20.0)] {
        c.history.push(Default::default());
        c.standings.push(hour, month, &[("senate".into(), v)]);
    }
    set(&mut c, "senate", -40.0);
    c.hours = 1500.0;
    assert_eq!(then_and_now(&c, "senate", Some(0)), (Some(0.0), Some(40.0)));
    assert_eq!(then_and_now(&c, "senate", Some(1)), (Some(-20.0), Some(0.0)));
    assert_eq!(then_and_now(&c, "senate", Some(2)), (Some(-40.0), Some(-20.0)));
    assert_eq!(then_and_now(&c, "senate", None), (Some(-40.0), Some(0.0)), "a month before is in month 1");
    assert_eq!(then_and_now(&c, "nobody", Some(0)).0, None);
}

#[test]
fn the_axis_spans_at_least_three_months_and_at_most_the_screens() {
    let def = def();
    let mut c = Campaign::new(&def, 0, 1);
    c.hours = 100.0;
    let w = window(&c, &def, None, 12);
    assert_eq!((w.first, w.bounds.len(), w.until, w.live), (0, 4, 100.0, true));
    assert_eq!(w.x(0.0, 10.0, 300.0), 10.0);
    assert_eq!(w.x(w.bounds[3], 10.0, 300.0), 310.0);
    // Twenty months on, the last twelve.
    for m in 1..=20u32 {
        c.history.push(Default::default());
        c.standings.push(m as f64 * 720.0, m, &[("senate".into(), 0.0)]);
    }
    c.hours = 20.0 * 720.0 + 24.0;
    let w = window(&c, &def, None, 12);
    assert_eq!((w.first, w.bounds.len()), (9, 13));
    assert!(w.bounds[11] < c.hours && c.hours < w.bounds[12]);
    // A month gone by ends the lines where it ended.
    let w = window(&c, &def, Some(4), 12);
    assert_eq!((w.first, w.live, w.until), (0, false, w.bounds[5]));
}

#[test]
fn a_line_runs_from_the_diary_to_now() {
    let def = def();
    let mut c = Campaign::new(&def, 0, 1);
    set(&mut c, "senate", 100.0);
    c.hours = 50.0;
    let w = window(&c, &def, None, 12);
    assert_eq!(line_of(&c, "senate", &w), [(0.0, 70.0), (50.0, 100.0)]);
    let plot = plot_of([0.0, 0.0, 164.0, 130.0]);
    assert_eq!(plot, [34.0, 6.0, 100.0, 100.0]);
    assert_eq!((y_of(plot, 0.0), y_of(plot, 80.0).round(), y_of(plot, 100.0)), (106.0, 26.0, 6.0));
}

#[test]
fn a_veiled_faction_is_not_shown_and_the_palette_keeps_places() {
    let mut def = def();
    def.veil = Some(crate::content::strategy::Veil { faction: "senate".into(), until: "met".into(), meanwhile: None });
    let mut c = Campaign::new(&def, 0, 1);
    let palette = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let seen = sides(&c, &def, &[], &palette, Group::All);
    assert!(seen.iter().all(|s| s.id != "senate"));
    assert_eq!(seen[0].colour, [0.0, 1.0, 0.0], "raiders are second whoever is hidden");
    c.flags.push("met".into());
    assert_eq!(sides(&c, &def, &[], &palette, Group::All)[0].colour, [1.0, 0.0, 0.0]);
}

#[test]
fn a_company_that_went_over_says_so() {
    let def = def();
    let c = {
        let mut c = Campaign::new(&def, 0, 1);
        c.logistics.firms.list.push(Default::default());
        c.logistics.firms.list[0].defected = true;
        c
    };
    let side = Side { id: "firm".into(), name: "Firm".into(), colour: [1.0; 3], corporation: Some(0) };
    assert_eq!(rows(&c, &def, std::slice::from_ref(&side), None)[0].cells[3], "with the enemy");
    let mut later = c;
    later.history.push(Default::default());
    assert_ne!(rows(&later, &def, &[side], Some(0))[0].cells[3], "with the enemy");
}
