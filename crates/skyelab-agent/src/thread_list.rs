//! The flat thread list's text: the phone's date sections under Pinned and Working (the desktop lists one list, as
//! T3 does), and a reply cut to one plain preview line shared by both.

/// The date sections under Pinned and Working, T3's and Synara's: indexes [`day_bucket`] returns.
pub const DAYS: [&str; 4] = ["Today", "Yesterday", "Previous 7 days", "Older"];

/// Which of [`DAYS`] a thread last changed in, given where today, yesterday and the 7-day window start (local
/// midnights, ms since the epoch; see [`day_starts`]).
pub fn day_bucket(starts: [i64; 3], updated_ms: i64) -> usize {
    starts
        .iter()
        .position(|&start| updated_ms >= start)
        .unwrap_or(3)
}

/// Local midnight today, yesterday and six days before today, in ms since the epoch: each its own local midnight, so
/// a daylight-saving change doesn't shift a section by an hour.
pub fn day_starts() -> [i64; 3] {
    use chrono::{Days, Local, TimeZone as _};
    let today = Local::now().date_naive();
    [0, 1, 6].map(|back| {
        today
            .checked_sub_days(Days::new(back))
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .and_then(|m| Local.from_local_datetime(&m).earliest())
            .map_or(i64::MIN, |m| m.timestamp_millis())
    })
}

/// A reply as one plain line for the sidebar (moved to core, where the thread search uses it too).
pub use skyelab_core::markdown::plain_line as preview_text;

#[cfg(test)]
mod tests {
    use super::day_bucket;

    #[test]
    fn day_buckets_split_at_each_start() {
        let starts = [1_000, 900, 300]; // today, yesterday, six days back
        assert_eq!(day_bucket(starts, 1_500), 0, "today");
        assert_eq!(day_bucket(starts, 1_000), 0, "midnight is today");
        assert_eq!(
            day_bucket(starts, 999),
            1,
            "just before midnight is yesterday"
        );
        assert_eq!(day_bucket(starts, 900), 1);
        assert_eq!(day_bucket(starts, 899), 2, "the day before yesterday");
        assert_eq!(day_bucket(starts, 300), 2);
        assert_eq!(day_bucket(starts, 299), 3, "older");
    }
}
