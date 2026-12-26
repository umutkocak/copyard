//! Files that other programs got from Copyard: pictures that were opened in an image viewer, and
//! clips that were dragged somewhere. They lie in a folder of their own and go away again.

use std::{
    env, fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    process,
    time::{SystemTime, UNIX_EPOCH},
};

use copyard_core::{ClipId, Millis};

/// The folder of the app. On Linux everyone shares the temporary folder, so its name says
/// whose it is.
pub fn folder() -> PathBuf {
    let user = env::var("USER").ok().filter(|_| cfg!(target_os = "linux"));
    env::temp_dir().join(user.map_or("Copyard".to_owned(), |user| format!("copyard-{user}")))
}

#[derive(Clone)]
pub struct Lent {
    folder: PathBuf,
}

impl Lent {
    pub fn new(folder: PathBuf) -> Lent {
        Lent { folder }
    }

    /// Writes the picture of a clip for a viewer and returns where it is.
    pub fn write_picture(&self, clip: ClipId, png: &[u8]) -> io::Result<PathBuf> {
        make(&self.folder)?;
        let path = self.folder.join(format!("{clip}.png"));
        // A viewer may still have it open.
        if fs::read(&path).is_ok_and(|there| there == png) {
            return Ok(path);
        }
        let _ = fs::remove_file(&path);
        fs::write(&path, png)?;
        // Changes would be lost with the file, so a viewer has to save them somewhere else.
        let mut permissions = fs::metadata(&path)?.permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions)?;
        Ok(path)
    }

    /// Removes the pictures of all clips that do not stay. One that a viewer holds open goes
    /// the next time.
    pub fn retain_pictures(&self, stays: impl Fn(ClipId) -> bool) {
        for path in entries(&self.folder) {
            if clip_of(&path).is_some_and(|clip| !stays(clip)) {
                let _ = fs::remove_file(path);
            }
        }
    }

    /// A folder for the files of the next drag. Nothing is there yet, and each drag has its own,
    /// so the files can keep their names.
    pub fn drag_folder(&self) -> PathBuf {
        let names = (1..).map(|number| format!("{}-{number}", process::id()));
        let mut folders = names.map(|name| self.folder.join(name));
        folders.find(|folder| !folder.exists()).expect("the numbers do not end")
    }

    /// Removes the files of all drags before `before`, and returns when the first of the others
    /// was. Where somebody changed or added something, everything stays.
    pub fn sweep(&self, before: Millis) -> Option<Millis> {
        let mut first = None;
        for folder in entries(&self.folder) {
            let Some(About { is_folder: true, made, .. }) = About::of(&folder) else { continue };
            if made >= before {
                first = Some(first.map_or(made, |first: Millis| first.min(made)));
            } else if entries(&folder).all(|file| is_ours(&file, made)) {
                let _ = fs::remove_dir_all(folder);
            }
        }
        first
    }

    /// Removes all pictures and the files of the drags before `before`.
    pub fn clear(&self, before: Millis) {
        self.retain_pictures(|_| false);
        self.sweep(before);
        // This only works when it is empty.
        let _ = fs::remove_dir(&self.folder);
    }
}

fn make(folder: &Path) -> io::Result<()> {
    match fs::create_dir(folder) {
        Err(error) if error.kind() == ErrorKind::AlreadyExists && is_folder(folder) => {}
        made => made?,
    }
    // Nobody else may look into it. This fails if it belongs to someone else.
    #[cfg(unix)]
    fs::set_permissions(folder, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(())
}

/// What is in a folder. Nothing if it is a link, which could lead to the files of someone else.
fn entries(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = is_folder(folder).then(|| fs::read_dir(folder).ok()).flatten();
    entries.into_iter().flatten().flatten().map(|entry| entry.path())
}

fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|about| about.is_dir())
}

/// `12.png` is the picture of clip 12.
fn clip_of(path: &Path) -> Option<ClipId> {
    path.file_name()?.to_str()?.strip_suffix(".png")?.parse().ok().map(ClipId)
}

/// Whether a file was made together with its folder and never changed. The program it was dropped
/// on may have opened it here, and then this could be the only place where the changes are.
fn is_ours(file: &Path, folder_made: Millis) -> bool {
    About::of(file).is_some_and(|About { is_folder, made, changed }| {
        !is_folder && (0..10_000).contains(&(made - folder_made)) && (0..2_000).contains(&(changed - made))
    })
}

struct About {
    is_folder: bool,
    made: Millis,
    changed: Millis,
}

impl About {
    /// Nothing where the file system does not know when something was made.
    fn of(path: &Path) -> Option<About> {
        let millis = |at: SystemTime| Some(at.duration_since(UNIX_EPOCH).ok()?.as_millis() as Millis);
        let about = fs::symlink_metadata(path).ok()?;
        let (made, changed) = (millis(about.created().ok()?)?, millis(about.modified().ok()?)?);
        Some(About { is_folder: about.is_dir(), made, changed })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// An empty folder for one test.
    fn lent(name: &str) -> Lent {
        let folder = env::temp_dir().join(format!("copyard-lent-{name}-{}", process::id()));
        let _ = fs::remove_dir_all(&folder);
        Lent::new(folder)
    }

    #[test]
    fn only_pictures_of_clips_go() {
        let lent = lent("pictures");
        let files = [1, 2].map(|clip| lent.write_picture(ClipId(clip), &[clip as u8; 9]).unwrap());
        assert_eq!(fs::read(&files[1]).unwrap(), [2; 9]);
        // A second time, and with another history.
        assert_eq!(lent.write_picture(ClipId(2), &[2; 9]).unwrap(), files[1]);
        assert_eq!(lent.write_picture(ClipId(2), &[3; 9]).unwrap(), files[1]);
        assert_eq!(fs::read(&files[1]).unwrap(), [3; 9]);

        lent.retain_pictures(|clip| clip == ClipId(2));
        assert_eq!(files.each_ref().map(|file| file.exists()), [false, true]);
        let other = lent.folder.join("holiday.png");
        fs::write(&other, "mine").unwrap();
        lent.clear(Millis::MAX);
        assert_eq!((files[1].exists(), other.exists()), (false, true));
        fs::remove_file(other).unwrap();
        lent.clear(Millis::MAX);
        assert!(!lent.folder.exists());
    }

    /// Drags a text somewhere, where a program asks for it as a file.
    fn drag(lent: &Lent) -> PathBuf {
        let folder = lent.drag_folder();
        assert!(!folder.exists());
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("Notes.txt"), "from a clip").unwrap();
        folder
    }

    #[test]
    fn dragged_files_stay_until_their_time_is_over() {
        let lent = lent("times");
        assert_eq!(lent.sweep(Millis::MAX), None);
        let folders = [drag(&lent), drag(&lent)];
        assert_ne!(folders[0], folders[1]);
        let made = folders.each_ref().map(|folder| About::of(folder).unwrap().made);

        assert_eq!(lent.sweep(made[0]), Some(made[0]));
        assert!(folders.iter().all(|folder| folder.join("Notes.txt").exists()));
        assert_eq!(lent.sweep(Millis::MAX), None);
        assert!(!folders.iter().any(|folder| folder.exists()));
        lent.clear(Millis::MAX);
        assert!(!lent.folder.exists());
    }

    #[test]
    fn what_somebody_did_to_dragged_files_is_not_lost() {
        let lent = lent("changes");
        let long_after = SystemTime::now() + Duration::from_secs(60);
        let long_before = SystemTime::now() - Duration::from_secs(60);
        let [changed, brought, sorted, left] = [(); 4].map(|()| drag(&lent));
        let set_modified = |path: &Path, at| {
            fs::File::options().append(true).open(path).unwrap().set_modified(at).unwrap();
        };
        set_modified(&changed.join("Notes.txt"), long_after);
        fs::write(brought.join("Report.txt"), "mine").unwrap();
        set_modified(&brought.join("Report.txt"), long_before);
        fs::create_dir(sorted.join("Old")).unwrap();
        fs::write(sorted.join("Old/Letter.txt"), "mine").unwrap();
        set_modified(&sorted.join("Old/Letter.txt"), long_before);

        lent.sweep(Millis::MAX);
        assert!(!left.exists());
        for (folder, file) in [(changed, "Notes.txt"), (brought, "Report.txt"), (sorted, "Old/Letter.txt")] {
            assert!(folder.join(file).exists(), "{file}");
            assert!(folder.join("Notes.txt").exists(), "beside {file}");
        }
        fs::remove_dir_all(&lent.folder).unwrap();
    }
}
