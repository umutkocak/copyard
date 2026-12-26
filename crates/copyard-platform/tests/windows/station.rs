//! A window station of its own for tests that touch the clipboard.
//!
//! Every window station has its own clipboard, and the station a process belongs to is
//! fixed when it starts. So the test starts itself a second time inside a new station;
//! only that second process copies and pastes. The clipboard of the person at the computer
//! is never read or written.

use std::{process::ExitCode, time::Duration};

use windows::{
    Win32::{
        Foundation::{CloseHandle, GENERIC_ALL, HANDLE, WAIT_OBJECT_0},
        System::{
            Console::{GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE},
            DataExchange::GetClipboardSequenceNumber,
            StationsAndDesktops::{
                CloseDesktop, CloseWindowStation, CreateDesktopW, CreateWindowStationW,
                DESKTOP_CONTROL_FLAGS, GetProcessWindowStation, GetThreadDesktop, GetUserObjectInformationW,
                HDESK, HWINSTA, SetProcessWindowStation, UOI_NAME,
            },
            Threading::{
                CREATE_NO_WINDOW, CreateProcessW, GetCurrentThreadId, GetExitCodeProcess,
                PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOW, TerminateProcess,
                WaitForSingleObject,
            },
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, Result},
};

/// The station every logged-in person works in.
const REAL_STATION: &str = "WinSta0";

const PROBE: &str = "--probe-station";
const RUN: &str = "--inside-station";

/// Runs `tests` inside a window station of their own. `probe` runs there first and must
/// change the clipboard, which proves that this one is not the real one.
pub fn run_isolated(probe: fn(), tests: fn() -> ExitCode) -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        Some(PROBE) => {
            assert_isolated();
            probe();
            ExitCode::SUCCESS
        }
        Some(RUN) => {
            assert_isolated();
            tests()
        }
        _ => match start_inside() {
            Ok(code) => code,
            Err(error) => {
                eprintln!("the tests could not start in a window station of their own: {error}");
                ExitCode::FAILURE
            }
        },
    }
}

fn start_inside() -> Result<ExitCode> {
    let station = Station::create()?;
    // The person at the computer may copy something at the same moment, hence more than one try.
    if !(0..3).any(|_| station.is_isolated()) {
        eprintln!("the window station has no clipboard of its own");
        return Ok(ExitCode::FAILURE);
    }
    let code = station.start(RUN, Duration::from_secs(300))?;
    Ok(ExitCode::from(u8::try_from(code).unwrap_or(1)))
}

/// Stops the program unless it runs inside the station it was started for.
pub fn assert_isolated() {
    let station = unsafe { GetProcessWindowStation() }.expect("a window station");
    let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) }.expect("a desktop");
    let names = (object_name(HANDLE(station.0)), object_name(HANDLE(desktop.0)));
    assert_ne!(names.0, REAL_STATION, "this must not run at the real desktop");
    assert_eq!(format!("{}\\{}", names.0, names.1), expected_name());
}

/// The station and desktop this program was started for.
pub fn expected_name() -> String {
    std::env::args().nth(2).expect("the name of the station")
}

struct Station {
    station: HWINSTA,
    desktop: HDESK,
    /// `station\desktop`, as `CreateProcessW` wants it.
    path: String,
}

impl Station {
    fn create() -> Result<Station> {
        let name = format!("copyard-test-{}", std::process::id());
        unsafe {
            let real = GetProcessWindowStation()?;
            let mut station = CreateWindowStationW(PCWSTR::null(), 0, GENERIC_ALL.0, None)?;
            // Without a name Windows takes that of the login session, and a service such as a
            // build agent may already run in there. Choosing a name takes an administrator.
            if object_name(HANDLE(station.0)) == object_name(HANDLE(real.0)) {
                station = CreateWindowStationW(&HSTRING::from(&name), 0, GENERIC_ALL.0, None)?;
            }
            // A desktop is created in the station the process belongs to.
            SetProcessWindowStation(station)?;
            let desktop = CreateDesktopW(
                &HSTRING::from(&name),
                PCWSTR::null(),
                None,
                DESKTOP_CONTROL_FLAGS(0),
                GENERIC_ALL.0,
                None,
            );
            SetProcessWindowStation(real)?;
            let path = format!("{}\\{name}", object_name(HANDLE(station.0)));
            Ok(Station { station, desktop: desktop?, path })
        }
    }

    /// Whether the real clipboard stays as it is while the probe changes the one in here.
    fn is_isolated(&self) -> bool {
        let before = unsafe { GetClipboardSequenceNumber() };
        let probed = self.start(PROBE, Duration::from_secs(20));
        matches!(probed, Ok(0)) && unsafe { GetClipboardSequenceNumber() } == before
    }

    /// Starts this program again inside the station and returns its exit code.
    fn start(&self, mode: &str, limit: Duration) -> Result<u32> {
        let program = std::env::current_exe()?;
        let filter = std::env::args().skip(1).find(|argument| !argument.starts_with('-')).unwrap_or_default();
        let command = format!("\"{}\" {mode} \"{}\" \"{filter}\"", program.display(), self.path);
        let mut command: Vec<u16> = command.encode_utf16().chain([0]).collect();
        let mut desktop: Vec<u16> = self.path.encode_utf16().chain([0]).collect();
        let mut process = PROCESS_INFORMATION::default();
        unsafe {
            let startup = STARTUPINFOW {
                cb: size_of::<STARTUPINFOW>() as u32,
                lpDesktop: PWSTR(desktop.as_mut_ptr()),
                dwFlags: STARTF_USESTDHANDLES,
                hStdOutput: GetStdHandle(STD_OUTPUT_HANDLE)?,
                hStdError: GetStdHandle(STD_ERROR_HANDLE)?,
                ..Default::default()
            };
            CreateProcessW(
                PCWSTR::null(),
                Some(PWSTR(command.as_mut_ptr())),
                None,
                None,
                true,
                CREATE_NO_WINDOW,
                None,
                PCWSTR::null(),
                &startup,
                &mut process,
            )?;
            let mut code = 1;
            if WaitForSingleObject(process.hProcess, limit.as_millis() as u32) == WAIT_OBJECT_0 {
                GetExitCodeProcess(process.hProcess, &mut code)?;
            } else {
                eprintln!("the tests hang, stopping them");
                TerminateProcess(process.hProcess, code)?;
            }
            CloseHandle(process.hThread)?;
            CloseHandle(process.hProcess)?;
            Ok(code)
        }
    }
}

impl Drop for Station {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseDesktop(self.desktop);
            let _ = CloseWindowStation(self.station);
        }
    }
}

fn object_name(object: HANDLE) -> String {
    let mut name = [0u16; 256];
    let size = size_of_val(&name) as u32;
    unsafe {
        GetUserObjectInformationW(object, UOI_NAME, Some(name.as_mut_ptr().cast()), size, None)
            .expect("the name of a station or desktop");
    }
    let end = name.iter().position(|unit| *unit == 0).unwrap_or(name.len());
    String::from_utf16_lossy(&name[..end])
}
