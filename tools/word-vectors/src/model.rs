//! Reads the source model: a Model2Vec folder with `tokenizer.json` and
//! `model.safetensors`.

use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};
use serde_json::Value;

/// How the tokenizer marks a token that continues a word.
const INSIDE: &str = "##";

pub struct Model {
    /// Tokens with their row, most frequent first: the tokenizer numbers them in the order
    /// it learned them.
    tokens: Vec<(String, usize)>,
    dims: usize,
    rows: Vec<f32>,
}

/// A token without the mark, and the vector it stands for.
pub struct Token<'a> {
    pub text: &'a str,
    pub inside: bool,
    pub vector: &'a [f32],
}

impl Model {
    pub fn read(folder: &Path) -> Result<Model> {
        let (dims, rows) = read_rows(&folder.join("model.safetensors"))?;
        let tokens = read_tokens(&folder.join("tokenizer.json"))?;
        ensure!(
            tokens.iter().all(|(_, row)| (row + 1) * dims <= rows.len()),
            "the tokenizer names more rows than the model has"
        );
        Ok(Model { tokens, dims, rows })
    }

    pub fn tokens(&self) -> impl Iterator<Item = Token<'_>> {
        self.tokens.iter().map(|(token, row)| {
            let text = token.strip_prefix(INSIDE);
            Token {
                text: text.unwrap_or(token),
                inside: text.is_some(),
                vector: &self.rows[row * self.dims..][..self.dims],
            }
        })
    }
}

fn read_tokens(path: &Path) -> Result<Vec<(String, usize)>> {
    let file = fs::read(path).with_context(|| path.display().to_string())?;
    let mut tokenizer: Value = serde_json::from_slice(&file)?;
    let Value::Object(words) = tokenizer["model"]["vocab"].take() else {
        anyhow::bail!("{} has no vocabulary", path.display());
    };
    let mut tokens: Vec<(String, usize)> = words
        .into_iter()
        .map(|(token, row)| {
            Ok((
                token,
                row.as_u64().context("a token without a number")? as usize,
            ))
        })
        .collect::<Result<_>>()?;
    tokens.sort_by_key(|(_, row)| *row);
    Ok(tokens)
}

/// The numbers of the only tensor the model has, one signed byte each.
fn read_rows(path: &Path) -> Result<(usize, Vec<f32>)> {
    let file = fs::read(path).with_context(|| path.display().to_string())?;
    let (size, rest) = file
        .split_first_chunk()
        .context("the model file is empty")?;
    let (header, data) = rest
        .split_at_checked(u64::from_le_bytes(*size) as usize)
        .context("the model file is cut off")?;
    let header: Value = serde_json::from_slice(header)?;
    let tensor = &header["embeddings"];
    ensure!(
        tensor["dtype"] == "I8",
        "expected a tensor of signed bytes called \"embeddings\""
    );
    let size = |axis: usize| tensor["shape"][axis].as_u64().unwrap_or(0) as usize;
    let (rows, dims) = (size(0), size(1));
    ensure!(
        rows * dims == data.len() && dims > 0,
        "the model file is cut off"
    );
    Ok((
        dims,
        data.iter().map(|byte| f32::from(*byte as i8)).collect(),
    ))
}
