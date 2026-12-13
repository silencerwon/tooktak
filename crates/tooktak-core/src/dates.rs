//! Turns a Korean date expression found in a message into a date. See
//! `contracts/extract.md` "날짜 표현" of feature 005.
//!
//! The on-device model only finds the words ("내일까지", "토요일 저녁 6시"); the arithmetic is
//! here, so the same words on the same day always give the same date.

use chrono::{Datelike, Duration, NaiveDate, NaiveTime};

/// A date, with a time when the expression had one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved {
    pub date: NaiveDate,
    pub time: Option<NaiveTime>,
}

impl Resolved {
    /// `YYYY-MM-DD` or `YYYY-MM-DD HH:MM`: what `validate::due` reads.
    pub fn to_input(self) -> String {
        match self.time {
            Some(time) => format!("{} {}", self.date.format("%Y-%m-%d"), time.format("%H:%M")),
            None => self.date.format("%Y-%m-%d").to_string(),
        }
    }
}

/// A run of digits in the expression.
#[derive(Debug, Clone, Copy)]
struct Number {
    value: u32,
    start: usize,
    /// Index of the character after the last digit.
    end: usize,
}

struct Text {
    chars: Vec<char>,
    numbers: Vec<Number>,
}

impl Text {
    fn new(expression: &str) -> Text {
        let chars: Vec<char> = expression.chars().collect();
        let mut numbers = Vec::new();
        let mut index = 0;
        while index < chars.len() {
            if !chars[index].is_ascii_digit() {
                index += 1;
                continue;
            }
            let start = index;
            let mut value: u32 = 0;
            while index < chars.len() && chars[index].is_ascii_digit() {
                value = value
                    .saturating_mul(10)
                    .saturating_add(chars[index].to_digit(10).unwrap_or(0));
                index += 1;
            }
            numbers.push(Number {
                value,
                start,
                end: index,
            });
        }
        Text { chars, numbers }
    }

    fn at(&self, index: usize) -> Option<char> {
        self.chars.get(index).copied()
    }

    /// The index after any spaces at `index`.
    fn skip_spaces(&self, mut index: usize) -> usize {
        while self.at(index) == Some(' ') {
            index += 1;
        }
        index
    }

    /// The number that starts at `index`, spaces skipped.
    fn number_at(&self, index: usize) -> Option<Number> {
        let index = self.skip_spaces(index);
        self.numbers.iter().copied().find(|n| n.start == index)
    }

    /// The index of the first place `word` appears.
    fn find(&self, word: &str) -> Option<usize> {
        let word: Vec<char> = word.chars().collect();
        self.chars
            .windows(word.len())
            .position(|window| window == word.as_slice())
    }

    fn has(&self, word: &str) -> bool {
        self.find(word).is_some()
    }
}

/// What the expression says about the day. `Invalid` is a date that does not exist: the
/// whole expression then has no result.
enum Day {
    Found(NaiveDate),
    Invalid,
    Missing,
}

fn ymd(year: i32, month: u32, day: u32) -> Day {
    NaiveDate::from_ymd_opt(year, month, day).map_or(Day::Invalid, Day::Found)
}

/// The nearest such date that is not before today.
fn upcoming(month: u32, day: u32, today: NaiveDate) -> Day {
    (0..=4)
        .filter_map(|ahead| NaiveDate::from_ymd_opt(today.year() + ahead, month, day))
        .find(|date| *date >= today)
        .map_or(Day::Invalid, Day::Found)
}

/// `2026년 12월 22일`, `2026-12-15`, `2026.12.15`, `12월 15일`, `12/10`, `12.10`.
fn written_date(text: &Text, today: NaiveDate) -> Day {
    for (index, first) in text.numbers.iter().enumerate() {
        let second = text.numbers.get(index + 1);
        let third = text.numbers.get(index + 2);
        let mark = text.at(first.end);
        let digits = first.end - first.start;
        // A year first.
        if digits == 4 {
            let (Some(month), Some(day)) = (second, third) else {
                continue;
            };
            let korean = mark == Some('년')
                && text
                    .number_at(first.end + 1)
                    .is_some_and(|n| n.start == month.start)
                && text.at(month.end) == Some('월')
                && text
                    .number_at(month.end + 1)
                    .is_some_and(|n| n.start == day.start)
                && text.at(day.end) == Some('일');
            let numeric = matches!(mark, Some('-' | '.' | '/'))
                && month.start == first.end + 1
                && text.at(month.end) == mark
                && day.start == month.end + 1;
            if korean || numeric {
                return ymd(first.value as i32, month.value, day.value);
            }
            continue;
        }
        if digits > 2 {
            continue;
        }
        let Some(day) = second else {
            continue;
        };
        // `12월 15일`
        if mark == Some('월')
            && text
                .number_at(first.end + 1)
                .is_some_and(|n| n.start == day.start)
            && text.at(day.end) == Some('일')
        {
            return upcoming(first.value, day.value, today);
        }
        // `12/10`, `12.10`: two short numbers and nothing numeric around them.
        let alone = |index: usize| !matches!(text.at(index), Some('.' | '/' | ':' | '-' | ','));
        if matches!(mark, Some('/' | '.'))
            && day.start == first.end + 1
            && day.end - day.start <= 2
            && alone(day.end)
            && (first.start == 0 || alone(first.start - 1))
            && !matches!(text.at(day.end), Some('%' | '원' | '만'))
        {
            return upcoming(first.value, day.value, today);
        }
    }
    Day::Missing
}

const WEEKDAYS: [&str; 7] = [
    "월요일",
    "화요일",
    "수요일",
    "목요일",
    "금요일",
    "토요일",
    "일요일",
];

fn relative_date(text: &Text, today: NaiveDate) -> Day {
    // "내일모레" is the day after tomorrow, so it is looked for before "내일".
    let words = [
        ("오늘", 0),
        ("내일모레", 2),
        ("내일 모레", 2),
        ("내일", 1),
        ("모레", 2),
        ("글피", 3),
    ];
    for (word, ahead) in words {
        if text.has(word) {
            return Day::Found(today + Duration::days(ahead));
        }
    }
    let Some(weekday) = WEEKDAYS.iter().position(|name| text.has(name)) else {
        return Day::Missing;
    };
    let weekday = weekday as i64;
    let from_monday = i64::from(today.weekday().num_days_from_monday());
    let monday = today - Duration::days(from_monday);
    let date = if text.has("다음 주") || text.has("다음주") {
        monday + Duration::days(7 + weekday)
    } else if text.has("이번 주") || text.has("이번주") {
        monday + Duration::days(weekday)
    } else {
        today + Duration::days((weekday - from_monday).rem_euclid(7))
    };
    Day::Found(date)
}

#[derive(Clone, Copy, PartialEq)]
enum Half {
    Morning,
    Afternoon,
    Night,
    Unknown,
}

fn half(text: &Text) -> Half {
    if ["오전", "새벽", "아침"].iter().any(|word| text.has(word)) {
        Half::Morning
    } else if text.has("밤") {
        Half::Night
    } else if ["오후", "저녁", "낮"].iter().any(|word| text.has(word)) {
        Half::Afternoon
    } else {
        Half::Unknown
    }
}

/// `오후 2시 30분`, `2시 반`, `14:30`, `정오`.
fn time(text: &Text) -> Option<NaiveTime> {
    if text.has("정오") {
        return NaiveTime::from_hms_opt(12, 0, 0);
    }
    let half = half(text);
    for hour in &text.numbers {
        if hour.end - hour.start > 2 {
            continue;
        }
        // `14:30`. A colon with no minute after it (`D-3: 오후 2시`) is not a time.
        if text.at(hour.end) == Some(':') {
            let Some(minute) = text.numbers.iter().find(|n| n.start == hour.end + 1) else {
                continue;
            };
            let value = match (half, hour.value) {
                // Midnight as a deadline is the end of that day.
                (Half::Night, 12) if minute.value == 0 => {
                    return NaiveTime::from_hms_opt(23, 59, 0);
                }
                (Half::Morning | Half::Night, 12) => 0,
                (Half::Afternoon | Half::Night, 1..=11) => hour.value + 12,
                _ => hour.value,
            };
            return NaiveTime::from_hms_opt(value, minute.value, 0);
        }
        // `2시`, but not `2시간`.
        if text.at(hour.end) != Some('시') || text.at(hour.end + 1) == Some('간') {
            continue;
        }
        let after = text.skip_spaces(hour.end + 1);
        let minute = if text.at(after) == Some('반') {
            30
        } else {
            text.number_at(after)
                .filter(|n| text.at(n.end) == Some('분'))
                .map_or(0, |n| n.value)
        };
        let value = match (half, hour.value) {
            // Midnight as a deadline is the end of that day.
            (Half::Night, 12) => return NaiveTime::from_hms_opt(23, 59, 0),
            (Half::Morning, 12) => 0,
            (Half::Afternoon | Half::Night, 1..=11) => hour.value + 12,
            // Without a word for the half of the day, 1 to 7 are in the afternoon.
            (Half::Unknown, 1..=7) => hour.value + 12,
            _ => hour.value,
        };
        return NaiveTime::from_hms_opt(value, minute, 0);
    }
    None
}

/// The date an expression means on `today`, or `None` when this version does not know the
/// expression or the date does not exist.
pub fn resolve(expression: &str, today: NaiveDate) -> Option<Resolved> {
    // A period has two dates; which one is the deadline is not ours to guess.
    if expression.contains(['~', '∼', '〜']) {
        return None;
    }
    let text = Text::new(expression);
    let day = match written_date(&text, today) {
        Day::Missing => relative_date(&text, today),
        day => day,
    };
    let time = time(&text);
    match day {
        Day::Found(date) => Some(Resolved { date, time }),
        Day::Invalid => None,
        Day::Missing => time.map(|time| Resolved {
            date: today,
            time: Some(time),
        }),
    }
}

#[cfg(test)]
#[path = "dates_tests.rs"]
mod tests;
