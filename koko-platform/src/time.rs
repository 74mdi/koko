//! Local time, for display only.
//!
//! Message times are stored and sent in UTC, and that does not change. What a person reads is a clock on their own
//! wall, so the desktop needs the offset between UTC and the machine's zone *at the instant being drawn* - not the
//! offset now, applied to everything. That difference is visible where a zone changes its offset mid-year: Morocco
//! is UTC+1 and drops to UTC+0 for Ramadan, so a message from February and a message from March are an hour apart in
//! the same conversation. Asking the zone database for the offset at each instant gets both right.

/// Seconds to add to a UTC instant to get the machine's local time at that instant.
///
/// Positive east of Greenwich, negative west, and it is the offset in force at `ms`, so two calls with two instants
/// either side of a zone change give two different answers.
#[cfg(unix)]
pub fn local_offset_seconds(ms: i64) -> i64 {
    // localtime_r, not localtime: it takes the destination and does not hand back a shared buffer.
    let t = (ms.div_euclid(1000)) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { libc::localtime_r(&t, &mut tm) };
    if ok.is_null() {
        return 0;
    }
    tm.tm_gmtoff as i64
}

/// Seconds to add to a UTC instant to get the machine's local time at that instant.
///
/// Windows has no `gmtoff`: the offset comes from asking the system to convert the instant into local time and
/// taking the difference between the two, which is the offset the system has in force at that instant.
#[cfg(windows)]
pub fn local_offset_seconds(ms: i64) -> i64 {
    // SYSTEMTIME lives in Foundation in windows-sys, not in Time - the first version of this imported it from Time
    // and the windows job in ci said so, which is the whole reason that job exists.
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime};

    // FILETIME counts 100-nanosecond ticks from 1601-01-01; Unix time counts seconds from 1970-01-01.
    const EPOCH_DIFFERENCE_SECONDS: i64 = 11_644_473_600;
    let ticks = (ms.div_euclid(1000) + EPOCH_DIFFERENCE_SECONDS) * 10_000_000 + (ms.rem_euclid(1000)) * 10_000;
    let utc_ft = FILETIME { dwLowDateTime: (ticks as u64 & 0xffff_ffff) as u32, dwHighDateTime: ((ticks as u64) >> 32) as u32 };
    let mut utc_st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    if unsafe { FileTimeToSystemTime(&utc_ft, &mut utc_st) } == 0 {
        return 0;
    }
    let mut local_st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc_st, &mut local_st) } == 0 {
        return 0;
    }
    let mut local_ft: FILETIME = unsafe { std::mem::zeroed() };
    if unsafe { SystemTimeToFileTime(&local_st, &mut local_ft) } == 0 {
        return 0;
    }
    let local_ticks = (((local_ft.dwHighDateTime as u64) << 32) | local_ft.dwLowDateTime as u64) as i64;
    (local_ticks - ticks) / 10_000_000
}

/// Any other platform: UTC, said out loud rather than guessed at.
#[cfg(not(any(unix, windows)))]
pub fn local_offset_seconds(_ms: i64) -> i64 {
    0
}

#[cfg(test)]
mod tests {
    use super::local_offset_seconds;

    /// Only meaningful when the process is running in the zone it names, so it says so and skips otherwise. Run it
    /// with `TZ=Africa/Casablanca cargo test -p koko-platform`.
    #[test]
    fn casablanca_changes_offset_between_february_and_march() {
        if std::env::var("TZ").as_deref() != Ok("Africa/Casablanca") {
            eprintln!("skipped: run with TZ=Africa/Casablanca to check the zone's own offset changes");
            return;
        }
        // Morocco is UTC+1, and drops to UTC+0 for Ramadan: 2026-02-10 is +1, 2026-03-01 is +0.
        assert_eq!(local_offset_seconds(1_770_724_800_000), 3600, "2026-02-10T12:00Z is UTC+1 in Casablanca");
        assert_eq!(local_offset_seconds(1_772_366_400_000), 0, "2026-03-01T12:00Z is UTC+0 in Casablanca");
        // And back again after Ramadan.
        assert_eq!(local_offset_seconds(1_780_315_200_000), 3600, "2026-06-01T12:00Z is UTC+1 in Casablanca");
    }
}
