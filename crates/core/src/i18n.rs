//! English is the source language; the key is the English text itself.
use crate::config::Lang;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// The language of the interface, as a number of `Lang`; `Auto` stands for English here.
static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    LANG.store(l as u8, Ordering::Relaxed);
}
pub fn set_polish(on: bool) {
    set_lang(if on { Lang::Pl } else { Lang::En });
}
fn lang() -> usize {
    LANG.load(Ordering::Relaxed) as usize
}
pub fn polish() -> bool {
    lang() == Lang::Pl as usize
}
/// What a language calls itself.
pub fn name(l: Lang) -> &'static str {
    ["", "English", "Polski", "Español", "Français", "Deutsch", "हिन्दी", "தமிழ்"][l as usize]
}
/// The places of the tables below, or none for English and Polish.
fn other() -> Option<usize> {
    lang().checked_sub(Lang::Es as usize).filter(|i| *i < TEXTS.len())
}

/// The translations besides Polish, in the order of `Lang`.
const TEXTS: [&str; 5] = [include_str!("es.txt"), include_str!("fr.txt"), include_str!("de.txt"), include_str!("hi.txt"), include_str!("ta.txt")];

fn parse(text: &'static str) -> HashMap<&'static str, &'static str> {
    text.lines().filter_map(|l| l.split_once(" = ")).collect()
}
fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| parse(include_str!("pl.txt")))
}
fn others() -> &'static [HashMap<&'static str, &'static str>; 5] {
    static T: OnceLock<[HashMap<&'static str, &'static str>; 5]> = OnceLock::new();
    T.get_or_init(|| TEXTS.map(parse))
}

pub fn tr(en: &'static str) -> &'static str {
    let t = match other() {
        Some(i) => &others()[i],
        None if polish() => table(),
        None => return en,
    };
    t.get(en).copied().unwrap_or(en)
}
pub fn known(en: &str) -> bool {
    table().contains_key(en) && others().iter().all(|t| t.contains_key(en))
}

/// `n` of something, with Polish plural forms: `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"])`.
pub fn plural<'a>(n: u64, one: &'a str, many: &'a str, pl: [&'a str; 3]) -> String {
    let word = if polish() {
        match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        }
    } else {
        let en = if n == 1 { one } else { many };
        other().and_then(|i| others()[i].get(en).copied()).unwrap_or(en)
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];

/// Days from Monday, their short forms, and months, for the languages of `TEXTS`.
const WEEK: [[&str; 7]; 5] = [
    ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
    ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
    ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
    ["सोमवार", "मंगलवार", "बुधवार", "गुरुवार", "शुक्रवार", "शनिवार", "रविवार"],
    ["திங்கள்", "செவ்வாய்", "புதன்", "வியாழன்", "வெள்ளி", "சனி", "ஞாயிறு"],
];
const SHORT: [[&str; 7]; 5] = [
    ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"],
    ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."],
    ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    ["सोम", "मंगल", "बुध", "गुरु", "शुक्र", "शनि", "रवि"],
    ["திங்", "செவ்", "புத", "வியா", "வெள்", "சனி", "ஞாயி"],
];
const YEAR: [[&str; 12]; 5] = [
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    ["जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून", "जुलाई", "अगस्त", "सितंबर", "अक्तूबर", "नवंबर", "दिसंबर"],
    ["ஜனவரி", "பிப்ரவரி", "மார்ச்", "ஏப்ரல்", "மே", "ஜூன்", "ஜூலை", "ஆகஸ்ட்", "செப்டம்பர்", "அக்டோபர்", "நவம்பர்", "டிசம்பர்"],
];

const YEAR_SHORT: [[&str; 12]; 5] = [
    ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"],
    ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."],
    ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"],
    ["जन", "फ़र", "मार्च", "अप्रै", "मई", "जून", "जुल", "अग", "सित", "अक्टू", "नवं", "दिस"],
    ["ஜன", "பிப்", "மார்", "ஏப்", "மே", "ஜூன்", "ஜூலை", "ஆக", "செப்", "அக்", "நவ", "டிச"],
];
const MONTHS_PL_SHORT: [&str; 12] = ["sty", "lut", "mar", "kwi", "maj", "cze", "lip", "sie", "wrz", "paź", "lis", "gru"];

pub fn weekday(w: usize) -> &'static str {
    match other() {
        Some(i) => WEEK[i][w % 7],
        None if polish() => DAYS_PL[w % 7],
        None => DAYS[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match other() {
        Some(i) => SHORT[i][w % 7],
        None if polish() => SHORT_PL[w % 7],
        None => &DAYS[w % 7][..3],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match other() {
        Some(l) => YEAR[l][i],
        None if polish() => MONTHS_PL_NOM[i],
        None => MONTHS[i],
    }
}
pub fn month_short(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match other() {
        Some(l) => YEAR_SHORT[l][i],
        None if polish() => MONTHS_PL_SHORT[i],
        None => &MONTHS[i][..3],
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    if other().is_some() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, month(d.m))
    } else if polish() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i])
    } else {
        format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        set_polish(true);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");
        set_polish(false);
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
        assert_eq!(month_short(12), "Dec");
    }
}
