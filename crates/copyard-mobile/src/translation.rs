//! Translates on the phone, with the models Firefox uses for pages. Nothing leaves the phone for it.
//!
//! A model goes from one language to another, and each has English on one side. So from Turkish to German,
//! a text takes two of them. The app gets the files and says in which folders they are.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::thread;

use fxtranslate::engine::Engine;

struct Job {
    folders: Vec<PathBuf>,
    text: String,
    answer: mpsc::Sender<Result<String, String>>,
}

/// The models take memory, so they are only there while somebody translates. An engine has to stay on the
/// thread that made it, which is why there is one for them.
#[derive(Default)]
pub struct Translator {
    jobs: Mutex<Option<mpsc::Sender<Job>>>,
}

impl Translator {
    /// Takes the text through the models in these folders, one after the other.
    pub fn translate(&self, folders: Vec<PathBuf>, text: String) -> Result<String, String> {
        let (answer, answers) = mpsc::channel();
        let job = Job { folders, text, answer };
        let jobs = self.jobs().get_or_insert_with(begin).clone();
        jobs.send(job).map_err(|_| "the translation has stopped".to_owned())?;
        answers.recv().unwrap_or_else(|_| {
            // Whatever went wrong there, the next text gets a new thread.
            self.forget();
            Err("the translation has stopped".to_owned())
        })
    }

    /// The thread ends with the last job, and the models go with it.
    pub fn forget(&self) {
        *self.jobs() = None;
    }

    fn jobs(&self) -> std::sync::MutexGuard<'_, Option<mpsc::Sender<Job>>> {
        self.jobs.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn begin() -> mpsc::Sender<Job> {
    let (jobs, work) = mpsc::channel::<Job>();
    thread::spawn(move || {
        let mut engines = HashMap::new();
        for Job { folders, text, answer } in work {
            let _ = answer.send(work_on(&mut engines, &folders, &text));
        }
    });
    jobs
}

fn work_on(
    engines: &mut HashMap<PathBuf, Engine>,
    folders: &[PathBuf],
    text: &str,
) -> Result<String, String> {
    for folder in folders {
        if !engines.contains_key(folder) {
            engines.insert(folder.clone(), load(folder)?);
        }
    }
    Ok(each_line(text, |line| {
        folders.iter().fold(line.to_owned(), |line, folder| engines[folder].translate_long(&line))
    }))
}

/// Languages with letters of their own have a list of words for each side.
fn load(folder: &Path) -> Result<Engine, String> {
    let both = folder.join("vocab");
    let (from, to) = if both.exists() {
        (both.clone(), both)
    } else {
        (folder.join("vocab.from"), folder.join("vocab.to"))
    };
    let engine = Engine::load_mmapped(folder.join("model"), &from, &to)?;
    Ok(match std::fs::read(folder.join("words")) {
        Ok(words) => engine.with_shortlist_bytes(&words),
        Err(_) => engine,
    })
}

/// The models know sentences, but not lists or paragraphs. So every line keeps its place, and the space
/// around it.
fn each_line(text: &str, translate: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, line) in text.split('\n').enumerate() {
        if at > 0 {
            out.push('\n');
        }
        let inner = line.trim();
        if !inner.chars().any(char::is_alphabetic) {
            out.push_str(line);
            continue;
        }
        let start = line.len() - line.trim_start().len();
        out.push_str(&line[..start]);
        out.push_str(translate(inner).trim());
        out.push_str(&line[start + inner.len()..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_their_place() {
        let loud = |line: &str| line.to_uppercase();
        assert_eq!(each_line("one\n\n  two \n12:30\nthree", loud), "ONE\n\n  TWO \n12:30\nTHREE");
        assert_eq!(each_line("", loud), "");
    }

    #[test]
    fn a_missing_model_is_an_error() {
        let translator = Translator::default();
        assert!(translator.translate(vec!["nowhere".into()], "hello".into()).is_err());
        assert_eq!(translator.translate(vec![], "hello".into()), Ok("hello".to_owned()));
        translator.forget();
        assert_eq!(translator.translate(vec![], "again".into()), Ok("again".to_owned()));
    }
}
