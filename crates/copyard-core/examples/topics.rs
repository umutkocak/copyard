//! How often the groups that make themselves are right:
//! `cargo run --package copyard-core --example topics -- <examples.jsonl> [all]`.
//!
//! Every line is a clip with the topic a person would give it. With `all`, what went wrong is listed.

use std::{collections::BTreeMap, env, fs};

use copyard_core::{
    Kind,
    topics::{About, Knowledge, Topic},
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Example {
    topic: String,
    lang: String,
    kind: String,
    app: String,
    site: String,
    text: String,
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let file = fs::read_to_string(&arguments[0]).expect("a file with examples");
    let lists_all = arguments.iter().any(|argument| argument == "all");
    let (mut by_language, mut by_topic) = (BTreeMap::new(), BTreeMap::new());
    let (mut right, mut wrong, mut missed, mut calm, mut nones) = (0, 0, 0, 0, 0);
    let knowledge = Knowledge::load();
    for line in file.lines().filter(|line| !line.trim().is_empty()) {
        let example: Example = serde_json::from_str(line).expect("an example");
        let kind = Kind::ALL.into_iter().find(|kind| kind.label().eq_ignore_ascii_case(&example.kind));
        let page = format!("https://{}/", example.site);
        let found = knowledge.topic(&About {
            kind: kind.unwrap_or(Kind::Text),
            text: &example.text,
            app: Some(&example.app),
            page: (!example.site.is_empty()).then_some(&page),
        });
        let name = found.map_or("none".to_owned(), |topic: Topic| format!("{topic:?}").to_lowercase());
        let is_right = name == example.topic;
        match (example.topic.as_str(), is_right, found) {
            ("none", true, _) => calm += 1,
            (_, true, _) => right += 1,
            (_, false, None) => missed += 1,
            (_, false, Some(_)) => wrong += 1,
        }
        nones += i32::from(example.topic == "none");
        for (map, key) in [(&mut by_language, &example.lang), (&mut by_topic, &example.topic)] {
            let (good, all) = map.entry(key.clone()).or_insert((0, 0));
            *good += i32::from(is_right);
            *all += 1;
        }
        if lists_all && !is_right {
            let start: String = example.text.chars().take(90).collect();
            println!(
                "{} -> {name} | {} | {} {} | {start:?}",
                example.topic, example.lang, example.app, example.site
            );
        }
    }
    let shown = right + wrong;
    println!(
        "in the right group {right}, in a wrong one {wrong}, not found {missed}, rightly left out {calm} of {nones}"
    );
    println!("of what is in a group, {:.0} % is right", 100. * f64::from(right) / f64::from(shown.max(1)));
    println!("{by_language:?}\n{by_topic:?}");
}
