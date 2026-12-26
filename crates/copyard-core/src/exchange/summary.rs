//! What came in from elsewhere and what was written to a file, in sentences for people.

use std::io;

use super::{End, Error, Exported, Outcome, Progress, Skipped};
use crate::{
    Millis, time,
    words::{count, thousands},
};

fn short(number: impl TryInto<u32>) -> u32 {
    number.try_into().unwrap_or(u32::MAX)
}

pub fn number_of(clips: impl TryInto<u32>) -> String {
    count(short(clips), "clip")
}

/// The name for a file with all clips that is written now: "Copyard 2026-12-26.zip".
pub fn file_name(now: Millis, offset_minutes: i32) -> String {
    let stamp = time::file_stamp(now, offset_minutes);
    format!("Copyard {}.zip", stamp.split(' ').next().unwrap_or_default())
}

pub fn how_far(progress: Progress, stopping: bool, before: &'static str) -> String {
    match (stopping, progress.total) {
        (true, _) => "Stopping".into(),
        (false, 0) => before.into(),
        (false, total) => format!("{} of {}", thousands(short(progress.done)), number_of(total)),
    }
}

/// What came in, as the headline of the result.
pub fn arrived(outcome: &Outcome, from: &str) -> String {
    let came = match (outcome.added, outcome.known) {
        (0, 0) => format!("Nothing came in from {from}"),
        (0, _) => format!("Nothing new in {from}"),
        (added, _) => format!("{} came in from {from}", number_of(added)),
    };
    match &outcome.end {
        End::Finished => came,
        End::Stopped => format!("{came}, then you stopped"),
        End::Failed(_) => format!("{came}, then something went wrong"),
    }
}

/// What did not come in, and why. Empty when everything did.
pub fn stayed_behind(outcome: &Outcome) -> String {
    let mut sentences = Vec::new();
    if let End::Failed(error) = &outcome.end {
        sentences.push(reading_failed(error).to_owned());
    }
    match outcome.known {
        0 => {}
        1 => sentences.push("1 was here already.".to_owned()),
        known => sentences.push(format!("{} were here already.", thousands(short(known)))),
    }
    let Skipped { empty, type_off, too_large, secret, broken } = outcome.skipped;
    let reasons: Vec<(usize, &str)> = [
        (secret, "looks like a password", "look like passwords"),
        (type_off, "is of a type you do not keep", "are of types you do not keep"),
        (too_large, "is too large", "are too large"),
        (empty, "is empty", "are empty"),
        (broken, "cannot be read", "cannot be read"),
    ]
    .into_iter()
    .filter(|(clips, ..)| *clips > 0)
    .map(|(clips, one, more)| (clips, if clips == 1 { one } else { more }))
    .collect();
    let all = thousands(short(outcome.skipped.all()));
    match reasons[..] {
        [] => {}
        [(1, reason)] => sentences.push(format!("1 stayed behind because it {reason}.")),
        [(_, reason)] => sentences.push(format!("{all} stayed behind because they {reason}.")),
        _ => {
            let reasons: Vec<String> = reasons
                .iter()
                .map(|(clips, reason)| format!("{} {reason}", thousands(short(*clips))))
                .collect();
            sentences.push(format!("{all} stayed behind: {}.", reasons.join(", ")));
        }
    }
    sentences.join(" ")
}

/// Where the file is worth looking at more than its content: size, and what is not in it.
pub fn left_out(exported: &Exported) -> String {
    let mut words = time::bytes(exported.bytes);
    match exported.secrets {
        0 => {}
        1 => words += ". 1 clip that looks like a password was left out.",
        secrets => {
            words += &format!(". {} that look like passwords were left out.", number_of(secrets));
        }
    }
    if exported.broken > 0 {
        words = format!("{}. {} could not be read.", words.trim_end_matches('.'), number_of(exported.broken));
    }
    words
}

pub fn reading_failed(error: &Error) -> &'static str {
    match error {
        Error::Unknown(_) => "There are no clips in it that Copyard can read.",
        Error::TooNew => "A newer Copyard saved it. Update Copyard to bring it in.",
        Error::Zip(_) => "The ZIP file is damaged.",
        Error::Database(_) => "The database could not be read. It may be damaged.",
        Error::File(error) if error.kind() == io::ErrorKind::NotFound => "It is not there any more.",
        Error::File(_) => "It could not be opened.",
        Error::NotFound(_) | Error::NoFolder => "It is not there any more.",
        Error::Store(_) => "The clips could not be stored. The disk may be full.",
        Error::Stopped => "It was stopped.",
    }
}

pub fn writing_failed(error: &Error) -> &'static str {
    match error {
        Error::Store(_) | Error::Database(_) => "The clips could not be read.",
        _ => "Copyard could not write there. The disk may be full, or the folder protected.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ImportId;

    #[test]
    fn a_file_has_the_day_in_its_name() {
        assert_eq!(file_name(1_798_243_200_000, 180), "Copyard 2026-12-26.zip");
    }

    fn outcome(added: usize, known: usize, skipped: Skipped, end: End) -> Outcome {
        Outcome { import: ImportId(1), added, known, skipped, end }
    }

    #[test]
    fn a_result_names_what_stayed_behind_and_why() {
        let skipped = Skipped { secret: 8, too_large: 1, ..Skipped::default() };
        let some = outcome(4_190, 12, skipped, End::Finished);
        assert_eq!(arrived(&some, "Ditto"), "4,190 clips came in from Ditto");
        assert_eq!(
            stayed_behind(&some),
            "12 were here already. 9 stayed behind: 8 look like passwords, 1 is too large."
        );
        let empty = |empty| Skipped { empty, ..Skipped::default() };
        for (clips, words) in [
            (1, "1 stayed behind because it is empty."),
            (1_200, "1,200 stayed behind because they are empty."),
        ] {
            assert_eq!(stayed_behind(&outcome(5, 0, empty(clips), End::Finished)), words);
        }
        let none = outcome(0, 0, Skipped::default(), End::Finished);
        assert_eq!(
            (arrived(&none, "x.zip").as_str(), &*stayed_behind(&none)),
            ("Nothing came in from x.zip", "")
        );
        assert_eq!(
            arrived(&outcome(0, 3, Skipped::default(), End::Stopped), "Ditto"),
            "Nothing new in Ditto, then you stopped"
        );
    }

    #[test]
    fn a_saved_file_says_what_is_missing_in_it() {
        let mut exported = Exported { bytes: 17 << 20, ..Exported::default() };
        assert_eq!(left_out(&exported), "17 MB");
        exported.secrets = 3;
        assert_eq!(left_out(&exported), "17 MB. 3 clips that look like passwords were left out.");
        exported.broken = 1;
        assert!(left_out(&exported).ends_with("were left out. 1 clip could not be read."));
    }
}
