use crate::config::{CustomHoliday, Weekday};
use chrono::{Datelike, Duration, NaiveDate};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct MonthGrid {
    pub _year: i32,
    pub _month: u32,
    pub weeks: Vec<[Option<u32>; 7]>, // day numbers
}

#[derive(Debug, Clone, Default)]
pub struct HolidayMap {
    // day -> names
    pub by_day: BTreeMap<u32, Vec<String>>,
}

impl HolidayMap {
    pub fn names_for(&self, day: u32) -> &[String] {
        self.by_day.get(&day).map(|v| v.as_slice()).unwrap_or(&[])
    }
    pub fn is_holiday(&self, day: u32) -> bool {
        self.by_day.contains_key(&day)
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    match (NaiveDate::from_ymd_opt(year, month, 1), NaiveDate::from_ymd_opt(ny, nm, 1)) {
        (Some(a), Some(b)) => (b - a).num_days() as u32,
        _ => 30,
    }
}

pub fn build_month_grid(year: i32, month: u32, week_start: Weekday) -> MonthGrid {
    let dim = days_in_month(year, month);
    // chrono: Mon=0..Sun=6
    let first_idx = NaiveDate::from_ymd_opt(year, month, 1).map(|d| d.weekday().num_days_from_monday()).unwrap_or(0);
    let start_idx = week_start.index_monday0();
    let offset = (7 + first_idx as i32 - start_idx as i32) % 7;
    let mut weeks: Vec<[Option<u32>; 7]> = Vec::new();
    let mut week = [None; 7];
    let mut col = offset as usize;
    for day in 1..=dim {
        week[col] = Some(day);
        col += 1;
        if col == 7 {
            weeks.push(week);
            week = [None; 7];
            col = 0;
        }
    }
    if col != 0 {
        weeks.push(week);
    }
    MonthGrid { _year: year, _month: month, weeks }
}

pub fn weekday_headers(week_start: Weekday, locale: &str) -> [String; 7] {
    let it = ["Lun", "Mar", "Mer", "Gio", "Ven", "Sab", "Dom"];
    let en = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let base = if locale.to_lowercase().starts_with("it") { it } else { en };
    let mut out: [String; 7] = Default::default();
    let start = week_start.index_monday0() as usize;
    for i in 0..7 {
        out[i] = base[(start + i) % 7].to_string();
    }
    out
}

pub fn month_name(month: u32, locale: &str) -> &'static str {
    let it = ["", "Gennaio", "Febbraio", "Marzo", "Aprile", "Maggio", "Giugno", "Luglio", "Agosto", "Settembre", "Ottobre", "Novembre", "Dicembre"];
    let en = ["", "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let base = if locale.to_lowercase().starts_with("it") { &it } else { &en };
    base.get(month as usize).copied().unwrap_or("")
}

#[allow(dead_code)]
pub fn month_name_short(month: u32, locale: &str) -> &'static str {
    let it = ["", "Gen", "Feb", "Mar", "Apr", "Mag", "Giu", "Lug", "Ago", "Set", "Ott", "Nov", "Dic"];
    let en = ["", "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let base = if locale.to_lowercase().starts_with("it") { &it } else { &en };
    base.get(month as usize).copied().unwrap_or("")
}

pub fn add_months(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    let y = total.div_euclid(12);
    let m = total.rem_euclid(12) + 1;
    (y, m as u32)
}

// Anonymous Gregorian algorithm
pub fn easter_sunday(year: i32) -> NaiveDate {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15).rem_euclid(30);
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k).rem_euclid(7);
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = ((h + l - 7 * m + 114) % 31) + 1;
    NaiveDate::from_ymd_opt(year, month as u32, day as u32).unwrap_or(NaiveDate::MIN)
}

pub fn build_holidays(year: i32, month: u32, custom: &[CustomHoliday], locale_primary: &str) -> HolidayMap {
    let mut map = HolidayMap::default();
    let mut push = |d: u32, name: &str| {
        map.by_day.entry(d).or_default().push(name.to_string());
    };

    // Built-in minimal set (IT default; EN gets a small generic set)
    let is_it = locale_primary.to_lowercase().starts_with("it");
    let fixed: Vec<(u32, u32, &str)> = if is_it {
        vec![(1,1,"Capodanno"),(1,6,"Epifania"),(4,25,"Liberazione"),(5,1,"Festa del Lavoro"),(6,2,"Festa della Repubblica"),(8,15,"Ferragosto"),(11,1,"Ognissanti"),(12,8,"Immacolata"),(12,25,"Natale"),(12,26,"S. Stefano")]
    } else {
        vec![(1,1,"New Year's Day"),(12,25,"Christmas"),(12,26,"Boxing Day")]
    };
    for (m, d, n) in fixed {
        if m == month { push(d, n); }
    }

    // Easter-based (common)
    let easter = easter_sunday(year);
    let easter_monday = easter.checked_add_signed(Duration::days(1)).unwrap_or(easter);
    for (date, name_it, name_en) in [(easter, "Pasqua", "Easter"), (easter_monday, "Lunedì dell'Angelo", "Easter Monday")] {
        if date.year() == year && date.month() == month {
            push(date.day(), if is_it { name_it } else { name_en });
        }
    }

    // Custom
    for h in custom {
        match h {
            CustomHoliday::Fixed { month: m, day, name } if *m == month => push(*day, name),
            CustomHoliday::EasterOffset { days, name } => {
                if let Some(d) = easter.checked_add_signed(Duration::days(*days as i64)) {
                    if d.year() == year && d.month() == month { push(d.day(), name); }
                }
            }
            _ => {}
        }
    }
    // dedup
    for names in map.by_day.values_mut() {
        names.sort();
        names.dedup();
    }
    map
}

#[allow(dead_code)]
pub fn is_weekend(year: i32, month: u32, day: u32) -> (bool, bool) {
    if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
        let wd = d.weekday().num_days_from_monday(); // 0 Mon .. 6 Sun
        (wd == 5, wd == 6)
    } else {
        (false, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_days_in_month() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2023, 2), 28);
        assert_eq!(days_in_month(2025, 4), 30);
    }

    #[test]
    fn test_add_months() {
        assert_eq!(add_months(2025, 12, 1), (2026, 1));
        assert_eq!(add_months(2026, 1, -1), (2025, 12));
    }

    #[test]
    fn test_easter_known_dates() {
        assert_eq!(easter_sunday(2024), NaiveDate::from_ymd_opt(2024, 3, 31).unwrap());
        assert_eq!(easter_sunday(2025), NaiveDate::from_ymd_opt(2025, 4, 20).unwrap());
    }

    #[test]
    fn test_grid_week_start_monday() {
        let g = build_month_grid(2026, 4, Weekday::Monday); // 2026-04-01 is Wed
        // Mon Tue Wed ... so Wed is col 2
        assert_eq!(g.weeks[0][2], Some(1));
        assert_eq!(g.weeks[0][0], None);
    }

    #[test]
    fn test_grid_week_start_sunday() {
        let g = build_month_grid(2026, 4, Weekday::Sunday);
        // 2026-04-01 Wed => offset from Sunday start: Sun,Mon,Tue,Wed => col 3
        assert_eq!(g.weeks[0][3], Some(1));
    }

    #[test]
    fn test_holidays_custom_and_builtin() {
        let custom = vec![CustomHoliday::Fixed { month: 4, day: 25, name: "Mio".into() }];
        let h = build_holidays(2026, 4, &custom, "it");
        let names = h.names_for(25);
        assert!(names.iter().any(|n| n == "Liberazione"));
        assert!(names.iter().any(|n| n == "Mio"));
    }
}
