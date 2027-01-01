//! Dates as people type them and as Looty stores them: a due date without a time is kept at noon UTC.

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc};

use crate::Res;

/// Looty is used in French as much as in English: both are read, whatever the language of the system.
fn weekday(word: &str) -> Option<chrono::Weekday> {
    use chrono::Weekday::*;
    Some(match word {
        "lundi" => Mon,
        "mardi" => Tue,
        "mercredi" => Wed,
        "jeudi" => Thu,
        "vendredi" => Fri,
        "samedi" => Sat,
        "dimanche" => Sun,
        w => return w.parse().ok(),
    })
}

pub fn day(text: &str, today: NaiveDate) -> Res<NaiveDate> {
    let word = text.trim().to_lowercase();
    let found = match word.as_str() {
        "today" | "aujourd'hui" | "aujourd’hui" => Some(today),
        "tomorrow" | "demain" => today.checked_add_days(Days::new(1)),
        w => match w.strip_prefix('+').map(|n| n.trim_end_matches(['d', 'j'])) {
            Some(n) => n.parse().ok().and_then(|n| today.checked_add_days(Days::new(n))),
            None => NaiveDate::parse_from_str(w, "%Y-%m-%d").ok().or_else(|| {
                let wanted = weekday(w)?;
                let ahead = (7 + wanted.num_days_from_monday() - today.weekday().num_days_from_monday()) % 7;
                today.checked_add_days(Days::new(if ahead == 0 { 7 } else { ahead.into() }))
            }),
        },
    };
    found.ok_or_else(|| format!("\"{text}\" is not a date (today, tomorrow, friday, +3d, 2027-01-31, \"2027-01-31 14:30\"; or demain, vendredi, +3j)").into())
}

pub fn due(text: &str, today: NaiveDate) -> Res<DateTime<Utc>> {
    let text = text.trim();
    if let Some((date, time)) = text.split_once([' ', 'T']) {
        if let Ok(time) = chrono::NaiveTime::parse_from_str(time.trim(), "%H:%M") {
            let at: NaiveDateTime = day(date, today)?.and_time(time);
            let local = Local.from_local_datetime(&at).earliest();
            return local
                .map(|d| d.with_timezone(&Utc))
                .ok_or_else(|| format!("{text} does not exist here (clock change)").into());
        }
    }
    Ok(day(text, today)?.and_hms_opt(12, 0, 0).unwrap_or_default().and_utc())
}

fn whole_day(at: &DateTime<Utc>) -> bool {
    at.time() == chrono::NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default()
}

pub fn due_day(at: &DateTime<Utc>) -> NaiveDate {
    if whole_day(at) {
        at.date_naive()
    } else {
        at.with_timezone(&Local).date_naive()
    }
}

/// `2027-01-31`, with the local time when there is one.
pub fn show_due(at: &DateTime<Utc>) -> String {
    if whole_day(at) {
        at.format("%Y-%m-%d").to_string()
    } else {
        at.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()
    }
}

pub fn midnight(day: NaiveDate) -> DateTime<Utc> {
    let at = day.and_time(chrono::NaiveTime::MIN);
    // Some places skip midnight when the clock changes.
    Local
        .from_local_datetime(&at)
        .earliest()
        .or_else(|| Local.from_local_datetime(&(at + chrono::Duration::hours(1))).earliest())
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|| at.and_utc())
}

pub fn clock(at: &DateTime<Utc>) -> String {
    let at = at.with_timezone(&Local);
    format!("{:02}:{:02}", at.hour(), at.minute())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn days_are_read_as_typed() {
        let friday = d("2027-01-01");
        assert_eq!(day("today", friday).unwrap(), friday);
        assert_eq!(day("Tomorrow", friday).unwrap(), d("2027-01-02"));
        assert_eq!(day("+3d", friday).unwrap(), d("2027-01-04"));
        assert_eq!(day("+3", friday).unwrap(), d("2027-01-04"));
        assert_eq!(day("monday", friday).unwrap(), d("2027-01-04"));
        for (french, english) in [
            ("aujourd'hui", "today"),
            ("Aujourd’hui", "today"),
            ("Demain", "tomorrow"),
            ("+3j", "+3d"),
            ("lundi", "monday"),
            ("mardi", "tuesday"),
            ("mercredi", "wednesday"),
            ("jeudi", "thursday"),
            ("vendredi", "friday"),
            ("samedi", "saturday"),
            ("dimanche", "sunday"),
        ] {
            assert_eq!(day(french, friday).unwrap(), day(english, friday).unwrap(), "{french}");
        }
        assert_eq!(due("demain 14:30", friday).unwrap(), due("2027-01-02 14:30", friday).unwrap());
        assert_eq!(day("fri", friday).unwrap(), d("2027-01-08"));
        assert_eq!(day("2027-02-28", friday).unwrap(), d("2027-02-28"));
        for bad in ["2027-02-30", "soon", "", "+", "+-1", "+99999999999d"] {
            assert!(day(bad, friday).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_due_date_without_a_time_keeps_its_day_everywhere() {
        let at = due("2027-01-31", d("2027-01-01")).unwrap();
        assert_eq!(at.to_rfc3339(), "2027-01-31T12:00:00+00:00");
        assert_eq!((due_day(&at), show_due(&at)), (d("2027-01-31"), "2027-01-31".into()));
        let timed = due("2027-01-31 14:37", d("2027-01-01")).unwrap();
        assert_eq!((due_day(&timed), show_due(&timed)), (d("2027-01-31"), "2027-01-31 14:37".into()));
        assert_eq!(
            due("tomorrow 09:05", d("2027-01-01")).unwrap(),
            due("2027-01-02T09:05", d("2027-01-01")).unwrap()
        );
        assert!(due("2027-01-31 25:00", d("2027-01-01")).is_err());
    }
}
