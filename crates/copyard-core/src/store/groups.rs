//! Groups, and the rules that fill them.

use rusqlite::{Connection, OptionalExtension, params};

use super::{Result, Store, StoreError, filter::INSIDE};
use crate::{Condition, Group, GroupColor, GroupId, Rule};

/// What [`Store::delete_group`] took away, for [`Store::restore_group`].
#[derive(Debug)]
pub struct DeletedGroup {
    /// The group and the groups inside it. It comes first itself.
    groups: Vec<Row>,
    /// Their rules: the id, the group and the condition.
    rules: Vec<(i64, i64, String)>,
    /// The clips and the groups they were in.
    clips: Vec<(i64, i64)>,
}

#[derive(Debug)]
struct Row {
    id: i64,
    parent: Option<i64>,
    position: i64,
    name: String,
    color: u8,
    auto: bool,
    import: Option<i64>,
}

impl Store {
    /// All groups, parents before children, each level by position.
    pub fn groups(&self) -> Result<Vec<Group>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, name, color, parent, position, auto,
                 (SELECT ifnull(sum(clips), 0) FROM tallies WHERE tallies.group_id = groups.id)
             FROM groups ORDER BY position, id",
        )?;
        let groups = statement.query_map([], |row| {
            Ok(Group {
                id: GroupId(row.get(0)?),
                name: row.get(1)?,
                color: GroupColor::from_u8(row.get(2)?),
                parent: row.get::<_, Option<i64>>(3)?.map(GroupId),
                position: row.get(4)?,
                auto: row.get(5)?,
                count: row.get(6)?,
            })
        })?;
        let mut nested = Vec::new();
        nest(&groups.collect::<rusqlite::Result<Vec<_>>>()?, None, &mut nested);
        Ok(nested)
    }

    /// The new group comes after its siblings.
    pub fn add_group(&mut self, name: &str, color: GroupColor, parent: Option<GroupId>) -> Result<GroupId> {
        if let Some(parent) = parent {
            self.expect_group(parent)?;
        }
        add(&self.conn, name, color, parent, None)
    }

    pub fn update_group(&mut self, id: GroupId, name: &str, color: GroupColor) -> Result<()> {
        self.expect_group(id)?;
        self.conn.execute(
            "UPDATE groups SET name = ?, color = ? WHERE id = ?",
            params![name.trim(), color as u8, id.0],
        )?;
        Ok(())
    }

    /// Moves a group under another parent, or among its siblings.
    ///
    /// `position` is its place among them afterwards. A group cannot go into itself or into
    /// a group inside it; such a move changes nothing.
    pub fn move_group(&mut self, id: GroupId, parent: Option<GroupId>, position: u32) -> Result<()> {
        self.expect_group(id)?;
        if let Some(parent) = parent {
            self.expect_group(parent)?;
            if self.is_inside(parent, id)? {
                return Ok(());
            }
        }
        let transaction = self.conn.transaction()?;
        let old_parent = parent_of(&transaction, id.0)?;
        let parent = parent.map(|parent| parent.0);
        transaction.execute("UPDATE groups SET parent = ? WHERE id = ?", (parent, id.0))?;
        close_gaps(&transaction, old_parent)?;
        place(&transaction, id.0, position as usize)?;
        transaction.commit()?;
        Ok(())
    }

    /// Removes a group and the groups inside it. The clips stay in the history. Returns what
    /// is gone, for undo.
    pub fn delete_group(&mut self, id: GroupId) -> Result<DeletedGroup> {
        let transaction = self.conn.transaction()?;
        let deleted = with_everything(&transaction, id)?;
        if let Some(group) = deleted.groups.first() {
            transaction.execute("DELETE FROM groups WHERE id = ?", [group.id])?;
            close_gaps(&transaction, group.parent)?;
        }
        transaction.commit()?;
        Ok(deleted)
    }

    /// Brings a deleted group back to its place, with its groups, rules and clips. A clip that
    /// was put into another group since then stays there.
    pub fn restore_group(&mut self, deleted: &DeletedGroup) -> Result<()> {
        let Some(outer) = deleted.groups.first() else { return Ok(()) };
        let transaction = self.conn.transaction()?;
        // A group can be listed before the one it is in.
        transaction.pragma_update(None, "defer_foreign_keys", true)?;
        for group in &deleted.groups {
            transaction.execute(
                "INSERT INTO groups (id, parent, position, name, color, auto, import)
                 VALUES (?, ?, ?, ?, ?, ?, (SELECT id FROM imports WHERE id = ?))",
                params![
                    group.id,
                    group.parent,
                    group.position,
                    group.name,
                    group.color,
                    group.auto,
                    group.import
                ],
            )?;
        }
        // The group around it can be gone as well by now.
        transaction.execute(
            "UPDATE groups SET parent = NULL WHERE id = ? AND parent NOT IN (SELECT id FROM groups)",
            [outer.id],
        )?;
        place(&transaction, outer.id, outer.position as usize)?;
        for (id, group, condition) in &deleted.rules {
            transaction.execute(
                "INSERT INTO rules (id, group_id, condition) VALUES (?, ?, ?)",
                (id, group, condition),
            )?;
        }
        for (clip, group) in &deleted.clips {
            transaction
                .prepare_cached("UPDATE clips SET group_id = ?2 WHERE id = ?1 AND group_id IS NULL")?
                .execute((clip, group))?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Turns filing without asking on or off for a group.
    pub fn set_group_auto(&mut self, id: GroupId, auto: bool) -> Result<()> {
        self.expect_group(id)?;
        self.conn.execute("UPDATE groups SET auto = ? WHERE id = ?", (auto, id.0))?;
        Ok(())
    }

    pub fn rules(&self) -> Result<Vec<Rule>> {
        let mut statement =
            self.conn.prepare_cached("SELECT id, group_id, condition FROM rules ORDER BY id")?;
        let mut rows = statement.query([])?;
        let mut rules = Vec::new();
        while let Some(row) = rows.next()? {
            let (id, group) = (row.get(0)?, GroupId(row.get(1)?));
            match serde_json::from_str(row.get_ref(2)?.as_str().map_err(rusqlite::Error::from)?) {
                Ok(when) => rules.push(Rule { id, group, when }),
                Err(_) => log::warn!("rule {id} cannot be read and does nothing"),
            }
        }
        Ok(rules)
    }

    /// Adding a rule a second time gives the first one.
    pub fn add_rule(&mut self, group: GroupId, when: &Condition) -> Result<i64> {
        self.expect_group(group)?;
        add_rule(&self.conn, group, when)
    }

    pub fn delete_rule(&mut self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM rules WHERE id = ?", [id])?;
        Ok(())
    }

    pub(super) fn expect_group(&self, id: GroupId) -> Result<()> {
        let mut statement = self.conn.prepare_cached("SELECT 1 FROM groups WHERE id = ?")?;
        if statement.exists([id.0])? { Ok(()) } else { Err(StoreError::Missing) }
    }

    /// Whether `group` is `outer` or somewhere inside it.
    fn is_inside(&self, group: GroupId, outer: GroupId) -> Result<bool> {
        let sql = format!("{INSIDE} SELECT 1 FROM inside WHERE id = ?");
        Ok(self.conn.prepare_cached(&sql)?.exists((outer.0, group.0))?)
    }
}

/// Adds a group after its siblings. `import` is the import it is made for.
pub(super) fn add(
    conn: &Connection,
    name: &str,
    color: GroupColor,
    parent: Option<GroupId>,
    import: Option<i64>,
) -> Result<GroupId> {
    conn.execute(
        "INSERT INTO groups (name, color, parent, import, position)
         VALUES (?1, ?2, ?3, ?4, (SELECT count(*) FROM groups WHERE parent IS ?3))",
        params![name.trim(), color as u8, parent.map(|parent| parent.0), import],
    )?;
    Ok(GroupId(conn.last_insert_rowid()))
}

pub(super) fn add_rule(conn: &Connection, group: GroupId, when: &Condition) -> Result<i64> {
    let condition = serde_json::to_string(when).map_err(std::io::Error::from)?;
    let known = conn
        .query_row(
            "SELECT id FROM rules WHERE group_id = ? AND condition = ?",
            (group.0, &condition),
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = known {
        return Ok(id);
    }
    conn.execute("INSERT INTO rules (group_id, condition) VALUES (?, ?)", (group.0, &condition))?;
    Ok(conn.last_insert_rowid())
}

/// Everything that goes when a group is deleted. Nothing for one that does not exist.
fn with_everything(conn: &Connection, id: GroupId) -> Result<DeletedGroup> {
    let sql = format!(
        "{INSIDE} SELECT id, parent, position, name, color, auto, import FROM groups
         WHERE id IN (SELECT id FROM inside) ORDER BY id != ?1"
    );
    let groups = conn
        .prepare(&sql)?
        .query_map([id.0], |row| {
            Ok(Row {
                id: row.get(0)?,
                parent: row.get(1)?,
                position: row.get(2)?,
                name: row.get(3)?,
                color: row.get(4)?,
                auto: row.get(5)?,
                import: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let sql = format!(
        "{INSIDE} SELECT id, group_id, condition FROM rules WHERE group_id IN (SELECT id FROM inside)"
    );
    let rules = conn
        .prepare(&sql)?
        .query_map([id.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let sql = format!("{INSIDE} SELECT id, group_id FROM clips WHERE group_id IN (SELECT id FROM inside)");
    let clips = conn
        .prepare(&sql)?
        .query_map([id.0], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(DeletedGroup { groups, rules, clips })
}

/// Puts the groups inside `parent` in order, each followed by the groups inside it.
fn nest(groups: &[Group], parent: Option<GroupId>, nested: &mut Vec<Group>) {
    for group in groups.iter().filter(|group| group.parent == parent) {
        nested.push(group.clone());
        nest(groups, Some(group.id), nested);
    }
}

fn children(conn: &Connection, parent: Option<i64>) -> Result<Vec<i64>> {
    let children = conn
        .prepare_cached("SELECT id FROM groups WHERE parent IS ? ORDER BY position, id")?
        .query_map([parent], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(children)
}

fn parent_of(conn: &Connection, id: i64) -> Result<Option<i64>> {
    Ok(conn.query_row("SELECT parent FROM groups WHERE id = ?", [id], |row| row.get(0))?)
}

/// Gives a group its place among its siblings.
fn place(conn: &Connection, id: i64, position: usize) -> Result<()> {
    let mut siblings = children(conn, parent_of(conn, id)?)?;
    siblings.retain(|sibling| *sibling != id);
    siblings.insert(siblings.len().min(position), id);
    number(conn, &siblings)
}

pub(super) fn close_gaps(conn: &Connection, parent: Option<i64>) -> Result<()> {
    number(conn, &children(conn, parent)?)
}

fn number(conn: &Connection, siblings: &[i64]) -> Result<()> {
    let mut statement = conn.prepare_cached("UPDATE groups SET position = ? WHERE id = ?")?;
    for (position, id) in siblings.iter().enumerate() {
        statement.execute((position as i64, id))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{app, check, copy, in_scope, list, stored},
        *,
    };
    use crate::{Capture, Kind, Scope};

    fn add(store: &mut Store, name: &str, parent: Option<GroupId>) -> GroupId {
        store.add_group(name, GroupColor::Green, parent).unwrap()
    }

    /// Every group as its name behind one dot for each level, checking the positions.
    fn tree(store: &Store) -> String {
        let groups = store.groups().unwrap();
        let mut lines = Vec::new();
        let mut path: Vec<(Option<GroupId>, u32)> = vec![(None, 0)];
        for group in groups {
            while path.last().unwrap().0 != group.parent {
                path.pop().unwrap();
            }
            assert_eq!(group.position, path.last().unwrap().1, "{}", group.name);
            lines.push(format!("{}{}", ".".repeat(path.len() - 1), group.name));
            path.last_mut().unwrap().1 += 1;
            path.push((Some(group.id), 0));
        }
        lines.join(" ")
    }

    #[test]
    fn a_group_comes_back_as_it_was_made() {
        let mut store = Store::in_memory().unwrap();
        let outer = add(&mut store, " İş ", None);
        let inner = store.add_group("Alt", GroupColor::Pink, Some(outer)).unwrap();
        store.set_group_auto(inner, true).unwrap();
        store.update_group(inner, "Alt grup", GroupColor::Teal).unwrap();
        let clip = copy(&mut store, "filed");
        store.set_group(&[clip], Some(inner)).unwrap();

        let groups = store.groups().unwrap();
        assert_eq!((&*groups[0].name, groups[0].count, groups[0].auto), ("İş", 0, false));
        let expected = Group {
            id: inner,
            name: "Alt grup".into(),
            color: GroupColor::Teal,
            parent: Some(outer),
            position: 0,
            count: 1,
            auto: true,
        };
        assert_eq!(groups[1], expected);
        store.delete(&[clip], 5).unwrap();
        assert_eq!(store.groups().unwrap()[1].count, 0);
    }

    #[test]
    fn groups_move_with_everything_in_them() {
        let mut store = Store::in_memory().unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|name| add(&mut store, name, None));
        let [d, e] = ["d", "e"].map(|name| add(&mut store, name, Some(a)));
        assert_eq!(tree(&store), "a .d .e b c");

        store.move_group(c, None, 0).unwrap();
        assert_eq!(tree(&store), "c a .d .e b");
        store.move_group(c, None, 1).unwrap();
        assert_eq!(tree(&store), "a .d .e c b");
        store.move_group(c, None, 99).unwrap();
        assert_eq!(tree(&store), "a .d .e b c");
        store.move_group(b, Some(a), 1).unwrap();
        assert_eq!(tree(&store), "a .d .b .e c");
        store.move_group(a, Some(c), 0).unwrap();
        assert_eq!(tree(&store), "c .a ..d ..b ..e");
        store.move_group(e, None, 0).unwrap();
        assert_eq!(tree(&store), "e c .a ..d ..b");

        for inside in [c, a, d] {
            store.move_group(c, Some(inside), 0).unwrap();
        }
        assert_eq!(tree(&store), "e c .a ..d ..b");
    }

    #[test]
    fn a_removed_group_takes_its_groups_and_rules_but_no_clips() {
        let mut store = Store::in_memory().unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|name| add(&mut store, name, None));
        let inner = add(&mut store, "d", Some(b));
        let clips = ["in b", "in d", "in c"].map(|text| copy(&mut store, text));
        for (clip, group) in clips.into_iter().zip([b, inner, c]) {
            store.set_group(&[clip], Some(group)).unwrap();
        }
        store.set_pinned(&[clips[0]], true).unwrap();
        store.delete(&[clips[1]], 5).unwrap();
        store.add_rule(inner, &Condition::Kind(Kind::Link)).unwrap();
        let rule = store.add_rule(a, &Condition::Kind(Kind::Link)).unwrap();

        store.delete_group(b).unwrap();
        assert_eq!(tree(&store), "a c");
        store.restore(&[clips[1]]).unwrap();
        assert_eq!(list(&store, &in_scope(Scope::Ungrouped)), [clips[1], clips[0]]);
        assert!(store.row(clips[0]).unwrap().pinned);
        let rules: Vec<i64> = store.rules().unwrap().iter().map(|rule| rule.id).collect();
        assert_eq!(rules, [rule]);
        store.delete_group(b).unwrap();
        check(&store);
    }

    #[test]
    fn a_deleted_group_comes_back_as_it_was() {
        let mut store = Store::in_memory().unwrap();
        let [a, b, c] = ["a", "b", "c"].map(|name| add(&mut store, name, None));
        let [d, e] = ["d", "e"].map(|name| add(&mut store, name, Some(b)));
        // An older group inside a newer one.
        store.move_group(a, Some(e), 0).unwrap();
        store.set_group_auto(d, true).unwrap();
        store.update_group(a, "a", GroupColor::Pink).unwrap();
        for (group, site) in [(b, "b.example"), (a, "a.example"), (c, "c.example")] {
            store.add_rule(group, &Condition::Site(site.into())).unwrap();
        }
        let clips = ["in b", "in a", "deleted", "somewhere else by then"].map(|text| copy(&mut store, text));
        for (clip, group) in clips.into_iter().zip([b, a, d, e]) {
            store.set_group(&[clip], Some(group)).unwrap();
        }
        store.delete(&clips[2..3], 90).unwrap();
        assert_eq!(tree(&store), "b .d .e ..a c");
        let before = (store.groups().unwrap(), store.rules().unwrap());

        let deleted = store.delete_group(b).unwrap();
        assert_eq!((tree(&store), store.rules().unwrap().len()), ("c".into(), 1));
        store.set_group(&clips[3..], Some(c)).unwrap();
        store.restore_group(&deleted).unwrap();
        store.restore(&clips[2..3]).unwrap();
        assert_eq!(clips.map(|clip| store.row(clip).unwrap().group), [Some(b), Some(a), Some(d), Some(c)]);
        check(&store);
        store.set_group(&clips[3..], Some(e)).unwrap();
        store.delete(&clips[2..3], 90).unwrap();
        assert_eq!((store.groups().unwrap(), store.rules().unwrap()), before);
    }

    #[test]
    fn a_group_comes_back_without_the_one_it_was_in() {
        let mut store = Store::in_memory().unwrap();
        let [a, _, _] = ["a", "b", "c"].map(|name| add(&mut store, name, None));
        let [_, e] = ["d", "e"].map(|name| add(&mut store, name, Some(a)));
        let inner = store.delete_group(e).unwrap();
        let outer = store.delete_group(a).unwrap();
        store.restore_group(&inner).unwrap();
        assert_eq!(tree(&store), "b e c");
        store.restore_group(&outer).unwrap();
        assert_eq!(tree(&store), "a .d b e c");
        let nothing = store.delete_group(GroupId(99)).unwrap();
        store.restore_group(&nothing).unwrap();
        assert_eq!(tree(&store), "a .d b e c");
        check(&store);
    }

    #[test]
    fn unknown_groups_are_missing() {
        let mut store = Store::in_memory().unwrap();
        let group = add(&mut store, "a", None);
        let unknown = GroupId(99);
        let missing = |result: Result<()>| assert!(matches!(result, Err(StoreError::Missing)));
        missing(store.add_group("b", GroupColor::Red, Some(unknown)).map(drop));
        missing(store.update_group(unknown, "b", GroupColor::Red));
        missing(store.move_group(unknown, None, 0));
        missing(store.move_group(group, Some(unknown), 0));
        missing(store.set_group_auto(unknown, true));
        missing(store.add_rule(unknown, &Condition::Kind(Kind::Text)).map(drop));
        assert_eq!(tree(&store), "a");
    }

    #[test]
    fn rules_come_back_and_are_kept_once() {
        let mut store = Store::in_memory().unwrap();
        let group = add(&mut store, "a", None);
        let conditions = [
            Condition::App("c:\\chrome.exe".into()),
            Condition::Site("example.com".into()),
            Condition::Contains("\"fatura\" ığ".into()),
            Condition::Kind(Kind::Image),
        ];
        let ids = conditions.clone().map(|when| store.add_rule(group, &when).unwrap());
        assert_eq!(store.add_rule(group, &conditions[1]).unwrap(), ids[1]);
        let rules = store.rules().unwrap();
        for ((rule, when), id) in rules.iter().zip(conditions).zip(ids) {
            assert_eq!(*rule, Rule { id, group, when });
        }

        store.delete_rule(ids[0]).unwrap();
        store.delete_rule(ids[0]).unwrap();
        store.conn.execute("UPDATE rules SET condition = '{}' WHERE id = ?", [ids[1]]).unwrap();
        let left: Vec<i64> = store.rules().unwrap().iter().map(|rule| rule.id).collect();
        assert_eq!(left, ids[2..]);
    }

    #[test]
    fn a_clip_of_an_app_in_a_group_is_counted_for_both() {
        let mut store = Store::in_memory().unwrap();
        let group = add(&mut store, "a", None);
        let mut copied = Capture::text("one", 1);
        copied.source = Some(app("mail", "Mail"));
        let clip = stored(&mut store, &copied).id;
        store.set_group(&[clip], Some(group)).unwrap();
        copy(&mut store, "two");
        assert_eq!(store.apps().unwrap()[0].count, 1);
        assert_eq!(store.groups().unwrap()[0].count, 1);
        check(&store);
    }
}
