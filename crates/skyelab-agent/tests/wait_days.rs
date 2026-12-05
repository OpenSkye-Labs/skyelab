//! #290: a reset a day or more away reads in days and hours ("5d 4h"), never "124h 21m".

use skyelab_agent::timeline::cards::wait;

#[test]
fn a_wait_of_a_day_or_more_reads_in_days_and_hours() {
    const H: i64 = 3600;
    assert_eq!(wait(14 * 60), "14m");
    assert_eq!(wait(2 * H + 14 * 60), "2h 14m");
    assert_eq!(wait(23 * H + 59 * 60), "23h 59m");
    assert_eq!(wait(24 * H), "1d");
    assert_eq!(wait(124 * H + 21 * 60), "5d 4h", "the issue's weekly reset");
    assert_eq!(
        wait(6 * 24 * H + 23 * H + 59 * 60),
        "6d 23h",
        "the minutes dropped"
    );
}
