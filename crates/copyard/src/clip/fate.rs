//! What became of copied files.
//!
//! A drive in the network can take a minute to say that it is not there, so nothing of this
//! may run on the interface thread.

use std::{io::ErrorKind, path::Path};

use copyard_core::t;

use super::words::file_name;

/// Longer names would leave no room for what happened to the file.
const MAX_NAME: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    There,
    Gone,
    /// The drive or the server it was on does not answer.
    OutOfReach,
}

pub fn look_for(paths: &[String]) -> Vec<Fate> {
    // Asking again where nobody answered would take as long as the first time.
    let mut silent = Vec::new();
    let mut fates = Vec::with_capacity(paths.len());
    for path in paths.iter().map(Path::new) {
        let drive = path.ancestors().last().unwrap_or(path);
        let fate = if silent.contains(&drive) { Fate::OutOfReach } else { look_for_one(path, drive) };
        if fate == Fate::OutOfReach {
            silent.push(drive);
        }
        fates.push(fate);
    }
    fates
}

fn look_for_one(path: &Path, drive: &Path) -> Fate {
    match path.metadata().map_err(|error| error.kind()) {
        // What nobody may look at is there nevertheless.
        Ok(_) | Err(ErrorKind::PermissionDenied) => Fate::There,
        // Without its drive nobody knows what became of a file.
        Err(ErrorKind::NotFound | ErrorKind::NotADirectory) if drive.exists() => Fate::Gone,
        Err(_) => Fate::OutOfReach,
    }
}

/// What to say when some of these files cannot be pasted.
pub fn missing(paths: &[String]) -> Option<String> {
    describe(paths, &look_for(paths))
}

fn describe(paths: &[String], fates: &[Fate]) -> Option<String> {
    let count = |fate| fates.iter().filter(|other| **other == fate).count();
    let total = paths.len();
    Some(match (paths, count(Fate::Gone), count(Fate::OutOfReach)) {
        (_, 0, 0) => return None,
        ([path], 0, _) => t!("{name} cannot be reached", name = short(file_name(path))),
        ([path], ..) => t!("{name} was moved or deleted", name = short(file_name(path))),
        (_, 0, number) => t!("{number} of {total} files cannot be reached", number, total),
        (_, 1, _) => t!("1 of {total} files was moved or deleted", total),
        (_, number, _) => t!("{number} of {total} files were moved or deleted", number, total),
    })
}

fn short(name: &str) -> String {
    match name.char_indices().nth(MAX_NAME) {
        Some((end, _)) => format!("{}…", name[..end].trim_end()),
        None => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_looked_for_where_they_were() {
        let folder = std::env::temp_dir().join(format!("copyard-files-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("here.txt"), "").unwrap();
        let path = |name: &str| folder.join(name).to_str().unwrap().to_owned();
        // Without a drive there is nobody to ask.
        let paths = ["no drive/a".into(), path("here.txt"), path("gone.txt"), "no drive/b".into(), path("")];
        let fates = look_for(&paths);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(fates, [Fate::OutOfReach, Fate::There, Fate::Gone, Fate::OutOfReach, Fate::There]);
    }

    #[test]
    fn it_says_what_cannot_be_pasted() {
        use Fate::{Gone, OutOfReach, There};
        for (fates, said) in [
            (&[There][..], None),
            (&[Gone], Some("report.pdf was moved or deleted")),
            (&[OutOfReach], Some("report.pdf cannot be reached")),
            (&[There, There], None),
            (&[There, Gone], Some("1 of 2 files was moved or deleted")),
            (&[Gone, Gone, OutOfReach], Some("2 of 3 files were moved or deleted")),
            (&[OutOfReach, There, OutOfReach], Some("2 of 3 files cannot be reached")),
        ] {
            let paths = vec!["C:\\Work\\report.pdf".to_owned(); fates.len()];
            assert_eq!(describe(&paths, fates).as_deref(), said, "{fates:?}");
        }
        let long = format!("C:\\Work\\{}.pdf", "ü".repeat(50));
        let said = describe(&[long], &[Gone]).unwrap();
        assert_eq!(said, format!("{}… was moved or deleted", "ü".repeat(40)));
    }
}
