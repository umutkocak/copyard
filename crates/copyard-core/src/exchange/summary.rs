//! What came in from elsewhere and what was written to a file, in sentences for people.

use std::io;

use super::{End, Error, Exported, Outcome, Progress, Skipped};
use crate::{
    Millis, t, time, tn,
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
        (true, _) => t!("Stopping").into(),
        (false, 0) => before.into(),
        (false, total) => {
            t!("{done} of {all}", done = thousands(short(progress.done)), all = number_of(total))
        }
    }
}

/// What came in, as the headline of the result.
pub fn arrived(outcome: &Outcome, from: &str) -> String {
    let came = match (outcome.added, outcome.known) {
        (0, 0) => t!("Nothing came in from {from}", from),
        (0, _) => t!("Nothing new in {from}", from),
        (added, _) => t!("{clips} came in from {from}", clips = number_of(added), from),
    };
    match &outcome.end {
        End::Finished => came,
        End::Stopped => t!("{result}, then you stopped", result = came),
        End::Failed(_) => t!("{result}, then something went wrong", result = came),
    }
}

/// Why a clip did not come in.
#[derive(Clone, Copy)]
enum Reason {
    Secret,
    TypeOff,
    TooLarge,
    Empty,
    Broken,
}

impl Reason {
    /// As one of several reasons: `8 look like passwords`.
    fn in_list(self, clips: u32) -> String {
        match self {
            Reason::Secret => tn!(clips, "{n} looks like a password", "{n} look like passwords"),
            Reason::TypeOff => {
                tn!(clips, "{n} is of a type you do not keep", "{n} are of types you do not keep")
            }
            Reason::TooLarge => tn!(clips, "{n} is too large", "{n} are too large"),
            Reason::Empty => tn!(clips, "{n} is empty", "{n} are empty"),
            Reason::Broken => tn!(clips, "{n} cannot be read", "{n} cannot be read"),
        }
    }

    /// As the only reason, in a sentence of its own.
    fn alone(self, clips: u32) -> String {
        match self {
            Reason::Secret => tn!(
                clips,
                "{n} stayed behind because it looks like a password.",
                "{n} stayed behind because they look like passwords.",
            ),
            Reason::TypeOff => tn!(
                clips,
                "{n} stayed behind because it is of a type you do not keep.",
                "{n} stayed behind because they are of types you do not keep.",
            ),
            Reason::TooLarge => tn!(
                clips,
                "{n} stayed behind because it is too large.",
                "{n} stayed behind because they are too large.",
            ),
            Reason::Empty => tn!(
                clips,
                "{n} stayed behind because it is empty.",
                "{n} stayed behind because they are empty.",
            ),
            Reason::Broken => tn!(
                clips,
                "{n} stayed behind because it cannot be read.",
                "{n} stayed behind because they cannot be read.",
            ),
        }
    }
}

/// What did not come in, and why. Empty when everything did.
pub fn stayed_behind(outcome: &Outcome) -> String {
    let mut sentences = Vec::new();
    if let End::Failed(error) = &outcome.end {
        sentences.push(reading_failed(error).to_owned());
    }
    if outcome.known > 0 {
        sentences.push(tn!(short(outcome.known), "{n} was here already.", "{n} were here already."));
    }
    let Skipped { empty, type_off, too_large, secret, broken } = outcome.skipped;
    let reasons: Vec<(u32, Reason)> = [
        (secret, Reason::Secret),
        (type_off, Reason::TypeOff),
        (too_large, Reason::TooLarge),
        (empty, Reason::Empty),
        (broken, Reason::Broken),
    ]
    .into_iter()
    .filter(|(clips, _)| *clips > 0)
    .map(|(clips, reason)| (short(clips), reason))
    .collect();
    match reasons[..] {
        [] => {}
        [(clips, reason)] => sentences.push(reason.alone(clips)),
        _ => {
            let reasons: Vec<String> = reasons.iter().map(|(clips, reason)| reason.in_list(*clips)).collect();
            sentences.push(t!(
                "{number} stayed behind: {reasons}.",
                number = thousands(short(outcome.skipped.all())),
                reasons = reasons.join(", "),
            ));
        }
    }
    sentences.join(" ")
}

/// Where the file is worth looking at more than its content: size, and what is not in it.
pub fn left_out(exported: &Exported) -> String {
    let mut words = vec![time::bytes(exported.bytes)];
    if exported.secrets > 0 {
        words.push(tn!(
            short(exported.secrets),
            "{n} clip that looks like a password was left out.",
            "{n} clips that look like passwords were left out.",
        ));
    }
    if exported.broken > 0 {
        words.push(t!("{clips} could not be read.", clips = number_of(exported.broken)));
    }
    // The size alone is no sentence, and a space follows the point of each.
    let (size, rest) = (words.remove(0), words.join(" "));
    if rest.is_empty() { size } else { format!("{size}. {rest}") }
}

pub fn reading_failed(error: &Error) -> &'static str {
    match error {
        Error::Unknown(_) => t!("There are no clips in it that Copyard can read."),
        Error::TooNew => t!("A newer Copyard saved it. Update Copyard to bring it in."),
        Error::Zip(_) => t!("The ZIP file is damaged."),
        Error::Database(_) => t!("The database could not be read. It may be damaged."),
        Error::File(error) if error.kind() == io::ErrorKind::NotFound => t!("It is not there any more."),
        Error::File(_) => t!("It could not be opened."),
        Error::NotFound(_) | Error::NoFolder => t!("It is not there any more."),
        Error::Store(_) => t!("The clips could not be stored. The disk may be full."),
        Error::Stopped => t!("It was stopped."),
    }
}

pub fn writing_failed(error: &Error) -> &'static str {
    match error {
        Error::Store(_) | Error::Database(_) => t!("The clips could not be read."),
        _ => t!("Copyard could not write there. The disk may be full, or the folder protected."),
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
