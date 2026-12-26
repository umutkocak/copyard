//! What assistants did, so that the user can read it. The last sessions are in a small
//! file next to the settings. It names clips by number and holds none of their text.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{ClipId, Millis};

/// Sessions that are kept.
const MAX_SESSIONS: usize = 50;
/// Clips that are named in one session. The number of them goes on counting.
const MAX_CLIPS: usize = 200;

/// One assistant from its start to its end.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub id: String,
    /// The name the assistant gave.
    pub assistant: String,
    pub started_at: Millis,
    pub last_at: Millis,
    pub searches: u32,
    /// How many clips it saw a part of in search results.
    pub shown: u32,
    /// How many clips it read.
    pub read: u32,
    pub saved: u32,
    /// Requests that were turned down because the user did not allow them.
    pub refused: u32,
    /// The clips it read, in that order.
    pub clips: Vec<ClipId>,
}

impl Session {
    /// `process` tells sessions apart that start in the same moment.
    pub fn new(assistant: &str, process: u32, now: Millis) -> Session {
        // The name comes from outside and ends up in the interface.
        let name: String = assistant.chars().filter(|c| !c.is_control()).take(60).collect();
        let name = name.trim();
        Session {
            id: format!("{now}-{process}"),
            assistant: if name.is_empty() { "Unknown assistant" } else { name }.to_owned(),
            started_at: now,
            last_at: now,
            ..Session::default()
        }
    }

    pub fn has_read(&mut self, clip: ClipId) {
        if self.clips.contains(&clip) {
            return;
        }
        self.read += 1;
        if self.clips.len() < MAX_CLIPS {
            self.clips.push(clip);
        }
    }

    fn did_something(&self) -> bool {
        self.searches + self.read + self.saved + self.refused > 0
    }
}

/// The file with the last sessions.
pub struct Sessions(PathBuf);

impl Sessions {
    /// `data` is the folder with the settings.
    pub fn new(data: &Path) -> Sessions {
        Sessions(data.join("assistants.json"))
    }

    /// Newest first. Nothing if there is no file, or one that cannot be read.
    pub fn list(&self) -> Vec<Session> {
        let json = fs::read(&self.0).unwrap_or_default();
        let mut sessions: Vec<Session> = serde_json::from_slice(&json).unwrap_or_default();
        sessions.sort_by_key(|session| std::cmp::Reverse(session.last_at));
        sessions
    }

    /// Adds a session, or replaces what was known about it.
    pub fn record(&self, session: &Session) -> io::Result<()> {
        // Several assistants can write at the same time.
        let _turn = self.lock()?;
        let mut sessions = self.list();
        sessions.retain(|known| known.id != session.id);
        sessions.insert(0, session.clone());
        while sessions.len() > MAX_SESSIONS {
            // Many assistants start with their app and never ask for anything.
            let idle = sessions.iter().rposition(|session| !session.did_something());
            sessions.remove(idle.filter(|idle| *idle > 0).unwrap_or(sessions.len() - 1));
        }
        self.write(&sessions)
    }

    pub fn clear(&self) -> io::Result<()> {
        let _turn = self.lock()?;
        self.write(&[])
    }

    fn lock(&self) -> io::Result<File> {
        if let Some(dir) = self.0.parent() {
            fs::create_dir_all(dir)?;
        }
        let file =
            File::options().create(true).truncate(false).write(true).open(self.0.with_extension("lock"))?;
        file.lock()?;
        Ok(file)
    }

    fn write(&self, sessions: &[Session]) -> io::Result<()> {
        let mut json = serde_json::to_vec_pretty(sessions)?;
        json.push(b'\n');
        let unfinished = self.0.with_extension("tmp");
        File::create(&unfinished)?.write_all(&json)?;
        fs::rename(&unfinished, &self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Folder;

    #[test]
    fn sessions_come_back_newest_first() {
        let folder = Folder::new();
        let sessions = Sessions::new(folder.path());
        assert_eq!(sessions.list(), []);
        let mut one = Session::new(" Claude\u{1b} Code\n", 1, 10);
        assert_eq!(one.assistant, "Claude Code");
        let two = Session::new("", 2, 20);
        sessions.record(&one).unwrap();
        sessions.record(&two).unwrap();
        assert_eq!(sessions.list(), [two.clone(), one.clone()]);

        one.has_read(ClipId(4));
        one.has_read(ClipId(4));
        one.last_at = 30;
        sessions.record(&one).unwrap();
        assert_eq!((one.read, sessions.list()), (1, vec![one, two]));
        sessions.clear().unwrap();
        assert_eq!(sessions.list(), []);
    }

    #[test]
    fn idle_sessions_go_first() {
        let folder = Folder::new();
        let sessions = Sessions::new(folder.path());
        for number in 0..60 {
            let mut session = Session::new("Test", number, number.into());
            session.searches = u32::from(number % 6 == 0);
            sessions.record(&session).unwrap();
        }
        let kept = sessions.list();
        assert_eq!((kept.len(), kept[0].started_at), (MAX_SESSIONS, 59));
        assert_eq!(kept.iter().filter(|session| session.searches > 0).count(), 10);
    }

    #[test]
    fn many_can_write_at_once() {
        let folder = Folder::new();
        std::thread::scope(|scope| {
            for process in 0..8 {
                let sessions = Sessions::new(folder.path());
                scope.spawn(move || sessions.record(&Session::new("Test", process, 1)).unwrap());
            }
        });
        assert_eq!(Sessions::new(folder.path()).list().len(), 8);
    }

    #[test]
    fn a_broken_file_is_replaced() {
        let folder = Folder::new();
        fs::write(folder.path().join("assistants.json"), "[{").unwrap();
        let sessions = Sessions::new(folder.path());
        assert_eq!(sessions.list(), []);
        sessions.record(&Session::new("Test", 1, 1)).unwrap();
        assert_eq!(sessions.list().len(), 1);
    }
}
