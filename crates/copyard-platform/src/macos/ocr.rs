//! Text recognition with the Vision framework.

use objc2::{AllocAnyThread, rc::autoreleasepool};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSLocale, NSString};
use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel};

use super::languages;
use crate::{Error, Result};

/// Every macOS that can run Copyard has it.
pub fn is_available() -> bool {
    true
}

pub fn recognize(png: &[u8]) -> Result<String> {
    autoreleasepool(|_| {
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setUsesLanguageCorrection(true);
        set_languages(&request);

        let picture = NSData::with_bytes(png);
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &picture,
            &NSDictionary::new(),
        );
        let requests: [&VNRequest; 1] = [&request];
        handler.performRequests_error(&NSArray::from_slice(&requests)).map_err(|error| failed(&error))?;

        let lines = request.results().map(|lines| lines.to_vec()).unwrap_or_default();
        let lines = lines.iter().filter_map(|line| line.topCandidates(1).firstObject());
        Ok(lines.map(|text| text.string().to_string()).collect::<Vec<_>>().join("\n"))
    })
}

/// Without this only English is recognised, and other letters turn into similar ones.
fn set_languages(request: &VNRecognizeTextRequest) {
    // SAFETY: only asks for a list of names.
    let supported = unsafe { request.supportedRecognitionLanguagesAndReturnError() };
    let supported = match supported {
        Ok(supported) => names(&supported),
        Err(error) => return log::warn!("{}", failed(&error)),
    };
    let chosen = languages::choose(&names(&NSLocale::preferredLanguages()), &supported);
    let chosen: Vec<_> = chosen.iter().map(|name| NSString::from_str(name)).collect();
    if !chosen.is_empty() {
        request.setRecognitionLanguages(&NSArray::from_retained_slice(&chosen));
    }
}

fn names(list: &NSArray<NSString>) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

fn failed(error: &NSError) -> Error {
    Error::System(format!("the text could not be read: {}", error.localizedDescription()))
}
