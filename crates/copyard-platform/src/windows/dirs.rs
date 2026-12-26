use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};

use windows::Win32::{
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
};

pub fn data() -> PathBuf {
    local_app_data().unwrap_or_else(std::env::temp_dir).join("Copyard")
}

fn local_app_data() -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None)
            .inspect_err(|error| log::error!("Windows does not say where app data goes: {error}"))
            .ok()?;
        let folder = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.0.cast_const().cast()));
        Some(PathBuf::from(folder))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn data_is_in_the_local_folder_of_the_user() {
        let expected = std::path::Path::new(&std::env::var_os("LOCALAPPDATA").unwrap()).join("Copyard");
        assert_eq!(super::data(), expected);
    }
}
