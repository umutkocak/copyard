//! Everything in a query except its text, as SQL.

use rusqlite::{Connection, params_from_iter};

use super::Result;
use crate::{Query, Scope};

/// Expects a group and names it and every group inside it `inside`.
pub(super) const INSIDE: &str = "WITH RECURSIVE inside (id) AS (
    VALUES (?) UNION SELECT groups.id FROM groups JOIN inside ON groups.parent = inside.id
)";

#[derive(Default)]
pub(super) struct Filter {
    /// Conditions on `clips` and on `tallies` alike, each with an `AND` in front.
    conditions: String,
    /// Conditions on the time, on habits and on single clips, which only `clips` has.
    times: String,
    /// The parameters of the conditions, those of the times last.
    values: Vec<i64>,
}

impl Filter {
    pub fn new(query: &Query) -> Filter {
        let mut conditions = String::new();
        let mut values = Vec::new();
        match query.scope {
            Scope::All | Scope::For(_) | Scope::Topic(_) => {}
            Scope::Pinned => conditions += " AND pinned = 1",
            Scope::Ungrouped => conditions += " AND ifnull(group_id, 0) = 0",
            Scope::Group(group) => {
                conditions += &format!(" AND group_id IN ({INSIDE} SELECT id FROM inside)");
                values.push(group.0);
            }
        }
        if !query.kinds.is_empty() {
            conditions += " AND (? >> kind) & 1";
            values.push(query.kinds.0.into());
        }
        if let Some(app) = query.app {
            conditions += " AND app = ?";
            values.push(app.0);
        }

        let mut times = String::new();
        if let Scope::For(app) = query.scope {
            times += " AND (app = ? OR clips.id IN (SELECT clip FROM habits WHERE target = ?))";
            values.extend([app.0; 2]);
        }
        if let Scope::Topic(topic) = query.scope {
            times += " AND topic = ?";
            values.push(topic as i64);
        }
        if let Some(since) = query.since {
            times += " AND used_at >= ?";
            values.push(since);
        }
        if let Some(until) = query.until {
            times += " AND used_at < ?";
            values.push(until);
        }
        if !query.only.is_empty() {
            times += &format!(" AND clips.id IN ({})", vec!["?"; query.only.len()].join(", "));
            values.extend(query.only.iter().map(|clip| clip.0));
        }
        Filter { conditions, times, values }
    }

    /// Whether every clip passes.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.conditions.is_empty()
    }

    /// The condition for rows of `clips`. Its parameters are the [`Filter::values`].
    pub fn for_clips(&self) -> String {
        format!("deleted_at IS NULL{}{}", self.conditions, self.times)
    }

    pub fn values(&self) -> impl Iterator<Item = i64> {
        self.values.iter().copied()
    }

    /// How many clips pass. Only for the conditions of `times` they have to be counted.
    pub fn count(&self, conn: &Connection) -> Result<usize> {
        let sql = if self.times.is_empty() {
            format!("SELECT ifnull(sum(clips), 0) FROM tallies WHERE 1{}", self.conditions)
        } else {
            format!("SELECT count(*) FROM clips WHERE {}", self.for_clips())
        };
        let count: i64 =
            conn.prepare_cached(&sql)?.query_row(params_from_iter(self.values()), |row| row.get(0))?;
        Ok(count as usize)
    }
}
