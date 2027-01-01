//! The rules of transfers, one test for each case the design page names, on a small made-up map
//! where every distance is a round number: a - b - c in a row, 2000 units (2 light years, 20 hours)
//! from star to star, and d, to which no lane is charted.

use super::*;
use crate::campaign::logistics::Facility;
use crate::campaign::{save, Base, Contact, ModuleInst};
use crate::content::strategy::tests::build;

const SAMPLE: &str = "\
start: {date: 2084-03-01, money: 9000000, map: m, pilots: 1, bases: [{type: hq, system: a, name: Home}]}
maps:
  m:
    kind: fixed
    travel: lanes
    unit_ly: 0.001
    systems:
      a: {pos: [0, 0]}
      b: {pos: [2000, 0], deposits: {iron: {rate: 240, reserve: 100000}, cosmium: {rate: 24, reserve: 5000}}}
      c: {pos: [4000, 0]}
      d: {pos: [9000, 9000]}
    lanes: [{between: [a, b]}, {between: [b, c]}]
research: {rocketry: {size: 10}, talk: {size: 10}}
research_model: {rate: 0}
items:
  gun: {kind: beam, size: 10}
  prisoner: {kind: artefact, size: 0}
  iron: {kind: material, size: 0.1}
  cosmium: {kind: material, size: 0.1}
hulls:
  rocket: {cost: 1, prod_time: 10, speed: 1000, components: {iron: 40}}
base_modules:
  works: {group: production, cost: 0, build_time: 1h, effects: {production_rate: 10, sensor_range: 9000, storage: 100, beds: 1}}
base_types:
  hq: {cost: 1, template: [works], storage_limited: yes}
  carrier: {cost: 1, template: [works], ship: {speed: 1000}}
captures: {always: yes, cells: beds, parts: {disc: {ray: gun}}, craft: {saucer: {parts: disc, crew: prisoner}}}
resources: {iron: {name: Iron}, cosmium: {name: Cosmium}}
facility_types:
  mine: {role: mining, cost: 1000, time: 10h, storage: 400}
logistics:
  vessels: 1
  cargo_capacity: 120
  ambush_chance: 0%
  survey_attack_chance: 0%
  survey_speed: 1000
  convoy_speed: 100
  carriers:
    fuel: cosmium
    own: {price: 250000, upkeep: 12000, delivery: 3d, resale: 50%, capacity: 120, speed: 100, burns: 1}
    hired: {fee: 5000, per_ly: 4000, capacity: 120, speed: 100}
    bundle: {part: 25%, wait: 24h}
";

const HOME: Dest = Dest::Base(0);
const FAR: Dest = Dest::Base(1);
const MINE: Dest = Dest::Facility(0);

/// Bases at a and c, a mine at b, 200 cosmium at home. No ships.
fn world() -> (StrategyDef, Campaign) {
    world_of(SAMPLE)
}

fn world_of(text: &str) -> (StrategyDef, Campaign) {
    let (d, errors) = build(text);
    assert!(errors.is_empty(), "{errors:?}");
    let d = d.unwrap();
    let mut c = Campaign::new(&d, 0, 7);
    let works = |c: &mut Campaign, b: usize| {
        c.bases[b].ready_at = 0.0;
        c.bases[b].modules = vec![ModuleInst { module: 0, ready_at: 0.0, wrecked: false, slot: None, upgrade: None }];
    };
    works(&mut c, 0);
    let second = Base { system: 2, name: "Far".into(), ..c.bases[0].clone() };
    c.bases.push(second);
    c.logistics.base_goods.resize(2, Vec::new());
    c.logistics.facilities.push(Facility::new(0, 1, 0.0, None));
    c.logistics.surveyed.iter_mut().for_each(|s| *s = true);
    c.logistics.base_goods[0] = vec![("cosmium".into(), 200.0)];
    c.contacts.clear();
    (d, c)
}

fn run(c: &mut Campaign, d: &StrategyDef, hours: usize) -> Vec<Event> {
    (0..hours).flat_map(|_| c.advance(d, 1.0)).collect()
}

/// A ship of the player's, ready now.
fn ship(c: &mut Campaign, home: Dest) -> u32 {
    let id = c.logistics.next_ship;
    c.logistics.next_ship += 1;
    c.logistics.ships.push(SupplyShip { id, home, ready_at: 0.0 });
    id
}

fn goods(c: &Campaign, b: usize, g: &str) -> f32 {
    amount(&c.logistics.base_goods[b], g)
}

fn iron(d: &StrategyDef) -> usize {
    d.item("iron").unwrap()
}

#[test]
fn a_hired_ship_costs_by_the_light_year_and_brings_the_goods_by_lane() {
    let (d, mut c) = world();
    c.logistics.base_goods[0].push(("iron".into(), 50.0));
    let q = c.quote(&d, [HOME, FAR], 50.0, None).unwrap();
    assert!((q.ly - 4.0).abs() < 0.01 && (q.hours - 40.0).abs() < 0.1, "{q:?}");
    assert_eq!(q.ship, Some(Found::Hired { price: 21_000.0, no_fuel: false }));
    let money = c.money;
    c.send(&d, [HOME, FAR], iron(&d), 50, None).unwrap();
    assert_eq!(goods(&c, 0, "iron"), 0.0, "packed at once");
    run(&mut c, &d, 1);
    assert_eq!(c.money, money - 21_000.0);
    run(&mut c, &d, 38);
    assert_eq!(goods(&c, 1, "iron"), 0.0);
    run(&mut c, &d, 3);
    assert_eq!(goods(&c, 1, "iron"), 50.0);
    assert!(c.logistics.convoys.is_empty(), "a hired ship does not come back");
    assert_eq!((c.logistics.stats.trips_hired, c.logistics.stats.trips_own), (1, 0));
    assert_eq!(goods(&c, 0, "cosmium"), 200.0, "its fuel is its own affair");
}

#[test]
fn an_own_ship_burns_fuel_costs_no_money_and_flies_back() {
    let (d, mut c) = world();
    let id = ship(&mut c, HOME);
    c.logistics.base_goods[0].push(("iron".into(), 300.0));
    let money = c.money;
    c.send(&d, [HOME, FAR], iron(&d), 200, Some(Means::Own)).unwrap();
    run(&mut c, &d, 1);
    assert_eq!(c.money, money);
    assert_eq!(goods(&c, 0, "cosmium"), 196.0, "a unit a light year");
    assert_eq!(c.ship_state(id), Some(ShipState::Carrying(FAR)));
    // The rest is more than it holds: it waits for the same ship, which has to come back.
    assert_eq!(c.logistics.orders[0].amount, 80.0);
    assert_eq!(c.held(&d, 0), Some(Hold::NoShip));
    run(&mut c, &d, 41);
    assert_eq!(goods(&c, 1, "iron"), 120.0);
    assert_eq!(c.ship_state(id), Some(ShipState::Empty(HOME)));
    run(&mut c, &d, 85);
    assert_eq!(goods(&c, 1, "iron"), 200.0);
    assert_eq!(c.logistics.stats.fuel, 8.0, "the way back without cargo burns none");
    run(&mut c, &d, 45);
    assert_eq!(c.ship_state(id), Some(ShipState::Idle));
}

#[test]
fn within_a_system_goods_are_there_at_once_and_free() {
    let (d, mut c) = world();
    c.bases[1].system = 1;
    c.logistics.facilities[0].store = vec![("iron".into(), 30.0)];
    let money = c.money;
    assert_eq!(c.quote(&d, [MINE, FAR], 30.0, None).unwrap().ship, None);
    c.send(&d, [MINE, FAR], iron(&d), 30, None).unwrap();
    assert_eq!((goods(&c, 1, "iron"), c.money, c.logistics.orders.len()), (30.0, money, 0));
}

#[test]
fn the_ship_that_delivers_soonest_goes_and_a_hired_one_if_that_is_sooner() {
    let (d, mut c) = world();
    c.logistics.base_goods[0].push(("iron".into(), 50.0));
    c.logistics.base_goods[1].push(("cosmium".into(), 50.0));
    let far = ship(&mut c, FAR);
    let kind = |c: &Campaign, by| c.quote(&d, [HOME, FAR], 50.0, by).unwrap().ship;
    assert!(matches!(kind(&c, None), Some(Found::Hired { .. })), "ours would first have to come");
    assert_eq!(kind(&c, Some(Means::Own)), Some(Found::Own { id: far, empty: 4000.0 }));
    let near = ship(&mut c, HOME);
    assert_eq!(kind(&c, None), Some(Found::Own { id: near, empty: 0.0 }));
    // One that has to be fetched flies there empty, then loads.
    c.logistics.ships.retain(|s| s.id == far);
    c.send(&d, [HOME, FAR], iron(&d), 50, Some(Means::Own)).unwrap();
    run(&mut c, &d, 1);
    assert_eq!(c.ship_state(far), Some(ShipState::Empty(HOME)));
    assert_eq!(goods(&c, 0, "cosmium"), 200.0, "fuel is taken when it loads");
    run(&mut c, &d, 85);
    assert_eq!((goods(&c, 1, "iron"), goods(&c, 0, "cosmium")), (50.0, 196.0));
    assert_eq!(c.ship_state(far), Some(ShipState::Idle), "it is at home there");
}

#[test]
fn without_fuel_a_hired_ship_goes_and_the_quote_says_so() {
    let (d, mut c) = world();
    ship(&mut c, HOME);
    c.logistics.base_goods[0] = vec![("iron".into(), 50.0)];
    let ship_of = |c: &Campaign, by| c.quote(&d, [HOME, FAR], 50.0, by).map(|q| q.ship);
    assert_eq!(ship_of(&c, None), Ok(Some(Found::Hired { price: 21_000.0, no_fuel: true })));
    assert!(ship_of(&c, Some(Means::Own)).unwrap_err().contains("fuel"));
    // The goal's store will do, too.
    c.logistics.base_goods[1] = vec![("cosmium".into(), 4.0)];
    assert!(matches!(ship_of(&c, None), Ok(Some(Found::Own { .. }))));
    c.send(&d, [HOME, FAR], iron(&d), 50, None).unwrap();
    run(&mut c, &d, 1);
    assert_eq!(goods(&c, 1, "cosmium"), 0.0);
}

#[test]
fn a_job_is_supplied_from_ones_own_stores_and_mines_unasked() {
    let (d, mut c) = world();
    c.logistics.base_goods[1].push(("iron".into(), 25.0));
    c.logistics.facilities[0].store = vec![("iron".into(), 60.0)];
    c.manufacture(&d, 0, crate::campaign::Product::Hull(0), 2).unwrap();
    run(&mut c, &d, 1);
    // Two rockets take 80, and the mine is nearer than the other base. An eighth of its store goes
    // at once; the rest it still has to dig.
    assert_eq!(c.logistics.convoys[0].cargo, [("iron".to_string(), 50.0)]);
    assert_eq!(c.logistics.orders.len(), 1, "{:?}", c.logistics.orders);
    let o = &c.logistics.orders[0];
    assert_eq!((o.source, o.to, o.amount), (MINE, HOME, 30.0));
    run(&mut c, &d, 24 * 6);
    let made = c.craft.iter().filter(|x| x.base == 0).count();
    assert!(made >= 2 || c.deliveries.len() + made >= 2 || c.bases[0].jobs.is_empty(), "{:?}", c.bases[0].jobs);
    assert_eq!(goods(&c, 1, "iron"), 25.0, "not needed");
}

#[test]
fn the_goods_a_base_needs_itself_are_not_taken() {
    let (d, mut c) = world();
    c.logistics.facilities.clear();
    c.logistics.base_goods[1] = vec![("iron".into(), 100.0)];
    // (Far has a job of its own, for which it keeps 40.)
    c.manufacture(&d, 1, crate::campaign::Product::Hull(0), 1).unwrap();
    c.manufacture(&d, 0, crate::campaign::Product::Hull(0), 2).unwrap();
    super::super::sources::order_parts(&mut c, &d, d.logistics.as_ref().unwrap());
    let o = &c.logistics.orders[0];
    assert_eq!((o.source, o.amount, o.packed), (FAR, 60.0, true), "reserved as it is ordered");
    assert_eq!(goods(&c, 1, "iron"), 40.0);
}

#[test]
fn small_automatic_orders_wait_a_day_for_company_and_large_ones_go() {
    let (d, mut c) = world();
    let order = |c: &mut Campaign, n: f32| {
        c.logistics.orders.push(Order { packed: true, since: c.hours, ..Order::new("iron", n, FAR, HOME) });
    };
    order(&mut c, 10.0);
    run(&mut c, &d, 5);
    assert!(matches!(c.held(&d, 0), Some(Hold::Company(h)) if (18.0..=20.0).contains(&h)), "{:?}", c.held(&d, 0));
    order(&mut c, 10.0);
    run(&mut c, &d, 20);
    assert_eq!(
        (c.logistics.stats.trips_hired, c.logistics.orders.len()),
        (1, 0),
        "both went when the first had waited"
    );
    assert_eq!(c.logistics.convoys[0].cargo, [("iron".to_string(), 20.0)]);
    order(&mut c, 30.0);
    run(&mut c, &d, 1);
    assert_eq!(c.logistics.stats.trips_hired, 2, "a quarter of a load does not wait");
}

#[test]
fn the_switch_keeps_automatic_orders_from_hiring_but_not_the_player() {
    let (d, mut c) = world();
    c.set_own_ships_only(&d, true).unwrap();
    c.logistics.base_goods[0].push(("iron".into(), 50.0));
    c.logistics.orders.push(Order { packed: true, ..Order::new("iron", 60.0, FAR, HOME) });
    run(&mut c, &d, 30);
    assert_eq!(c.held(&d, 0), Some(Hold::NoShip));
    c.send(&d, [HOME, FAR], iron(&d), 50, None).unwrap();
    run(&mut c, &d, 1);
    assert_eq!((c.logistics.stats.trips_hired, c.logistics.orders.len()), (1, 1));
}

#[test]
fn a_transfer_waits_for_the_money_a_ship_costs() {
    let (d, mut c) = world();
    c.logistics.base_goods[0].push(("iron".into(), 50.0));
    c.money = 100.0;
    c.send(&d, [HOME, FAR], iron(&d), 50, None).unwrap();
    run(&mut c, &d, 3);
    assert_eq!(c.held(&d, 0), Some(Hold::NoMoney(21_000.0)));
    assert!(c.why_held(&Hold::NoMoney(21_000.0)).contains("21000"));
    c.money = 50_000.0;
    run(&mut c, &d, 1);
    assert!(c.logistics.orders.is_empty());
}

#[test]
fn what_no_ship_has_loaded_can_be_cancelled_and_goes_back() {
    let (d, mut c) = world();
    let gun = d.item("gun").unwrap();
    c.add_stock(0, gun, 2);
    c.money = 0.0;
    c.send(&d, [HOME, FAR], gun, 2, None).unwrap();
    assert_eq!(c.stock_at(0, gun), 0);
    // (The room they left is kept for them.)
    assert_eq!(c.room(&d, 0), Some(80.0));
    c.cancel_order(&d, 0).unwrap();
    assert_eq!(c.stock_at(0, gun), 2);
    assert!(c.cancel_order(&d, 0).is_err());
    // One given by a job is not given again to the same place.
    c.logistics.base_goods[1] = vec![("iron".into(), 100.0)];
    c.logistics.facilities.clear();
    c.manufacture(&d, 0, crate::campaign::Product::Hull(0), 1).unwrap();
    run(&mut c, &d, 1);
    assert_eq!(c.logistics.orders.len(), 1);
    c.cancel_order(&d, 0).unwrap();
    run(&mut c, &d, 1);
    assert!(c.logistics.orders.is_empty());
    assert_eq!(goods(&c, 1, "iron"), 100.0);
}

#[test]
fn what_finds_no_room_waits_aboard() {
    let (d, mut c) = world();
    let gun = d.item("gun").unwrap();
    let id = ship(&mut c, HOME);
    c.add_stock(0, gun, 3);
    c.send(&d, [HOME, FAR], gun, 3, None).unwrap();
    run(&mut c, &d, 1);
    // The store fills up meanwhile (100 in all): room for one.
    c.add_stock(1, gun, 9);
    let events = run(&mut c, &d, 45);
    assert_eq!(c.stock_at(1, gun), 10);
    let told = |e: &&Event| matches!(e, Event::Notice(t, _) if t.contains("no room"));
    assert_eq!(events.iter().filter(told).count(), 1);
    assert_eq!(c.logistics.convoys[0].cargo, [("gun".to_string(), 2.0)]);
    c.take_stock(1, gun, 10);
    let events = run(&mut c, &d, 30);
    assert_eq!(c.stock_at(1, gun), 2);
    assert_eq!(events.iter().filter(told).count(), 0, "it says so once");
    assert_eq!(c.ship_state(id), Some(ShipState::Empty(HOME)));
}

#[test]
fn a_transfer_that_has_no_room_or_no_way_is_refused() {
    let (d, mut c) = world();
    let (gun, man) = (d.item("gun").unwrap(), d.item("prisoner").unwrap());
    c.add_stock(0, gun, 5);
    c.add_stock(0, man, 2);
    c.add_stock(1, gun, 8);
    let why = |way: [Dest; 2], i: usize, n: u32| c.clone().send(&d, way, i, n, None).unwrap_err();
    assert!(why([HOME, FAR], gun, 3).contains("no room"));
    assert!(why([HOME, FAR], gun, 9).contains("no room"));
    assert!(why([HOME, MINE], gun, 1).contains("only raw materials"));
    assert!(why([HOME, HOME], gun, 1).contains("another place"));
    assert!(why([HOME, MINE], iron(&d), 1).contains("not that many"));
    assert!(why([HOME, MINE], iron(&d), 500).contains("room"));
    // Prisoners: a cell each, those on their way counted.
    assert!(why([HOME, FAR], man, 2).contains("cell"));
    c.send(&d, [HOME, FAR], man, 1, None).unwrap();
    assert!(c.send(&d, [HOME, FAR], man, 1, None).unwrap_err().contains("cell"));
    // No lane on the chart.
    let (d, mut c) = world_of(&SAMPLE.replace("travel: lanes\n", "travel: lanes\n    uncharted: yes\n"));
    c.bases[1].system = 3;
    let why = c.quote(&d, [HOME, FAR], 1.0, None).unwrap_err();
    assert!(why.contains("lane"), "{why}");
}

#[test]
fn nothing_leaves_a_place_under_attack() {
    let (d, mut c) = world();
    c.logistics.base_goods[0].push(("iron".into(), 50.0));
    c.send(&d, [HOME, FAR], iron(&d), 50, None).unwrap();
    let raider = Contact {
        id: 77,
        raid: 0,
        pos: c.base_pos(0),
        dest: [0.0, 0.0],
        target_base: Some(0),
        detected: true,
        route: Vec::new(),
        plan: None,
        piece: None,
        leaves_at: None,
    };
    c.contacts.push(raider);
    let l = d.logistics.as_ref().unwrap();
    dispatch(&mut c, &d, l, l.carriers.as_ref().unwrap(), &mut Vec::new());
    assert_eq!((c.logistics.orders.len(), c.held(&d, 0)), (1, Some(Hold::Attacked)));
    c.contacts.clear();
    dispatch(&mut c, &d, l, l.carriers.as_ref().unwrap(), &mut Vec::new());
    assert!(c.logistics.orders.is_empty());
}

#[test]
fn goods_for_a_lost_base_go_to_the_nearest_one() {
    let (d, mut c) = world();
    c.bases.push(Base { system: 1, name: "Middle".into(), ..c.bases[0].clone() });
    c.logistics.base_goods.push(Vec::new());
    let id = ship(&mut c, FAR);
    c.logistics.base_goods[0].push(("iron".into(), 50.0));
    c.send(&d, [HOME, FAR], iron(&d), 50, Some(Means::Hired)).unwrap();
    run(&mut c, &d, 25);
    c.forget_base(1, None);
    assert_eq!(c.bases[1].name, "Middle");
    assert_eq!(c.logistics.ships.iter().find(|s| s.id == id).unwrap().home, Dest::Base(1), "its ship moves there");
    run(&mut c, &d, 30);
    assert_eq!(goods(&c, 1, "iron"), 50.0);
    assert_eq!(c.ship_state(id), Some(ShipState::Idle));
}

#[test]
fn an_automatic_order_whose_origin_is_lost_finds_another() {
    let (d, mut c) = world();
    c.logistics.base_goods[1] = vec![("iron".into(), 100.0)];
    c.manufacture(&d, 0, crate::campaign::Product::Hull(0), 1).unwrap();
    // (The mine has to dig first: its order is not packed.)
    super::super::sources::order_parts(&mut c, &d, d.logistics.as_ref().unwrap());
    assert_eq!((c.logistics.orders[0].source, c.logistics.orders[0].packed), (MINE, false));
    c.remove_facility(0);
    assert!(c.logistics.orders.is_empty());
    super::super::sources::order_parts(&mut c, &d, d.logistics.as_ref().unwrap());
    assert_eq!(c.logistics.orders[0].source, FAR);
}

#[test]
fn goods_for_a_capital_ship_that_has_sailed_wait_a_day_and_go_to_the_nearest_base() {
    let (d, mut c) = world();
    let kind = d.base_types.iter().position(|b| b.id == "carrier").unwrap();
    c.deliver_ship(&d, kind);
    let s = c.bases.iter().position(|b| b.ship.is_some()).unwrap();
    let x = c.bases[s].ship.as_mut().unwrap();
    x.pos = [4000.0, 0.0];
    c.bases[s].system = 2;
    c.bases[s].ready_at = 0.0;
    c.logistics.base_goods[0].push(("iron".into(), 50.0));
    c.send(&d, [HOME, Dest::Base(s)], iron(&d), 50, Some(Means::Hired)).unwrap();
    run(&mut c, &d, 5);
    c.bases[s].ship.as_mut().unwrap().pos = [0.0, 0.0];
    c.bases[s].system = 0;
    run(&mut c, &d, 40);
    assert!(c.logistics.convoys[0].waits.is_some(), "{:?}", c.logistics.convoys);
    assert_eq!(goods(&c, 1, "iron"), 0.0);
    run(&mut c, &d, 24);
    assert_eq!(goods(&c, 1, "iron"), 50.0, "Far lies in the same system");
}

#[test]
fn an_own_ship_lost_in_an_ambush_is_gone_and_hired_ones_take_over() {
    let (d, mut c) = world_of(&SAMPLE.replace("ambush_chance: 0%", "ambush_chance: 100%\n  ambush_loss: 100%"));
    ship(&mut c, HOME);
    c.logistics.base_goods[0].push(("iron".into(), 100.0));
    c.send(&d, [HOME, FAR], iron(&d), 50, None).unwrap();
    run(&mut c, &d, 1);
    run(&mut c, &d, 24 * 5);
    assert_eq!((c.logistics.stats.ambushes, c.logistics.stats.vessels_lost), (1, 1), "it is one ship");
    assert!(c.logistics.ships.is_empty(), "{:?} {:?}", c.logistics.convoys, c.logistics.stats);
    assert_eq!(goods(&c, 1, "iron"), 0.0, "with its cargo");
    assert!(matches!(c.quote(&d, [HOME, FAR], 50.0, None).unwrap().ship, Some(Found::Hired { .. })));
}

#[test]
fn a_supply_ship_is_bought_kept_and_sold() {
    let (d, mut c) = world();
    let money = c.money;
    c.buy_supply_ship(&d, MINE).unwrap();
    assert_eq!((c.money, c.logistics.ships[0].home), (money - 250_000.0, MINE));
    assert_eq!(c.haulage_upkeep(&d), 12_000.0);
    assert!(matches!(c.ship_state(0), Some(ShipState::Building(h)) if h == 72.0));
    assert!(c.sell_supply_ship(&d, 0).is_err(), "not delivered yet");
    run(&mut c, &d, 73);
    let money = c.money;
    c.sell_supply_ship(&d, 0).unwrap();
    assert_eq!(c.money, money + 125_000.0);
    assert!(c.buy_supply_ship(&d, Dest::Facility(9)).is_err());
    c.money = 1.0;
    assert!(c.buy_supply_ship(&d, HOME).is_err());
}

#[test]
fn ships_orders_and_what_is_under_way_survive_a_save() {
    let (d, mut c) = world();
    ship(&mut c, HOME);
    let gun = d.item("gun").unwrap();
    c.add_stock(0, gun, 4);
    c.send(&d, [HOME, FAR], gun, 2, None).unwrap();
    run(&mut c, &d, 1);
    c.send(&d, [HOME, FAR], gun, 2, Some(Means::Own)).unwrap();
    c.set_own_ships_only(&d, true).unwrap();
    let until = c.hours + 100.0;
    c.logistics.barred.push(Barred { goods: "iron".into(), source: FAR, to: MINE, until });
    c.logistics.imports.push(super::super::supplies::Import { to: MINE, goods: "iron".into(), amount: 3.0, at: until });
    c.logistics.convoys[0].waits = Some(12.5);
    let text = save::write(&c, &d, "x", &[]);
    let back = save::read(&text, &d, &[]).unwrap();
    assert_eq!(back.logistics.orders, c.logistics.orders);
    assert_eq!(back.logistics.convoys, c.logistics.convoys);
    assert_eq!((&back.logistics.ships, back.logistics.next_ship), (&c.logistics.ships, c.logistics.next_ship));
    assert_eq!((&back.logistics.barred, back.logistics.own_ships_only), (&c.logistics.barred, true));
    assert_eq!((&back.logistics.imports, &back.logistics.stats), (&c.logistics.imports, &c.logistics.stats));
}

#[test]
fn a_campaign_without_carriers_keeps_its_free_convoys() {
    let start = SAMPLE.find("  carriers:\n").unwrap();
    let (d, mut c) = world_of(&SAMPLE[..start]);
    c.logistics.facilities[0].store = vec![("iron".into(), 60.0)];
    c.logistics.orders.push(Order::new("iron", 50.0, HOME, MINE));
    let money = c.money;
    run(&mut c, &d, 1);
    assert_eq!((c.logistics.convoys.len(), c.money), (1, money));
    assert_eq!(c.logistics.convoys[0].carrier, None);
    assert!(c.quote(&d, [HOME, FAR], 1.0, None).is_err());
    let text = save::write(&c, &d, "x", &[]);
    assert!(!text.contains("own_ships_only") && !text.contains("packed"), "its saves are as they were");
    run(&mut c, &d, 22);
    assert_eq!(goods(&c, 0, "iron"), 50.0);
}

/// The default campaign's own data: a workshop's parts come from its own store elsewhere if that
/// is sooner than the companies, and from the companies if not.
#[test]
fn the_default_campaign_weighs_its_own_stores_against_the_companies() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        ..Default::default()
    })
    .unwrap();
    let d = content.rules.strategy.as_ref().unwrap();
    let mut c = Campaign::new(d, 0, 4);
    c.money = 5.0e6;
    assert!(!c.own_wins(d, 0, "ray_emitter"), "nothing of its own");
    // A second base at the first's own star has some.
    c.bases.push(Base { name: "Next door".into(), ..c.bases[0].clone() });
    c.bases[1].stock.clear();
    c.logistics.base_goods.push(vec![("ray_emitter".into(), 4.0)]);
    assert!(c.own_wins(d, 0, "ray_emitter"), "at once and free");
    // Far away: a hired ship costs more than two emitters do.
    let far = (0..c.systems.len()).max_by(|&a, &b| {
        let way = |s: usize| super::super::distance(c.systems[s].pos, c.base_pos(0));
        way(a).total_cmp(&way(b))
    });
    c.bases[1].system = far.unwrap();
    assert!(!c.own_wins(d, 0, "ray_emitter"));
}

/// Two rockets built from the ore up in the default campaign, with own mines a lane or two away
/// and a center at the base's own star: with free convoys, with hired ships, with own ships, and
/// with own ships only. All get there, in a few full trips instead of one for every order.
#[test]
fn a_whole_supply_chain_works_with_every_kind_of_ship() {
    let content = crate::content::Content::load(&crate::content::ContentConfig {
        pack_dirs: crate::content::checkout_dirs(),
        no_original: true,
        ..Default::default()
    })
    .unwrap();
    let mut full = content.rules.strategy.unwrap();
    // (Nothing can be bought: it all has to come from the player's own places.)
    full.logistics.as_mut().unwrap().trade.supply_jobs = false;
    let mut open = full.clone();
    open.logistics.as_mut().unwrap().trade.supply_jobs = true;
    let mut eager = open.clone();
    eager.logistics.as_mut().unwrap().carriers.as_mut().unwrap().prefer_own = 0.0;
    let mut free = full.clone();
    free.logistics.as_mut().unwrap().carriers = None;
    let play = |d: &StrategyDef, ships: bool, own_only: bool, seed: u64| {
        let l = d.logistics.as_ref().unwrap();
        let mut c = Campaign::new(d, 0, seed);
        c.money = 20.0e6;
        c.logistics.surveyed.iter_mut().for_each(|s| *s = true);
        for m in ["workshop", "workshop"] {
            let module = d.module(m).unwrap();
            c.bases[0].modules.push(ModuleInst { module, ready_at: 0.0, wrecked: false, slot: None, upgrade: None });
        }
        let kind = |id: &str| l.facility_types.iter().position(|t| t.id == id).unwrap();
        let at = |id: &str| c.systems.iter().position(|s| s.id == id).unwrap();
        let places = [
            (kind("manufacturing_center"), c.bases[0].system),
            (kind("mining_facility"), at("ajax")),
            (kind("mining_facility"), at("tycho_drift")),
        ];
        // (The way there is on the chart.)
        (0..c.systems.len()).for_each(|s| _ = c.chart(d, s));
        let first = c.logistics.facilities.len();
        for (t, s) in places {
            c.logistics.facilities.push(Facility::new(t, s, 0.0, None));
        }
        if ships {
            for f in first..first + 3 {
                ship(&mut c, Dest::Facility(f));
            }
        }
        c.logistics.own_ships_only = own_only;
        c.logistics.base_goods[0].push(("cosmium".into(), 40.0));
        c.logistics.base_goods[0].push(("dilithium".into(), 60.0));
        c.logistics.facilities[first].store = vec![("dilithium".into(), 60.0)];
        let comet = d.hulls.iter().position(|h| h.id == "comet").unwrap();
        c.manufacture(d, 0, crate::campaign::Product::Hull(comet), 2).unwrap();
        let mut done = [0; 2];
        for day in 1..=90 {
            for e in run(&mut c, d, 24) {
                if let Event::Convoy { convoy } = e {
                    c.convoy_result(d, convoy, None);
                }
            }
            for (n, at) in done.iter_mut().enumerate() {
                if *at == 0 && c.logistics.stats.finished > n as u32 {
                    *at = day;
                }
            }
        }
        (done, c.logistics.stats)
    };
    let soon = |done: [i32; 2]| (1..=60).contains(&done[0]) && (1..=60).contains(&done[1]);
    let (done, t) = play(&free, false, false, 1);
    assert!(soon(done) && t.trips_own + t.trips_hired == 0, "free convoys: {done:?} {t:?}");
    let (done, t) = play(&full, false, false, 1);
    assert!(soon(done) && t.trips_own == 0 && t.trips_hired > 0 && t.hire > 0.0, "hired: {done:?} {t:?}");
    assert!(t.trips_hired <= 8, "bundled: {t:?}");
    let (done, t) = play(&full, true, false, 1);
    assert!(soon(done) && t.trips_own > 0 && t.fuel > 0.0, "own ships: {done:?} {t:?}");
    let (done, t) = play(&full, true, true, 1);
    assert!(soon(done) && t.trips_own > 0 && t.hire == 0.0, "own ships only: {done:?} {t:?}");
    // With the companies selling too, the head start (`prefer_own`) keeps the own mines busy.
    let (done, t) = play(&open, true, false, 1);
    let (_, without) = play(&eager, true, false, 1);
    println!("BUY {done:?} {t:?} / without the start {without:?}");
    assert!(soon(done) && t.trips_own > without.trips_own, "{done:?} {t:?}, without the start {without:?}");
}
