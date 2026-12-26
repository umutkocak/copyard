//! The local time zone and the way the user writes the time.

use copyard_core::Millis;

/// Minutes to add to UTC to get the local time at a given moment, with the daylight saving
/// rules of that day.
#[cfg(windows)]
pub fn utc_offset_minutes_at(at: Millis) -> i32 {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx},
    };

    /// 100 ns steps between 1601, where Windows starts to count, and 1970.
    const EPOCH: i64 = 116_444_736_000_000_000;
    const STEPS_PER_MINUTE: i64 = 60 * 10_000_000;

    let steps = |time: FILETIME| i64::from(time.dwHighDateTime) << 32 | i64::from(time.dwLowDateTime);
    let Some(utc) = at.checked_mul(10_000).and_then(|at| at.checked_add(EPOCH)).filter(|at| *at >= 0) else {
        return 0;
    };
    let utc_time = FILETIME { dwLowDateTime: utc as u32, dwHighDateTime: (utc >> 32) as u32 };
    let (mut utc_parts, mut local_parts, mut local_time) =
        (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
    // SAFETY: every pointer is to a value that lives through the calls.
    let converted = unsafe {
        FileTimeToSystemTime(&utc_time, &mut utc_parts)
            .and_then(|()| SystemTimeToTzSpecificLocalTimeEx(None, &utc_parts, &mut local_parts))
            .and_then(|()| SystemTimeToFileTime(&local_parts, &mut local_time))
    };
    match converted {
        // The parts have no fractions below a millisecond, so round.
        Ok(()) => ((steps(local_time) - utc + STEPS_PER_MINUTE / 2).div_euclid(STEPS_PER_MINUTE)) as i32,
        Err(_) => 0,
    }
}

#[cfg(unix)]
pub fn utc_offset_minutes_at(at: Millis) -> i32 {
    let seconds = at.div_euclid(1_000) as libc::time_t;
    // SAFETY: `tm` is plain data, and both pointers are to values that live through the call.
    let local = unsafe {
        let mut local = std::mem::zeroed::<libc::tm>();
        if libc::localtime_r(&seconds, &mut local).is_null() {
            return 0;
        }
        local
    };
    (local.tm_gmtoff / 60) as i32
}

/// Whether the user writes `14:36` and not `2:36 PM`.
#[cfg(windows)]
pub fn is_24_hour() -> bool {
    use windows::{
        Win32::Globalization::{GetLocaleInfoEx, LOCALE_ITIME},
        core::PCWSTR,
    };
    let mut answer = [0u16; 4];
    // SAFETY: a null name stands for the user's own locale.
    let length = unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_ITIME, Some(&mut answer)) };
    length == 0 || answer[0] == u16::from(b'1')
}

/// Whether the user writes `14:36` and not `2:36 PM`.
#[cfg(target_os = "macos")]
pub fn is_24_hour() -> bool {
    use std::{
        sync::{Mutex, PoisonError},
        time::{Duration, Instant},
    };

    use objc2::rc::autoreleasepool;
    use objc2_foundation::{NSDateFormatter, NSLocale, NSString};

    /// This is asked for every clip that is drawn, and hardly ever changes.
    const GOOD_FOR: Duration = Duration::from_secs(10);
    static KNOWN: Mutex<Option<(Instant, bool)>> = Mutex::new(None);

    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((since, answer)) = *known
        && since.elapsed() < GOOD_FOR
    {
        return answer;
    }
    let answer = autoreleasepool(|_| {
        // "j" stands for the hour the way this user writes it.
        let (hour, locale) = (NSString::from_str("j"), NSLocale::currentLocale());
        let format = NSDateFormatter::dateFormatFromTemplate_options_locale(&hour, 0, Some(&locale));
        format.is_none_or(|format| counts_to_24(&format.to_string()))
    });
    *known = Some((Instant::now(), answer));
    answer
}

/// Whether macOS writes the hours of a day from 0 to 23 with this format. AM and PM belong to
/// "h" and "K".
#[cfg(any(target_os = "macos", test))]
fn counts_to_24(format: &str) -> bool {
    format.contains(['H', 'k'])
}

/// Whether the user writes `14:36` and not `2:36 PM`.
#[cfg(target_os = "linux")]
pub fn is_24_hour() -> bool {
    const TWELVE_HOURS: [&str; 7] = ["en_US", "en_CA", "en_AU", "en_NZ", "en_PH", "en_IN", "es_MX"];
    let locale = ["LC_ALL", "LC_TIME", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
    locale.is_none_or(|locale| !TWELVE_HOURS.iter().any(|name| locale.starts_with(name)))
}

#[cfg(test)]
mod tests {
    use super::{counts_to_24, utc_offset_minutes_at};

    #[test]
    fn offsets_are_real_ones() {
        // Winter and summer 2026, from Baker Island to Kiribati, in quarter hours.
        for at in [1_767_225_600_000, 1_782_864_000_000] {
            let offset = utc_offset_minutes_at(at);
            assert!((-12 * 60..=14 * 60).contains(&offset), "{offset}");
            assert_eq!(offset % 15, 0);
        }
    }

    /// Unix knows a local time long before there were clocks.
    #[test]
    fn impossible_times_do_no_harm() {
        for at in [i64::MIN, i64::MAX] {
            let offset = utc_offset_minutes_at(at);
            assert!((-16 * 60..=16 * 60).contains(&offset), "{offset}");
        }
    }

    #[test]
    fn formats_of_macos_tell_how_hours_are_counted() {
        for format in ["HH", "H", "HH 'Uhr'", "HH 'h'"] {
            assert!(counts_to_24(format), "{format}");
        }
        for format in ["h a", "h\u{202f}a", "ah時", "Bh"] {
            assert!(!counts_to_24(format), "{format}");
        }
    }
}
