//! The time in other cities. Windows knows zones and not cities, and names a zone after whatever city comes first in its
//! alphabet, so the cities people look for are here. Their names in other languages are with all other texts.
use crate::date::DAY;
use crate::i18n::tr;
use crate::search::folded;

pub struct City {
    pub name: &'static str,
    /// What Windows calls the zone, the best first: older versions do not know the newest ones.
    pub zones: &'static [&'static str],
}
/// More would not fit next to each other.
pub const MOST: usize = 3;

macro_rules! cities {
    ($($name:literal: $($zone:literal)|+;)*) => { &[$(City { name: $name, zones: &[$(concat!($zone, " Standard Time")),+] },)*
        // The only one that is called differently.
        City { name: "Mexico City", zones: &["Central Standard Time (Mexico)"] }] };
}
pub const CITIES: &[City] = cities! {
    "Abu Dhabi": "Arabian";
    "Adelaide": "Cen. Australia";
    "Almaty": "Qyzylorda" | "Central Asia";
    "Amsterdam": "W. Europe";
    "Anchorage": "Alaskan";
    "Athens": "GTB";
    "Atlanta": "Eastern";
    "Auckland": "New Zealand";
    "Baghdad": "Arabic";
    "Bangkok": "SE Asia";
    "Barcelona": "Romance";
    "Beijing": "China";
    "Berlin": "W. Europe";
    "Bogotá": "SA Pacific";
    "Boston": "Eastern";
    "Brisbane": "E. Australia";
    "Brussels": "Romance";
    "Bucharest": "GTB";
    "Budapest": "Central Europe";
    "Buenos Aires": "Argentina";
    "Cairo": "Egypt";
    "Cape Town": "South Africa";
    "Caracas": "Venezuela";
    "Casablanca": "Morocco";
    "Chicago": "Central";
    "Colombo": "Sri Lanka";
    "Copenhagen": "Romance";
    "Dallas": "Central";
    "Darwin": "AUS Central";
    "Delhi": "India";
    "Denver": "Mountain";
    "Dhaka": "Bangladesh";
    "Doha": "Arab";
    "Dubai": "Arabian";
    "Dublin": "GMT";
    "Edmonton": "Alberta" | "Mountain";
    "Frankfurt": "W. Europe";
    "Geneva": "W. Europe";
    "Hanoi": "SE Asia";
    "Havana": "Cuba";
    "Helsinki": "FLE";
    "Ho Chi Minh City": "SE Asia";
    "Hong Kong": "China";
    "Honolulu": "Hawaiian";
    "Houston": "Central";
    "Istanbul": "Turkey";
    "Jakarta": "SE Asia";
    "Jerusalem": "Israel";
    "Johannesburg": "South Africa";
    "Kabul": "Afghanistan";
    "Karachi": "Pakistan";
    "Kathmandu": "Nepal";
    "Kuala Lumpur": "Singapore";
    "Kyiv": "FLE";
    "Lagos": "W. Central Africa";
    "Las Vegas": "Pacific";
    "Lima": "SA Pacific";
    "Lisbon": "GMT";
    "London": "GMT";
    "Los Angeles": "Pacific";
    "Madrid": "Romance";
    "Manila": "Singapore";
    "Melbourne": "AUS Eastern";
    "Miami": "Eastern";
    "Milan": "W. Europe";
    "Montréal": "Eastern";
    "Moscow": "Russian";
    "Mumbai": "India";
    "Munich": "W. Europe";
    "Nairobi": "E. Africa";
    "New York": "Eastern";
    "Osaka": "Tokyo";
    "Oslo": "W. Europe";
    "Paris": "Romance";
    "Perth": "W. Australia";
    "Phnom Penh": "SE Asia";
    "Phoenix": "US Mountain";
    "Prague": "Central Europe";
    "Pyongyang": "North Korea";
    "Reykjavík": "Greenwich";
    "Rio de Janeiro": "E. South America";
    "Riyadh": "Arab";
    "Rome": "W. Europe";
    "San Francisco": "Pacific";
    "Santiago": "Pacific SA";
    "São Paulo": "E. South America";
    "Seattle": "Pacific";
    "Seoul": "Korea";
    "Shanghai": "China";
    "Singapore": "Singapore";
    "Stockholm": "W. Europe";
    "Sydney": "AUS Eastern";
    "Taipei": "Taipei";
    "Tashkent": "West Asia";
    "Tehran": "Iran";
    "Tokyo": "Tokyo";
    "Toronto": "Eastern";
    "Ulaanbaatar": "Ulaanbaatar";
    "Vancouver": "British Columbia" | "Pacific";
    "Vienna": "W. Europe";
    "Vientiane": "SE Asia";
    "Vladivostok": "Vladivostok";
    "Warsaw": "Central European";
    "Washington": "Eastern";
    "Yangon": "Myanmar";
    "Zürich": "W. Europe";
};

pub fn city(name: &str) -> Option<&'static City> {
    CITIES.iter().find(|c| c.name == name)
}
/// The cities someone may mean, by their name in English or in the language in use. Those that begin like it come first.
pub fn find(q: &str, n: usize) -> Vec<&'static City> {
    let q = folded(q);
    if q.is_empty() {
        return vec![];
    }
    let rank = |c: &City| {
        [c.name, tr(c.name)]
            .iter()
            .filter_map(|s| {
                let s = folded(s);
                if s.starts_with(&q) {
                    Some(0)
                } else {
                    s.split(' ').any(|w| w.starts_with(&q)).then_some(1)
                }
            })
            .min()
    };
    let mut all: Vec<_> = CITIES.iter().filter_map(|c| Some((rank(c)?, c))).collect();
    all.sort_by_key(|(r, _)| *r);
    all.into_iter().take(n).map(|(_, c)| c).collect()
}
/// How far ahead it is there, in seconds: `+2`, `−5:30`. Nothing where the clocks agree.
pub fn ahead(secs: i64) -> String {
    let m = secs.abs() / 60;
    let sign = if secs < 0 { '−' } else { '+' };
    match (m / 60, m % 60) {
        (0, 0) => String::new(),
        (h, 0) => format!("{sign}{h}"),
        (h, m) => format!("{sign}{h}:{m:02}"),
    }
}
/// Whether it is another day there: −1, 0 or 1.
pub fn day_apart(here: i64, ahead: i64) -> i64 {
    (here + ahead).div_euclid(DAY) - here.div_euclid(DAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cities_are_found_by_how_they_begin() {
        let names = |q| find(q, 4).iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names("tok"), ["Tokyo"]);
        assert_eq!(names("sao"), ["São Paulo"]);
        assert_eq!(names("york"), ["New York"]);
        // Those that begin with it before those that have it in the middle.
        assert_eq!(names("s")[0], "San Francisco");
        assert!(names("los")[0] == "Los Angeles");
        assert!(names("").is_empty() && names("xyz").is_empty());
    }
    #[test]
    fn every_city_is_there_once() {
        for (i, c) in CITIES.iter().enumerate() {
            assert!(CITIES[..i].iter().all(|o| o.name != c.name), "{}", c.name);
            assert!(c.zones.iter().all(|z| !z.is_empty()));
        }
    }
    #[test]
    fn how_far_ahead() {
        assert_eq!([7200, -19800, 0, 20700, -1800].map(ahead), ["+2", "−5:30", "", "+5:45", "−0:30"]);
        let ten_at_night = 5 * DAY + 22 * 3600;
        assert_eq!([7200, 7199, -23 * 3600, 0].map(|a| day_apart(ten_at_night, a)), [1, 0, -1, 0]);
    }
}
