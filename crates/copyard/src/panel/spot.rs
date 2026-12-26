//! The places in the history the panel can show: a day, the pins, a folder, an app.

use copyard_core::{AppId, GroupId, Query, Scope, time};
use gpui::SharedString;

use crate::{
    clip::when::{Local, start_of},
    model::Model,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Spot {
    #[default]
    Latest,
    Today,
    Yesterday,
    /// The last seven days, today included.
    Week,
    Pinned,
    /// Clips that are in no folder.
    Unfiled,
    /// Everything that was copied from an app.
    App(AppId),
    /// What is usually pasted into an app, and what was copied from it.
    For(AppId),
    Folder(GroupId),
}

impl Spot {
    /// The days below "Latest".
    pub const DAYS: [Spot; 3] = [Spot::Today, Spot::Yesterday, Spot::Week];

    pub fn query(self) -> Query {
        let today = Local::new(time::now()).day;
        let all = Query::default();
        match self {
            Spot::Latest => all,
            Spot::Today => Query { since: Some(start_of(today)), ..all },
            Spot::Yesterday => {
                Query { since: Some(start_of(today - 1)), until: Some(start_of(today)), ..all }
            }
            Spot::Week => Query { since: Some(start_of(today - 6)), ..all },
            Spot::Pinned => Query { scope: Scope::Pinned, ..all },
            Spot::Unfiled => Query { scope: Scope::Ungrouped, ..all },
            Spot::App(app) => Query { app: Some(app), ..all },
            Spot::For(app) => Query { scope: Scope::For(app), ..all },
            Spot::Folder(group) => Query { scope: Scope::Group(group), ..all },
        }
    }

    pub fn name(self, model: &Model) -> SharedString {
        match self {
            Spot::Latest => "Latest".into(),
            Spot::Today => "Today".into(),
            Spot::Yesterday => "Yesterday".into(),
            Spot::Week => "Last 7 days".into(),
            Spot::Pinned => "Pinned".into(),
            Spot::Unfiled => "Not in a folder".into(),
            Spot::App(app) | Spot::For(app) => {
                model.app(app).map(|app| app.name.clone()).unwrap_or_default().into()
            }
            Spot::Folder(group) => {
                model.group(group).map(|group| group.name.clone()).unwrap_or_default().into()
            }
        }
    }

    /// Whether it still exists. Folders and apps can go away while the panel is open.
    pub fn exists(self, model: &Model) -> bool {
        match self {
            Spot::App(app) | Spot::For(app) => model.app(app).is_some(),
            Spot::Folder(group) => model.group(group).is_some(),
            _ => true,
        }
    }
}
