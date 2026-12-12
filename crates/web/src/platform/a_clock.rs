//! Local time zone, for grouping timestamps by the user's calendar day.

/// Offset of local time from UTC, in seconds (UTC+7 is `25200`).
pub fn utc_offset_seconds() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        // getTimezoneOffset is minutes *behind* UTC, so UTC+7 gives -420.
        -(js_sys::Date::new_0().get_timezone_offset() as i64) * 60
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}
