//! What goes on the clipboard when clips are pasted.

use copyard_core::{ClipId, Format, Payload, t, transform::TransformError};

use crate::{model::Model, request::Form};

#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("{0}")]
    Store(#[from] copyard_core::StoreError),
    #[error("{0}")]
    Transform(#[from] TransformError),
    #[error("{}", t!("There is no text to paste"))]
    NoText,
}

/// The formats to offer for `clips`. Several clips become one text with a line each, or one
/// list of files when all of them are files.
pub fn payloads(clips: &[ClipId], form: Form, model: &Model) -> Result<Vec<Payload>, ContentError> {
    if let (Form::Original, [clip]) = (form, clips) {
        return Ok(model.payloads(*clip)?);
    }
    if form == Form::Original
        && let Some(files) = files(clips, model)
    {
        return Ok(files);
    }
    let text = text(clips, model)?;
    let text = match form {
        Form::Changed(transform) => transform.apply(&text)?,
        _ => text,
    };
    Ok(vec![Payload::text(&text)])
}

/// The text of the clips, a line each. Clips without text are left out.
pub fn text(clips: &[ClipId], model: &Model) -> Result<String, ContentError> {
    let mut texts = Vec::with_capacity(clips.len());
    for clip in clips {
        texts.push(model.text(*clip)?);
    }
    texts.retain(|text| !text.is_empty());
    if texts.is_empty() { Err(ContentError::NoText) } else { Ok(texts.join("\n")) }
}

fn files(clips: &[ClipId], model: &Model) -> Option<Vec<Payload>> {
    let mut paths = Vec::new();
    for clip in clips {
        let detail = model.detail(*clip).filter(|detail| !detail.files.is_empty())?;
        paths.extend(detail.files);
    }
    let list = paths.join("\n");
    Some(vec![Payload::new(Format::Files, list.as_bytes()), Payload::text(&list)])
}
