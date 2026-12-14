use std::time::{SystemTime, UNIX_EPOCH};

pub fn format_millis(millis: i64) -> String {
    if millis < 0 {
        return "sin datos".to_owned();
    }
    if millis < 1_000 {
        return format!("{millis}ms");
    }
    if millis < 60_000 {
        return format!("{}s", super::number::decimal(millis as f64 / 1_000.0, 1));
    }

    let minutes = millis / 60_000;
    let seconds = (millis % 60_000) / 1_000;
    format!("{minutes}m {seconds}s")
}

pub fn millis_between(from: &str, to: &str) -> Option<i64> {
    Some(epoch_millis(to)? - epoch_millis(from)?)
}

pub fn elapsed(started: &str, finished: Option<&str>) -> String {
    finished
        .and_then(|finished| millis_between(started, finished))
        .map_or_else(String::new, format_millis)
}

pub fn epoch_millis(iso: &str) -> Option<i64> {
    let (date, rest) = iso.split_once('T')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;

    let time = rest.trim_end_matches('Z');
    let (clock, fraction) = match time.split_once('.') {
        Some((clock, fraction)) => (clock, fraction),
        None => (time, "0"),
    };

    let mut clock_parts = clock.split(':');
    let hour: i64 = clock_parts.next()?.parse().ok()?;
    let minute: i64 = clock_parts.next()?.parse().ok()?;
    let second: i64 = clock_parts.next()?.parse().ok()?;

    let millis: i64 = fraction
        .chars()
        .take(3)
        .collect::<String>()
        .parse()
        .unwrap_or(0);

    Some(
        days_from_civil(year, month, day) * 86_400_000
            + hour * 3_600_000
            + minute * 60_000
            + second * 1_000
            + millis,
    )
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;

    era * 146_097 + day_of_era - 719_468
}

pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

const MILLIS_PER_HOUR: i64 = 3_600_000;

const MILLIS_PER_DAY: i64 = 86_400_000;

pub fn madrid_day(iso: &str) -> String {
    let Some(millis) = epoch_millis(iso) else {
        return "sin fecha".to_owned();
    };
    let local = millis + madrid_offset_millis(millis);
    let (year, month, day) = civil_from_days(local.div_euclid(MILLIS_PER_DAY));
    format!("{day} {} {year}", MONTHS[(month - 1) as usize])
}

fn madrid_offset_millis(millis: i64) -> i64 {
    let (year, _, _) = civil_from_days(millis.div_euclid(MILLIS_PER_DAY));
    let summer_starts = last_sunday_of(year, 3) * MILLIS_PER_DAY + MILLIS_PER_HOUR;
    let summer_ends = last_sunday_of(year, 10) * MILLIS_PER_DAY + MILLIS_PER_HOUR;
    if (summer_starts..summer_ends).contains(&millis) {
        2 * MILLIS_PER_HOUR
    } else {
        MILLIS_PER_HOUR
    }
}

fn last_sunday_of(year: i64, month_of_31_days: i64) -> i64 {
    let last_day = days_from_civil(year, month_of_31_days, 31);
    let days_after_sunday = (last_day + 4).rem_euclid(7);
    last_day - days_after_sunday
}

pub fn relative_time(iso: &str) -> Option<String> {
    Some(relative_since(epoch_millis(iso)?))
}

pub fn when(iso: &str) -> String {
    relative_time(iso).unwrap_or_else(|| "sin fecha".to_owned())
}

pub fn relative_since(then: i64) -> String {
    let minutes = (now_millis() - then) / 60_000;

    if minutes < 1 {
        return "ahora mismo".to_owned();
    }
    if minutes < 60 {
        return format!("hace {minutes} min");
    }
    if minutes < 60 * 24 {
        return format!("hace {} h", minutes / 60);
    }

    let days = minutes / (60 * 24);
    if days == 1 {
        "hace 1 día".to_owned()
    } else {
        format!("hace {days} días")
    }
}

const MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

pub fn calendar_day(iso: &str) -> String {
    let date = iso.split('T').next().unwrap_or_default();
    let mut parts = date.split('-');
    let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
        return "sin fecha".to_owned();
    };
    let (Ok(month), Ok(day)) = (month.parse::<usize>(), day.parse::<u32>()) else {
        return "sin fecha".to_owned();
    };
    match MONTHS.get(month.wrapping_sub(1)) {
        Some(name) => format!("{day} {name} {year}"),
        None => "sin fecha".to_owned(),
    }
}

pub fn until(iso: &str) -> String {
    epoch_millis(iso).map_or_else(
        || "sin fecha".to_owned(),
        |then| words_until((then - now_millis()) / 60_000),
    )
}

fn words_until(minutes: i64) -> String {
    if minutes < 1 {
        return "en menos de un minuto".to_owned();
    }
    if minutes < 60 {
        return format!("en {minutes} min");
    }
    if minutes < 60 * 24 {
        return format!("en {} h", minutes / 60);
    }
    let days = minutes / (60 * 24);
    if days == 1 {
        "mañana".to_owned()
    } else {
        format!("en {days} días")
    }
}

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_write_a_day_with_its_spanish_month() {
        assert_eq!(calendar_day("2026-08-29T10:00:00.000Z"), "29 ago 2026");
    }

    #[test]
    fn it_should_put_a_late_winter_evening_in_utc_on_the_next_day_in_madrid() {
        assert_eq!(madrid_day("2026-12-31T23:30:00.000Z"), "1 ene 2027");
    }

    #[test]
    fn it_should_put_a_late_summer_evening_in_utc_on_the_next_day_in_madrid() {
        assert_eq!(madrid_day("2026-06-30T22:30:00.000Z"), "1 jul 2026");
    }

    #[test]
    fn it_should_keep_a_summer_evening_before_ten_utc_on_the_same_day_in_madrid() {
        assert_eq!(madrid_day("2026-06-30T21:59:00.000Z"), "30 jun 2026");
    }

    #[test]
    fn it_should_move_to_summer_time_on_the_last_sunday_of_march() {
        assert_eq!(madrid_day("2026-03-31T22:30:00.000Z"), "1 abr 2026");
    }

    #[test]
    fn it_should_still_be_winter_time_an_hour_before_the_change() {
        assert_eq!(madrid_day("2026-03-28T23:30:00.000Z"), "29 mar 2026");
    }

    #[test]
    fn it_should_be_back_on_winter_time_after_the_last_sunday_of_october() {
        assert_eq!(madrid_day("2026-10-31T22:30:00.000Z"), "31 oct 2026");
    }

    #[test]
    fn it_should_find_the_last_sunday_of_march_2026() {
        assert_eq!(civil_from_days(last_sunday_of(2026, 3)), (2026, 3, 29));
    }

    #[test]
    fn it_should_find_the_last_sunday_of_october_2026() {
        assert_eq!(civil_from_days(last_sunday_of(2026, 10)), (2026, 10, 25));
    }

    #[test]
    fn it_should_write_a_dash_for_a_madrid_day_it_cannot_read() {
        assert_eq!(madrid_day("ayer"), "sin fecha");
    }

    #[test]
    fn it_should_write_a_dash_for_a_date_it_cannot_read() {
        assert_eq!(calendar_day("ayer"), "sin fecha");
    }

    #[test]
    fn it_should_say_a_run_a_few_minutes_ahead() {
        assert_eq!(words_until(5), "en 5 min");
    }

    #[test]
    fn it_should_say_a_run_a_day_ahead_as_tomorrow() {
        assert_eq!(words_until(60 * 24 + 30), "mañana");
    }

    #[test]
    fn it_should_read_the_epoch_itself_as_zero() {
        assert_eq!(epoch_millis("1970-01-01T00:00:00.000Z"), Some(0));
    }

    #[test]
    fn it_should_read_one_second_after_the_epoch() {
        assert_eq!(epoch_millis("1970-01-01T00:00:01.000Z"), Some(1_000));
    }

    #[test]
    fn it_should_read_a_date_without_a_fractional_part() {
        assert_eq!(epoch_millis("1970-01-02T00:00:00Z"), Some(86_400_000));
    }

    #[test]
    fn it_should_measure_the_gap_between_two_instants() {
        let gap = millis_between("2026-07-30T10:00:00.000Z", "2026-07-30T10:00:12.500Z");
        assert_eq!(gap, Some(12_500));
    }

    #[test]
    fn it_should_refuse_something_that_is_not_an_instant() {
        assert_eq!(epoch_millis("yesterday"), None);
    }

    #[test]
    fn it_should_print_a_short_gap_in_milliseconds() {
        assert_eq!(format_millis(420), "420ms");
    }

    #[test]
    fn it_should_print_a_medium_gap_in_seconds() {
        assert_eq!(format_millis(12_500), "12,5s");
    }

    #[test]
    fn it_should_print_a_long_gap_in_minutes_and_seconds() {
        assert_eq!(format_millis(185_000), "3m 5s");
    }

    #[test]
    fn it_should_refuse_to_describe_something_that_is_not_an_instant() {
        assert_eq!(relative_time("yesterday"), None);
    }

    #[test]
    fn it_should_put_an_instant_in_a_table_as_how_long_ago_it_was() {
        assert!(when("2026-09-20T10:00:00.000Z").starts_with("hace "));
    }

    #[test]
    fn it_should_put_a_dash_where_the_instant_cannot_be_read() {
        assert_eq!(when("yesterday"), "sin fecha");
    }

    #[test]
    fn it_should_describe_the_epoch_as_a_long_time_ago() {
        let described = relative_time("1970-01-01T00:00:00.000Z").unwrap_or_default();
        assert!(described.starts_with("hace "));
    }
}
