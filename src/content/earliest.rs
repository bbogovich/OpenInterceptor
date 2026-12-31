//! # The earliest day a thing can be had
//!
//! How soon could a player who does nothing else have a heat ray? This module adds up the work of
//! every topic on the way there and divides it by what the first base's laboratories do in an
//! hour, as the campaign starts. That is a **lower bound with one base as it is**: finds that have
//! to be made first, money and the time to build are not counted, and more laboratories are
//! faster. The editor says so beside the number, and the content check only uses it for warnings.

use super::strategy::{ResearchModel, StrategyDef};
use crate::script::campaign::{id as query, QUERIES};
use crate::script::{Context, Expr, Op, Type, Value};
use std::collections::BTreeSet;

/// What has to happen before a thing can be had.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Way {
    /// The topics to finish, as indices, without those known at the start.
    pub topics: BTreeSet<usize>,
    /// Not before this day, whatever is known.
    pub day: f32,
}

impl Way {
    /// Both ways, one after the other or at once.
    pub fn and(mut self, other: Way) -> Way {
        self.topics.extend(other.topics);
        self.day = self.day.max(other.day);
        self
    }
}

/// The campaign as it begins, as far as a research rate can ask about it. Everything it does not
/// know is 0 or false.
struct Beginning<'a>(&'a StrategyDef);

impl Context for Beginning<'_> {
    fn query(&self, id: u16, args: &[f32]) -> Value {
        let def = self.0;
        let name = || args.first().and_then(|i| def.names.get(*i as usize)).map_or("", String::as_str);
        let Some(base) = def.start.bases.first() else { return none(id) };
        match id {
            query::MODULE_COUNT => {
                let template = def.base_type(&base.base_type).map_or(&[][..], |t| &def.base_types[t].template);
                // (A template may name a group: any module of it.)
                let is = |m: &&String| {
                    *m == name()
                        || def.module(name()).is_some_and(|k| def.modules[k].group == **m && def.module(m).is_none())
                };
                Value::Num(base.modules.iter().chain(template).filter(is).count() as f32)
            }
            query::BASES => Value::Num(def.start.bases.len() as f32),
            query::PILOTS => Value::Num(def.start.pilots as f32),
            query::RESEARCH => Value::Bool(def.start.research.iter().any(|t| t == name())),
            _ => none(id),
        }
    }
}

/// Nothing, in the type query `id` answers with.
fn none(id: u16) -> Value {
    match QUERIES.get(id as usize).map(|q| q.result) {
        Some(Type::Bool) => Value::Bool(false),
        _ => Value::Num(0.0),
    }
}

impl StrategyDef {
    /// Work units an hour in the first base as the campaign begins; `None` if there is none.
    fn first_rate(&self) -> Option<f32> {
        let ResearchModel { rate, .. } = &self.research_model;
        Some(rate.eval(&Beginning(self)).num()).filter(|r| *r > 0.0)
    }

    /// The first day on which `way` can be behind the player; `None` where nothing can be said
    /// because the first base does no research.
    pub fn earliest(&self, way: &Way) -> Option<f32> {
        if way.topics.is_empty() {
            return Some(way.day);
        }
        let work: f32 = way.topics.iter().map(|&t| self.research[t].size).sum();
        Some((work / self.first_rate()? / 24.0).max(way.day))
    }

    /// What is on the way to topic `t`.
    pub fn way_to_topic(&self, t: usize) -> Way {
        self.topic_way(t, &mut Vec::new())
    }

    /// What is on the way to item `i`. (Nothing for one that is in store at the start.)
    pub fn way_to_item(&self, i: usize) -> Way {
        let item = &self.items[i];
        if self.start.stock.iter().any(|(id, n)| *id == item.id && *n > 0) {
            return Way::default();
        }
        let topic = self.unlocked_by(&format!("items.{}", item.id)).map(|t| self.way_to_topic(t));
        let asked = item.requires.as_ref().map(|e| self.way_to(e));
        topic.unwrap_or_default().and(asked.unwrap_or_default())
    }

    /// What is on the way to condition `e`.
    pub fn way_to(&self, e: &Expr) -> Way {
        self.expr_way(e, &mut Vec::new())
    }

    /// `open`: the topics being followed, so that a circle ends.
    fn topic_way(&self, t: usize, open: &mut Vec<usize>) -> Way {
        if open.contains(&t) || self.start.research.contains(&self.research[t].id) {
            return Way::default();
        }
        open.push(t);
        let mut way = self.research[t].requires.as_ref().map(|e| self.expr_way(e, open)).unwrap_or_default();
        open.pop();
        way.topics.insert(t);
        way
    }

    fn expr_way(&self, e: &Expr, open: &mut Vec<usize>) -> Way {
        match e {
            Expr::Query(query::RESEARCH, args) => match args.first() {
                Some(Expr::Num(n)) => self
                    .names
                    .get(*n as usize)
                    .and_then(|name| self.topic(name))
                    .map_or(Way::default(), |t| self.topic_way(t, open)),
                _ => Way::default(),
            },
            Expr::Binary(Op::And, a, b) => self.expr_way(a, open).and(self.expr_way(b, open)),
            Expr::Binary(Op::Or, a, b) => {
                let (a, b) = (self.expr_way(a, open), self.expr_way(b, open));
                // (The quicker one: a lower bound must not promise too late a day.)
                if self.earliest(&b).unwrap_or(b.day) < self.earliest(&a).unwrap_or(a.day) {
                    b
                } else {
                    a
                }
            }
            Expr::Binary(op @ (Op::Ge | Op::Gt), a, b) => {
                let Expr::Num(n) = **b else { return Way::default() };
                let more = if *op == Op::Gt { 1.0 } else { 0.0 };
                match **a {
                    Expr::Query(query::DAY, _) => Way { day: n + more, ..Way::default() },
                    Expr::Query(query::MONTH, _) => Way { day: (n + more) * 30.0, ..Way::default() },
                    _ => Way::default(),
                }
            }
            _ => Way::default(),
        }
    }
}
