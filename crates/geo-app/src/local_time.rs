//! The time zone of the system, for `GetTime`.

/// How many seconds local time is ahead of UTC at a Unix time; 0 where the
/// system does not say.
#[cfg(unix)]
fn offset(seconds: i64) -> i32 {
    // `time_t` has 32 bits on some systems
    #[allow(clippy::useless_conversion, irrefutable_let_patterns)]
    let Ok(time) = libc::time_t::try_from(seconds) else {
        return 0;
    };
    let mut local = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: both pointers are valid for the call, and the structure is
    // read only when the call has filled it.
    let offset = unsafe {
        if libc::localtime_r(&time, local.as_mut_ptr()).is_null() {
            return 0;
        }
        local.assume_init().tm_gmtoff
    };
    i32::try_from(offset).unwrap_or(0)
}

/// Windows has no such call in the standard library: the time is UTC.
#[cfg(not(unix))]
fn offset(_seconds: i64) -> i32 {
    0
}

/// Gives the zone to the script commands.
pub fn install() {
    geo_app_core::workbench::set_local_offset(offset);
}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn the_offset_is_one_of_a_time_zone() {
        for at in [0, 1_709_211_845, 1_720_000_000, i64::MAX] {
            let offset = super::offset(at);
            assert!(offset.abs() <= 15 * 3600, "{offset}");
        }
    }
}
