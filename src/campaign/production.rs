//! # Production: the queues, and how their jobs share the workers
//!
//! Each base has a queue of jobs. The work done in an hour comes from the base's workshops
//! (`production_rate`) or, with `manufacture:`, from the technicians of all the outposts, one
//! pool for every base's queue. Without `production_priorities:` the first job takes all of it
//! and passes on what it does not need; with them each job asks for a share.
//!
//! A unit is made for money (`cost`), or from **parts** (`components:`, with logistics) and
//! the money for the work on them (`labour`). It is paid for, and its parts used, as it starts.

use super::{needs_parts, parts_of, Campaign, Delivery, Product, QUEUED};
use crate::content::strategy::{Priorities, StrategyDef};

impl Campaign {
    /// Works the production queues for `dt` hours.
    pub(super) fn run_production(&mut self, def: &StrategyDef, dt: f64) {
        let mut pool = def.manufacture.as_ref().map(|m| self.technicians(m) * dt as f32);
        let shares = self.job_shares(def);
        for b in 0..self.bases.len() {
            let mut work = match pool {
                Some(p) => p,
                None => self.effect(def, b, "production_rate") * dt as f32,
            };
            if def.priorities.is_some() {
                // `gone`: jobs finished on the way, which move the later ones up.
                let mut gone = 0;
                for (j, share) in shares[b].iter().enumerate() {
                    let (_, done) = self.work_job(def, b, j - gone, work * share);
                    gone += done as usize;
                }
                continue; // the pool is shared out already, across the bases
            }
            while work > 0.0 && !self.bases[b].jobs.is_empty() {
                let (left, done) = self.work_job(def, b, 0, work);
                work = left;
                if !done {
                    break;
                }
            }
            // What the base left over goes on to the next (the technician pool).
            if let Some(p) = pool.as_mut() {
                *p = work;
            }
        }
    }

    /// The share of the workers each job has, by base and job: of its own base's, or with
    /// `manufacture:` of the outposts' (one queue then, base after base). A job that cannot go
    /// on (no money, no parts, no room) has none.
    pub fn job_shares(&self, def: &StrategyDef) -> Vec<Vec<f32>> {
        let mut out: Vec<Vec<f32>> = self.bases.iter().map(|b| vec![0.0; b.jobs.len()]).collect();
        let able = |b: usize| (0..self.bases[b].jobs.len()).filter(move |&j| self.job_wait(def, b, j).is_none());
        let queues: Vec<Vec<(usize, usize)>> = match def.manufacture {
            Some(_) => vec![(0..self.bases.len()).flat_map(|b| able(b).map(move |j| (b, j))).collect()],
            None => (0..self.bases.len()).map(|b| able(b).map(|j| (b, j)).collect()).collect(),
        };
        for queue in queues {
            let asked: Vec<usize> = queue.iter().map(|&(b, j)| self.bases[b].jobs[j].priority).collect();
            let given = match &def.priorities {
                Some(p) => shares_of(p, &asked),
                None => (0..queue.len()).map(|i| if i == 0 { 1.0 } else { 0.0 }).collect(),
            };
            for ((b, j), share) in queue.into_iter().zip(given) {
                out[b][j] = share;
            }
        }
        out
    }

    /// Moves job `j` of base `b` to the next priority level, and from the last to the first.
    pub fn next_priority(&mut self, def: &StrategyDef, b: usize, j: usize) -> Result<(), String> {
        let rules = def.priorities.as_ref().ok_or("this campaign has no priorities")?;
        let job = self.bases.get_mut(b).and_then(|b| b.jobs.get_mut(j)).ok_or("no such job")?;
        job.priority = (job.priority + 1) % rules.levels.len();
        Ok(())
    }

    /// Whether a job's unit is under way, or could be started now. Each unit is paid for as it
    /// starts; one made from parts is started by the supply chain (`logistics::step`).
    fn job_can_go_on(&self, def: &StrategyDef, b: usize, j: usize) -> bool {
        let job = &self.bases[b].jobs[j];
        job.started || (!needs_parts(def, job.product) && self.job_wait(def, b, j).is_none())
    }

    /// What keeps job `j` of base `b` from starting its next unit: no workshop, parts not in, no room in
    /// the store for the finished item (R-STR-014), or too little money. `None`: nothing.
    pub fn job_wait(&self, def: &StrategyDef, b: usize, j: usize) -> Option<JobWait> {
        let job = self.bases.get(b)?.jobs.get(j)?;
        if job.started {
            return None;
        }
        if self.work_rate(def, b) <= 0.0 {
            return Some(JobWait::Workshop);
        }
        let missing: Vec<(String, f32)> = parts_of(def, job.product)
            .iter()
            .map(|(g, n)| (g.clone(), n - self.goods_at(def, b, g)))
            .filter(|(_, short)| *short > 1e-3)
            .collect();
        if !missing.is_empty() {
            return Some(JobWait::Parts(missing));
        }
        if let (Product::Item(i), Some(room)) = (job.product, self.room(def, b)) {
            if def.items[i].size > room + 1e-3 {
                return Some(JobWait::Room);
            }
        }
        // (What costs nothing is made even by a campaign in debt.)
        let paid = def.manufacture.as_ref().is_some_and(|m| m.pay_order);
        let cost = if paid { 0.0 } else { unit_cost(self, def, job.product) };
        (cost > 0.0 && self.money < cost).then_some(JobWait::Money)
    }

    /// The work base `b` does in an hour: its workshops', or with `manufacture:` that of the
    /// outposts' technicians.
    pub fn work_rate(&self, def: &StrategyDef, b: usize) -> f32 {
        match &def.manufacture {
            Some(m) => self.technicians(m),
            None if b < self.bases.len() => self.effect(def, b, "production_rate"),
            None => 0.0,
        }
    }

    /// Puts `work` into job `j` of base `b`, unit after unit. Returns the work it had no use
    /// for, and whether the job is finished (and gone from the queue).
    fn work_job(&mut self, def: &StrategyDef, b: usize, j: usize, mut work: f32) -> (f32, bool) {
        while work > 0.0 {
            if !self.job_can_go_on(def, b, j) {
                break;
            }
            // (An order paid when it was placed costs nothing more.)
            let paid = def.manufacture.as_ref().is_some_and(|m| m.pay_order);
            let cost = if paid { 0.0 } else { unit_cost(self, def, self.bases[b].jobs[j].product) };
            let job = &mut self.bases[b].jobs[j];
            if !job.started {
                job.started = true;
                self.money -= cost;
            }
            let used = work.min(job.left);
            job.left -= used;
            work -= used;
            if job.left > 0.0 {
                break;
            }
            let product = job.product;
            job.count -= 1;
            self.logistics.stats.finished += 1;
            job.started = false;
            job.left = match product {
                Product::Item(i) => def.items[i].prod_time,
                Product::Hull(h) => def.hulls[h].prod_time,
                Product::Pilot(_) | Product::Craft(_) => 0.0, // never a job
            };
            let done = job.count == 0;
            if done {
                self.bases[b].jobs.remove(j);
            }
            // With shipments the output is carried from an outpost (RQ-S-21).
            if def.shipments.is_some() {
                let from_parts = needs_parts(def, product);
                self.deliveries.push(Delivery {
                    product,
                    base: b,
                    count: 1,
                    arrive_at: QUEUED,
                    held: false,
                    from_parts,
                    from: None,
                });
            } else {
                self.receive(def, b, product, 1);
            }
            if done {
                return (work, true);
            }
        }
        (work, false)
    }
}

/// Why a job stands still.
#[derive(Debug, Clone, PartialEq)]
pub enum JobWait {
    /// Nobody works at the base: it has no working workshop.
    Workshop,
    /// These parts are missing: `(id, how much)`.
    Parts(Vec<(String, f32)>),
    /// The base's store has no room for the finished item.
    Room,
    /// There is too little money to begin.
    Money,
}

/// What one unit costs in money to make: its labour when it is made from parts, else its price.
pub fn unit_cost(c: &Campaign, def: &StrategyDef, product: Product) -> f64 {
    let (cost, labour): (f64, f32) = match product {
        Product::Item(i) => (def.items[i].cost as f64, def.items[i].labour),
        Product::Hull(h) => (c.hull_price(def, h), def.hulls[h].labour),
        Product::Pilot(_) | Product::Craft(_) => (0.0, 0.0), // never a job
    };
    if needs_parts(def, product) {
        labour as f64
    } else {
        cost
    }
}

/// The shares of jobs at these `levels`, first job first (the original's `0x413443`): each
/// takes what it asks for while there is any; a lone job takes everything; and with only a few
/// jobs, those at the starting level split what is left.
fn shares_of(rules: &Priorities, levels: &[usize]) -> Vec<f32> {
    let n = levels.len();
    let mut left = 1.0f32;
    let mut out = Vec::with_capacity(n);
    for (i, &level) in levels.iter().enumerate() {
        let asks = rules.levels[level.min(rules.levels.len() - 1)].1;
        let share = if asks > left || n == 1 {
            left
        } else if n < rules.even_below && level == rules.start {
            left / if rules.idle_rest { n } else { n - i } as f32
        } else {
            asks
        };
        left = (left - share).max(0.0);
        out.push(share);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::Campaign;
    use crate::content::strategy::tests::{build, SAMPLE};

    fn rules(idle_rest: bool) -> Priorities {
        let level = |n: &str, s: f32| (n.to_string(), s);
        let levels = vec![level("low", 0.1), level("normal", 0.25), level("high", 0.5), level("urgent", 1.0)];
        Priorities { levels, start: 1, even_below: 4, idle_rest }
    }

    #[test]
    fn jobs_take_their_shares_in_the_queues_order() {
        let r = rules(true);
        assert_eq!(shares_of(&r, &[0]), [1.0], "a lone job takes all, whatever its level");
        assert_eq!(shares_of(&r, &[1, 1]), [0.5, 0.25], "the original's sum leaves a quarter idle");
        assert_eq!(shares_of(&rules(false), &[1, 1]), [0.5, 0.5]);
        assert_eq!(shares_of(&r, &[1, 1, 1, 1]), [0.25; 4]);
        assert_eq!(shares_of(&r, &[3, 1]), [1.0, 0.0], "urgent, and first: nothing for the rest");
        assert_eq!(shares_of(&r, &[2, 2, 3]), [0.5, 0.5, 0.0]);
        let last = shares_of(&r, &[0, 2, 0, 1, 1])[4];
        assert!((last - 0.05).abs() < 1e-5, "what is left: {last}");
    }

    #[test]
    fn two_jobs_are_worked_on_at_once_with_priorities_and_one_without() {
        let priorities = "\nproduction_priorities:\n  levels: [{name: Low, share: 10%}, {name: Normal, share: 25%}]\n  start: Normal\n  even_below: 4\n";
        for (text, together) in [(SAMPLE.to_string(), false), (format!("{SAMPLE}{priorities}"), true)] {
            let (d, errors) = build(&text);
            assert!(errors.is_empty(), "{errors:?}");
            let d = d.unwrap();
            let mut c = Campaign::new(&d, 0, 1);
            c.money = 1e9;
            let hull = Product::Hull(0);
            c.bases[0].jobs.clear();
            let works = d.module("works").unwrap();
            c.bases[0].modules.push(crate::campaign::ModuleInst {
                module: works,
                ready_at: 0.0,
                wrecked: false,
                slot: None,
                upgrade: None,
            });
            c.manufacture(&d, 0, hull, 1).unwrap();
            c.manufacture(&d, 0, hull, 1).unwrap();
            c.run_production(&d, 0.01);
            let left: Vec<f32> = c.bases[0].jobs.iter().map(|j| j.left).collect();
            assert!(left[0] < d.hulls[0].prod_time);
            assert_eq!(left[1] < d.hulls[0].prod_time, together);
            assert_eq!(c.next_priority(&d, 0, 0).is_ok(), together);
        }
    }
}
