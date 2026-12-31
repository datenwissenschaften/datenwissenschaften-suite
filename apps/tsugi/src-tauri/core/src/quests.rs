//! Experience for finished quests, worked out from the todo files alone: `xp` is written into a file when its todo is
//! done (see `Todo::settle`), so what was done before the quest log gives nothing.

use crate::board::Board;
use crate::todo::{Area, Column, Todo, Who};
use chrono::{Datelike, Days, NaiveDate};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub xp: u32,
    pub level: u32,
    /// Experience since this level began, and how much the level takes.
    pub gained: u32,
    pub needed: u32,
}

impl Progress {
    /// Level 1 takes 100 XP, each further one 100 more than the one before.
    pub fn of(xp: u32) -> Progress {
        let (mut level, mut gained) = (1, xp);
        while gained >= level * 100 {
            gained -= level * 100;
            level += 1;
        }
        Progress {
            xp,
            level,
            gained,
            needed: level * 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Quests {
    pub me: Progress,
    pub claude: Progress,
    pub company: Progress,
    pub private: Progress,
    pub server: Progress,
    /// Weeks in a row in which the person finished something, up to this week or the last one.
    pub weeks: u32,
}

pub fn quests(board: &Board, today: NaiveDate) -> Quests {
    let done = || board.cards.iter().map(|c| &c.todo).filter(|t| t.column == Column::Done);
    let sum = |counts: &dyn Fn(&Todo) -> bool| Progress::of(done().filter(|t| counts(t)).map(Todo::xp).sum());
    let mine = |t: &Todo| t.who != Who::Claude;
    let area = |area: Area| sum(&|t| mine(t) && t.area == area);
    let monday = |day: NaiveDate| day - Days::new(day.weekday().num_days_from_monday().into());
    let finished: BTreeSet<NaiveDate> = done().filter(|t| mine(t) && t.xp() > 0).filter_map(|t| t.done).map(monday).collect();
    let mut week = monday(today);
    // This week isn't over yet.
    if !finished.contains(&week) {
        week = week - Days::new(7);
    }
    let mut weeks = 0;
    while finished.contains(&week) {
        weeks += 1;
        week = week - Days::new(7);
    }
    Quests {
        me: sum(&mine),
        claude: sum(&|t| t.who != Who::Me),
        company: area(Area::Company),
        private: area(Area::Private),
        server: area(Area::Server),
        weeks,
    }
}
