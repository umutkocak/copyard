//! What a command in the terminal asks the running Copyard to do. The words that open
//! windows, such as `toggle`, are messages of their own.

use crate::{ClipId, store::NewClip};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// Put a clip on the clipboard.
    Copy(ClipId),
    Add(NewClip),
    /// Look at the history again. Another program changed it.
    Changed,
}

impl Message {
    /// `None` for everything that is not one of these messages.
    pub fn parse(message: &str) -> Option<Message> {
        let (word, rest) = message.split_once(' ').unwrap_or((message, ""));
        match word {
            "changed" if rest.is_empty() => Some(Message::Changed),
            "copy" => rest.parse().ok().map(|id| Message::Copy(ClipId(id))),
            "add" => serde_json::from_str(rest).ok().map(Message::Add),
            _ => None,
        }
    }
}

impl std::fmt::Display for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Message::Copy(id) => write!(f, "copy {id}"),
            Message::Changed => f.write_str("changed"),
            Message::Add(clip) => {
                let json = serde_json::to_string(clip).map_err(|_| std::fmt::Error)?;
                write!(f, "add {json}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GroupId;

    #[test]
    fn messages_survive_the_way() {
        let clip = NewClip {
            text: "two\nlines, \"quotes\" ve ğüşıöç \0".to_owned(),
            title: Some("A title".to_owned()),
            folder: Some(GroupId(3)),
            assistant: None,
            at: 12,
        };
        for message in [
            Message::Copy(ClipId(42)),
            Message::Add(clip),
            Message::Add(NewClip::default()),
            Message::Changed,
        ] {
            assert_eq!(Message::parse(&message.to_string()), Some(message));
        }
    }

    #[test]
    fn other_words_are_not_messages() {
        for message in
            ["", "toggle", "copy", "copy x", "copy 1 2", "add", "add {", "add 3", "delete 1", "changed 1"]
        {
            assert_eq!(Message::parse(message), None, "{message}");
        }
    }
}
