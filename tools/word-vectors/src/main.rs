//! Makes the word-vector table Copyard offers as a download, and measures it.
//!
//! ```text
//! word-vectors build <model folder> <table file>
//! word-vectors measure <table file> <examples.tsv> <texts.tsv>
//! ```
//!
//! The model folder holds `tokenizer.json` and `model.safetensors` of
//! <https://huggingface.co/minishlab/blink-multilingual-64M-int8> (MIT license, see
//! `NOTICE`). The files to measure with hold one `label<TAB>text` per line. The scenarios of
//! the MASSIVE data set suit this: the first table found 59.3 of 100 labels in Turkish and
//! 68.3 in English.

mod measure;
mod model;

use std::{env, fs, path::Path, process::ExitCode};

use anyhow::Result;
use copyard_core::smart::{Piece, WordVectors};
use model::Model;

/// The letters of Turkish, with the circumflexes of older words, and of English. A piece
/// with any other sign belongs to another language.
const LETTERS: &str = "abcçdefgğhıijklmnoöpqrsştuüvwxyzâîû0123456789";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments[..] {
        ["build", model, table] => build(model.as_ref(), table.as_ref()),
        ["measure", table, examples, texts] => {
            measure(table.as_ref(), examples.as_ref(), texts.as_ref())
        }
        _ => {
            eprintln!("word-vectors build <model folder> <table file>");
            eprintln!("word-vectors measure <table file> <examples.tsv> <texts.tsv>");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn build(folder: &Path, target: &Path) -> Result<()> {
    let model = Model::read(folder)?;
    let pieces: Vec<Piece> = model
        .tokens()
        .filter(|token| token.text.chars().all(|c| LETTERS.contains(c)))
        .map(|token| Piece {
            text: token.text,
            inside: token.inside,
            vector: token.vector,
        })
        .collect();
    let table = WordVectors::encode(&pieces)?;
    println!("{} rows, {} bytes", pieces.len(), table.len());
    fs::write(target, &table)?;
    WordVectors::from_bytes(table)?;
    Ok(())
}

fn measure(table: &Path, examples: &Path, texts: &Path) -> Result<()> {
    let table = WordVectors::load(table)?;
    let right = measure::accuracy(&table, &measure::read(examples)?, &measure::read(texts)?);
    println!("{right:.1} of 100 texts find their label");
    Ok(())
}
