//! What another process is and what it is allowed to do.

use windows::{
    Win32::{
        Foundation::{ERROR_SUCCESS, HANDLE, HWND},
        Security::{
            GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
            TOKEN_QUERY, TokenIntegrityLevel,
        },
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    },
    core::{Owned, PWSTR},
};

/// The process that made a window.
pub fn id_of_window(window: HWND) -> Option<u32> {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    (process != 0).then_some(process)
}

pub struct Process(Owned<HANDLE>);

impl Process {
    pub fn open(id: u32) -> Option<Process> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
            Some(Process(Owned::new(handle)))
        }
    }

    /// The full path of the executable.
    pub fn path(&self) -> Option<String> {
        // The longest path Windows supports.
        let mut buffer = vec![0u16; 32_768];
        let mut length = buffer.len() as u32;
        unsafe {
            QueryFullProcessImageNameW(*self.0, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length)
                .ok()?;
        }
        Some(String::from_utf16_lossy(&buffer[..length as usize]))
    }

    /// The identity of a packaged app (from the Store or an MSIX). Other programs have none.
    pub fn package_app_id(&self) -> Option<String> {
        // Longer than APPLICATION_USER_MODEL_ID_MAX_LENGTH, 130.
        let mut buffer = [0u16; 256];
        let mut length = buffer.len() as u32;
        let status =
            unsafe { GetApplicationUserModelId(*self.0, &mut length, Some(PWSTR(buffer.as_mut_ptr()))) };
        // The length includes the terminating zero.
        let length = (length as usize).checked_sub(1)?;
        (status == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buffer[..length]))
    }

    /// Whether this process runs with more rights than Copyard, so that Windows drops the
    /// input Copyard sends to it.
    pub fn is_above_us(&self) -> bool {
        // Windows does not let a normal process look into one that has more rights.
        match (integrity(*self.0), integrity(unsafe { GetCurrentProcess() })) {
            (Some(theirs), Some(ours)) => theirs > ours,
            (None, Some(_)) => true,
            (_, None) => false,
        }
    }
}

/// The integrity level: 0x2000 for normal programs, 0x3000 for those run as administrator.
fn integrity(process: HANDLE) -> Option<u32> {
    // Room for the label and the SID behind it.
    let mut buffer = [0u64; 16];
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let token = Owned::new(token);
        let mut length = 0;
        let size = size_of_val(&buffer) as u32;
        let label = buffer.as_mut_ptr();
        GetTokenInformation(*token, TokenIntegrityLevel, Some(label.cast()), size, &mut length).ok()?;
        let sid = (*label.cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let last = (*GetSidSubAuthorityCount(sid)).checked_sub(1)?;
        Some(*GetSidSubAuthority(sid, u32::from(last)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_our_own_process() {
        let process = Process::open(std::process::id()).unwrap();
        let path = std::env::current_exe().unwrap();
        assert_eq!(process.path().unwrap().to_lowercase(), path.to_str().unwrap().to_lowercase());
        assert_eq!(process.package_app_id(), None);
        assert!(!process.is_above_us());
    }

    #[test]
    fn a_missing_process_is_none() {
        // Process ids are multiples of four, so this one never exists.
        assert!(Process::open(u32::MAX).is_none());
    }
}
