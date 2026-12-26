//! Learns from filed clips. It keeps sums per group, so a clip can be added in no time and
//! taken out again as if it had never been there.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use super::{Features, WordVectors, evidence::labels, words::Words};
use crate::{ClipId, GroupId};

/// The newest clips of a group that count. More would not change the picture, only cost
/// memory.
const MAX_CLIPS: usize = 200;

/// Words that count per group. Groups of long texts reach this first.
const MAX_WORDS: usize = 2_000;

/// Learns from filed clips, in memory. The app fills it at start from
/// [`crate::Store::samples`] and keeps it up to date.
#[derive(Default)]
pub struct Learner {
    pub(super) clips: BTreeMap<ClipId, Filed>,
    pub(super) groups: BTreeMap<GroupId, Group>,
    /// How much of each group has a key: a word, an app, a site or a kind.
    shares: BTreeMap<(u32, GroupId), Share>,
    vectors: Option<Arc<WordVectors>>,
}

/// What is kept of a clip, to take it out of its group again.
pub(super) struct Filed {
    group: GroupId,
    /// Keys of its kind, app and sites.
    labels: Vec<u32>,
    words: Box<str>,
}

#[derive(Default)]
pub(super) struct Group {
    pub clips: BTreeSet<ClipId>,
    word_count: usize,
    pub words: Center,
    pub meaning: Center,
    /// Sum of the vectors of its clips.
    pub direction: Vec<f32>,
}

/// The middle of a group: the sum of its clips, each one a vector of length one.
#[derive(Clone, Copy, Default)]
pub(super) struct Center {
    pub clips: usize,
    /// Squared length of the sum. The longer it is, the more alike the clips are.
    pub square: f64,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Share {
    pub clips: u32,
    /// The sum of what this key has in the vectors of the clips.
    pub weight: f32,
}

impl Learner {
    pub fn new() -> Learner {
        Learner::default()
    }

    /// Files `id` under `group`; a clip that was elsewhere moves.
    pub fn learn(&mut self, id: ClipId, group: GroupId, features: Features) {
        self.forget(id);
        let words = features.words.text().into();
        let filed = Filed { group, labels: labels(&features).collect(), words };
        self.count(&filed, &features.words, 1);
        self.clips.insert(id, filed);
        self.groups.entry(group).or_default().clips.insert(id);
        while let Some(oldest) = self.groups.get(&group).and_then(Group::surplus) {
            self.forget(oldest);
        }
    }

    pub fn forget(&mut self, id: ClipId) {
        let Some(filed) = self.clips.remove(&id) else {
            return;
        };
        self.count(&filed, &Words::read(&filed.words, false), -1);
        if let Some(group) = self.groups.get_mut(&filed.group) {
            group.clips.remove(&id);
            if group.clips.is_empty() {
                self.groups.remove(&filed.group);
            }
        }
    }

    pub fn forget_group(&mut self, group: GroupId) {
        self.clips.retain(|_, filed| filed.group != group);
        self.shares.retain(|(_, owner), _| *owner != group);
        self.groups.remove(&group);
    }

    /// Adds or removes the word vectors. Known clips are compared again with them.
    pub fn set_vectors(&mut self, vectors: Option<Arc<WordVectors>>) {
        self.vectors = vectors;
        for group in self.groups.values_mut() {
            group.meaning = Center::default();
            group.direction = Vec::new();
        }
        for filed in self.clips.values() {
            let vector = self.embed(&filed.words);
            if let (Some(vector), Some(group)) = (vector, self.groups.get_mut(&filed.group)) {
                group.count_meaning(&vector, 1);
            }
        }
    }

    pub(super) fn embed(&self, words: &str) -> Option<Vec<f32>> {
        self.vectors.as_ref()?.embed(words)
    }

    /// The groups that have a key, with how much of it.
    pub(super) fn holders(&self, key: u32) -> impl Iterator<Item = (GroupId, Share)> {
        let everyone = (key, GroupId(i64::MIN))..=(key, GroupId(i64::MAX));
        self.shares.range(everyone).map(|((_, group), share)| (*group, *share))
    }

    /// Adds a clip to the sums of its group (`change` 1) or takes it out (`change` -1).
    fn count(&mut self, filed: &Filed, words: &Words, change: isize) {
        for label in &filed.labels {
            self.count_key((*label, filed.group), 0.0, change);
        }
        let keys = words.keys();
        let entry = 1.0 / (keys.len().max(1) as f32).sqrt();
        let mut overlap = 0.0;
        for key in &keys {
            let before = self.count_key((*key, filed.group), entry, change);
            overlap += f64::from(before * entry);
        }
        let vector = self.embed(words.text());
        let group = self.groups.entry(filed.group).or_default();
        if !keys.is_empty() {
            group.words.count(overlap, change);
            group.word_count = group.word_count.saturating_add_signed(change * words.list().len() as isize);
        }
        if let Some(vector) = vector {
            group.count_meaning(&vector, change);
        }
    }

    /// Returns the weight the key had before.
    fn count_key(&mut self, key: (u32, GroupId), entry: f32, change: isize) -> f32 {
        let share = self.shares.entry(key).or_default();
        let before = share.weight;
        share.clips = share.clips.saturating_add_signed(change as i32);
        share.weight += change as f32 * entry;
        if share.clips == 0 {
            self.shares.remove(&key);
        }
        before
    }
}

impl Group {
    fn count_meaning(&mut self, vector: &[f32], change: isize) {
        self.direction.resize(vector.len(), 0.0);
        let mut overlap = 0.0;
        for (sum, value) in self.direction.iter_mut().zip(vector) {
            overlap += f64::from(*sum * value);
            *sum += change as f32 * value;
        }
        self.meaning.count(overlap, change);
    }

    /// The oldest clip, when the group has more than it needs.
    fn surplus(&self) -> Option<ClipId> {
        let full = self.clips.len() > MAX_CLIPS || self.word_count > MAX_WORDS;
        self.clips.first().copied().filter(|_| full && self.clips.len() > 1)
    }
}

impl Center {
    /// `overlap` is the product of the clip and the sum as it was before.
    fn count(&mut self, overlap: f64, change: isize) {
        self.clips = self.clips.saturating_add_signed(change);
        self.square = (self.square + change as f64 * 2.0 * overlap + 1.0).max(0.0);
    }

    /// How close a clip of the group is to the rest of it on average, from 0 to 1. As long
    /// as there are few pairs of clips to compare, `usual` for a pair counts as well.
    pub fn unity(&self, usual: f64) -> f64 {
        const USUAL_PAIRS: f64 = 6.0;
        let clips = self.clips.max(2) as f64;
        let pairs = clips * (clips - 1.0);
        let known = (self.square - self.clips as f64).max(0.0);
        let pair = (known + USUAL_PAIRS * usual) / (pairs + USUAL_PAIRS);
        pair * ((clips - 1.0) / (1.0 + (clips - 2.0) * pair)).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, smart::Piece};

    const WORK: GroupId = GroupId(1);
    const HOME: GroupId = GroupId(2);

    fn clip(text: &str) -> Features {
        let url = "https://mail.example.com/inbox";
        Features::new(Kind::Text, text, Some("mail.exe"), Some(url))
    }

    fn learner(clips: &[(i64, GroupId, &str)]) -> Learner {
        let mut learner = Learner::new();
        for (id, group, text) in clips {
            learner.learn(ClipId(*id), *group, clip(text));
        }
        learner
    }

    /// Everything the learner knows: what has to be the same, and sums that collect tiny
    /// errors.
    fn state(learner: &Learner) -> (Vec<String>, Vec<f64>) {
        let (mut facts, mut sums) = (Vec::new(), Vec::new());
        for ((key, group), share) in &learner.shares {
            facts.push(format!("{key} {group:?} {}", share.clips));
            sums.push(f64::from(share.weight));
        }
        for (id, group) in &learner.groups {
            let counts = (group.word_count, group.words.clips, group.meaning.clips);
            facts.push(format!("{id:?} {:?} {counts:?}", group.clips));
            sums.extend([group.words.square, group.meaning.square]);
            sums.extend(group.direction.iter().map(|sum| f64::from(*sum)));
        }
        let clip = |(id, filed): (&ClipId, &Filed)| format!("{id:?} {}", filed.words);
        facts.extend(learner.clips.iter().map(clip));
        (facts, sums)
    }

    #[track_caller]
    fn assert_same(one: &Learner, other: &Learner) {
        let ((facts, sums), (other_facts, other_sums)) = (state(one), state(other));
        assert_eq!(facts, other_facts);
        assert_eq!(sums.len(), other_sums.len());
        for (sum, other) in sums.iter().zip(&other_sums) {
            assert!((sum - other).abs() < 1e-3, "{sum} {other}");
        }
    }

    fn vectors() -> Arc<WordVectors> {
        let rows = [("invoice", [9.0, 0.0]), ("fatura", [8.0, 1.0]), ("soup", [0.0, 9.0])];
        let pieces = rows.each_ref().map(|(text, vector)| Piece { text, inside: false, vector });
        Arc::new(WordVectors::from_bytes(WordVectors::encode(&pieces).unwrap()).unwrap())
    }

    #[test]
    fn a_moved_clip_leaves_nothing_behind() {
        let moved = learner(&[
            (1, WORK, "invoice for hosting"),
            (2, HOME, "soup recipe"),
            (1, HOME, "invoice for hosting"),
        ]);
        let direct = learner(&[(2, HOME, "soup recipe"), (1, HOME, "invoice for hosting")]);
        assert_same(&moved, &direct);
    }

    #[test]
    fn a_clip_learned_again_counts_once() {
        let twice = learner(&[(1, WORK, "old invoice"), (1, WORK, "new invoice")]);
        assert_same(&twice, &learner(&[(1, WORK, "new invoice")]));
    }

    #[test]
    fn a_forgotten_clip_leaves_nothing_behind() {
        let kept = [(1, WORK, "invoice for hosting"), (2, WORK, "hosting"), (3, HOME, "soup")];
        let mut with_more = learner(&kept);
        with_more.set_vectors(Some(vectors()));
        for id in 10..60 {
            with_more.learn(ClipId(id), WORK, clip(&format!("invoice soup word{id}")));
        }
        for id in 10..60 {
            with_more.forget(ClipId(id));
        }
        let mut without = learner(&kept);
        without.set_vectors(Some(vectors()));
        assert_same(&with_more, &without);

        for id in 1..=3 {
            with_more.forget(ClipId(id));
        }
        assert_same(&with_more, &Learner::new());
    }

    #[test]
    fn a_forgotten_group_leaves_nothing_behind() {
        let mut both = learner(&[(1, WORK, "invoice"), (2, HOME, "soup invoice"), (3, WORK, "hi")]);
        both.forget_group(WORK);
        assert_same(&both, &learner(&[(2, HOME, "soup invoice")]));
        both.forget_group(HOME);
        assert_same(&both, &Learner::new());
    }

    #[test]
    fn forgetting_something_unknown_does_nothing() {
        let clips = [(1, WORK, "invoice")];
        let mut unchanged = learner(&clips);
        unchanged.forget(ClipId(2));
        unchanged.forget_group(HOME);
        assert_same(&unchanged, &learner(&clips));
    }

    #[test]
    fn the_order_of_learning_does_not_matter() {
        let texts: Vec<String> = (0..450).map(|n| format!("invoice{} soup{}", n % 7, n % 31)).collect();
        let texts = texts.iter().map(String::as_str);
        let mut clips: Vec<(i64, GroupId, &str)> =
            (0..).zip(texts).map(|(id, text)| (id, GroupId(id % 2), text)).collect();
        let forwards = learner(&clips);
        clips.reverse();
        assert_same(&learner(&clips), &forwards);
    }

    #[test]
    fn only_the_newest_clips_of_a_group_count() {
        let mut learner = Learner::new();
        for id in (0..300).rev() {
            learner.learn(ClipId(id), WORK, clip("invoice"));
        }
        learner.learn(ClipId(5), HOME, clip("soup"));
        assert_eq!(learner.groups[&WORK].clips.len(), MAX_CLIPS);
        assert_eq!(learner.groups[&WORK].clips.first(), Some(&ClipId(100)));
        assert_eq!(learner.clips.len(), MAX_CLIPS + 1);
    }

    #[test]
    fn a_group_of_long_texts_stays_small() {
        let mut learner = Learner::new();
        for id in 0..100 {
            let words = (0..500).map(|n| format!("{}{} ", ['a', 'b', 'c'][n % 3], 100_000 + n + id));
            learner.learn(ClipId(id as i64), WORK, clip(&words.collect::<String>()));
        }
        assert!(learner.groups[&WORK].word_count <= MAX_WORDS);
        assert!(learner.groups[&WORK].clips.len() >= 20);
    }

    #[test]
    fn vectors_can_come_and_go() {
        let clips = [(1, WORK, "invoice"), (2, WORK, "fatura"), (3, HOME, "soup"), (4, HOME, "?")];
        let mut late = learner(&clips);
        late.set_vectors(Some(vectors()));
        let mut early = Learner::new();
        early.set_vectors(Some(vectors()));
        for (id, group, text) in clips {
            early.learn(ClipId(id), group, clip(text));
        }
        assert_same(&late, &early);
        assert_eq!(late.groups[&WORK].meaning.clips, 2);
        assert_eq!(late.groups[&HOME].meaning.clips, 1);

        late.set_vectors(None);
        assert_same(&late, &learner(&clips));
    }
}
