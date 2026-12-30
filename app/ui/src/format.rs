// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Numbers and dates the way the design writes them.

use chrono::{Datelike, NaiveDate, Utc};
use ts_core::i18n::{self, Language, tr, trf};
use ts_core::tickets::moscow;

/// The counter's day, which starts at midnight in Moscow.
pub fn today() -> NaiveDate {
    moscow(Utc::now()).date_naive()
}

fn english() -> bool {
    i18n::current() == Language::English
}

/// `1580` → `1 580`, in English `1,580`.
pub fn number(value: impl Into<u64>) -> String {
    let digits = value.into().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(if english() { ',' } else { '\u{2009}' });
        }
        out.push(c);
    }
    out
}

const MONTHS: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];
const MONTHS_SHORT: [&str; 12] = [
    "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
];
const WEEKDAYS: [&str; 7] = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];

/// Two letters: `Пн`, `Mo`.
pub fn weekday(date: NaiveDate) -> &'static str {
    tr(WEEKDAYS[date.weekday().num_days_from_monday() as usize])
}

fn day_and(month: &str, date: NaiveDate) -> String {
    if english() {
        format!("{month} {}", date.day())
    } else {
        format!("{} {month}", date.day())
    }
}

/// `17 декабря`, `December 17`.
pub fn day_month(date: NaiveDate) -> String {
    day_and(tr(MONTHS[date.month0() as usize]), date)
}

/// `17 дек`, `Dec 17`.
pub fn day_month_short(date: NaiveDate) -> String {
    day_and(tr(MONTHS_SHORT[date.month0() as usize]), date)
}

/// `28.12.2026`, `Dec 28, 2026`: what the digits mean differs between countries.
pub fn full_date(date: NaiveDate) -> String {
    if english() {
        format!("{}, {}", day_month_short(date), date.year())
    } else {
        date.format("%d.%m.%Y").to_string()
    }
}

/// `7,5%`, `7.5%`.
pub fn percent(value: f64) -> String {
    let text = format!("{:.1}%", value.abs());
    if english() { text } else { text.replace('.', ",") }
}

/// `86 КБ`, `12,4 МБ`.
pub fn size(bytes: u64) -> String {
    const MEGABYTE: u64 = 1 << 20;
    if bytes < MEGABYTE {
        return trf!("{} КБ", number(bytes.div_ceil(1024)));
    }
    let text = format!("{:.1}", bytes as f64 / MEGABYTE as f64);
    trf!("{} МБ", if english() { text } else { text.replace('.', ",") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_grouped() {
        assert_eq!(number(7u64), "7");
        assert_eq!(number(1580u64), "1\u{2009}580");
        assert_eq!(number(1_000_000u64), "1\u{2009}000\u{2009}000");
    }

    #[test]
    fn dates_and_percents() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert_eq!(day_month(date), "5 декабря");
        assert_eq!(full_date(date), "05.12.2026");
        assert_eq!(percent(-7.52), "7,5%");
    }

    #[test]
    fn sizes() {
        assert_eq!(size(1), "1 КБ");
        assert_eq!(size(13_000_000), "12,4 МБ");
    }
}
