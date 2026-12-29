//! Parsers for the few things that come from the network, and for Steam's own files.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

/// Open-Meteo's geocoding answer: every town of that name, so the user can pick. Vietnam is left out: there it still has the
/// names from before July 2025, and `places` knows better.
pub fn towns(json: &str) -> Vec<Town> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["country_code"].as_str() != Some("VN"))
        .filter_map(|t| {
            let region = [s(t, "admin1"), s(t, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Some(Town { name: s(t, "name"), region, lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    pub day: bool,
    /// Local hour, temperature, sky, chance of rain.
    pub hours: Vec<(u8, f32, Sky, f32)>,
    /// Date, low, high, sky.
    pub days: Vec<(Date, f32, f32, Sky)>,
}

/// The last answer about the weather, which stays on the disk: there is something to show at once, and without a network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub lat: f64,
    pub lon: f64,
    /// When it came, in UTC.
    pub at: i64,
    pub json: String,
}
impl Kept {
    /// Every half hour is often enough.
    pub const EVERY: i64 = 30 * 60;
    /// Older than this nobody should rely on it.
    pub const LASTS: i64 = 12 * 3600;
    pub fn of(&self, t: &Town) -> bool {
        self.lat == t.lat && self.lon == t.lon
    }
    /// Seconds until it is time to ask again; 0 when it is about another town.
    pub fn due(&self, t: &Town, now: i64) -> i64 {
        // A clock that was put back must not stop it.
        if self.of(t) && (self.at..=self.at + Self::EVERY).contains(&now) {
            self.at + Self::EVERY - now
        } else {
            0
        }
    }
    /// What it says about `now`. After an hour that is what was expected for this hour then.
    pub fn read(&self, t: &Town, now: i64) -> Option<Weather> {
        let age = now - self.at;
        if !self.of(t) || !(-60..Self::LASTS).contains(&age) {
            return None;
        }
        if age < 3600 {
            weather(&self.json)
        } else {
            forecast(&self.json, now)
        }
    }
}

/// How long to wait when something could not be fetched for the `failed`th time in a row.
pub fn again(failed: u32) -> std::time::Duration {
    let minutes = [1, 2, 5, 10, 30];
    std::time::Duration::from_secs(60 * minutes[(failed.max(1) as usize - 1).min(minutes.len() - 1)])
}

/// By what a server knows whether a document is still the one it sent. It says these words, and gets them back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub tag: String,
    pub changed: String,
}
impl Seen {
    pub fn read(text: &str) -> Seen {
        let mut l = text.lines().map(|l| l.chars().filter(|c| !c.is_control()).collect::<String>());
        Seen { tag: l.next().unwrap_or_default(), changed: l.next().unwrap_or_default() }
    }
    pub fn text(&self) -> String {
        format!("{}\n{}\n", self.tag, self.changed)
    }
    pub fn headers(&self) -> Vec<(&'static str, &str)> {
        [("If-None-Match", self.tag.as_str()), ("If-Modified-Since", self.changed.as_str())].into_iter().filter(|h| !h.1.is_empty()).collect()
    }
}

/// An earlier answer, read as if it were `now` (UTC).
fn forecast(json: &str, now: i64) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let there = now + v["utc_offset_seconds"].as_i64()?;
    let today = Date::of(there);
    let mut w = read(&v, &format!("{}T{:02}", today.key(), there.rem_euclid(86_400) / 3600))?;
    let (hour, temp, sky, _) = *w.hours.first()?;
    // How warm it feels moves along with how warm it is.
    (w.feels, w.temp, w.sky, w.day) = (w.feels + temp - w.temp, temp, sky, (6..21).contains(&hour));
    w.days.retain(|d| d.0 >= today);
    Some(w)
}
pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let now = v.get("current")?["time"].as_str()?;
    read(&v, now)
}
fn read(v: &Value, now: &str) -> Option<Weather> {
    let c = v.get("current")?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    let h = &v["hourly"];
    let hours = h["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter(|(_, t)| t.as_str().is_some_and(|t| t >= now.get(..13).unwrap_or(now)))
        .filter_map(|(i, t)| Some((t.as_str()?.get(11..13)?.parse().ok()?, h["temperature_2m"][i].as_f64()? as f32, sky(h["weather_code"][i].as_i64()?), f(&h["precipitation_probability"][i]))))
        // Counted at the end: an hour without a forecast is left out.
        .take(24)
        .collect();
    let d = &v["daily"];
    let days = d["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, t)| Some((Date::parse(t.as_str()?)?, f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), sky(d["weather_code"][i].as_i64()?))))
        .collect();
    Some(Weather {
        temp: f(&c["temperature_2m"]),
        feels: f(&c["apparent_temperature"]),
        wind: f(&c["wind_speed_10m"]),
        humidity: f(&c["relative_humidity_2m"]),
        sky: sky(c["weather_code"].as_i64()?),
        day: c["is_day"].as_i64() != Some(0),
        hours,
        days,
    })
}

/// The public contributions calendar of a GitHub profile: `(date, level 0-4, count)`, oldest first.
pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

/// `"key" "value"` pairs anywhere in a Valve KeyValues file.
pub fn vdf<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            q.next()?;
            let k = q.next()?;
            q.next()?;
            let v = q.next()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2}]}"#,
        );
        assert_eq!(t[1].region, "Ontario, Canada");
        assert!(towns(r#"{"results":[{"name":"Vinh","country_code":"VN","country":"Vietnam","latitude":18.6,"longitude":105.6}]}"#).is_empty());
        assert!(towns("{}").is_empty() && towns("x").is_empty());
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00"],"temperature_2m":[4,5,6],"weather_code":[3,61,0],"precipitation_probability":[1,2,3]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[1],"temperature_2m_max":[7],"weather_code":[95]}}"#,
        )
        .unwrap();
        assert_eq!((w.sky, w.hours.len(), w.hours[0].0, w.days[0].3), (Sky::Rain, 2, 11, Sky::Storm));
        assert!(weather("{}").is_none());
    }
    #[test]
    fn weather_from_the_disk() {
        let hours: Vec<String> = (0..48).map(|h| format!("\"2026-12-{:02}T{:02}:00\"", 24 + h / 24, h % 24)).collect();
        let nums = |f: fn(i32) -> i32| (0..48).map(|h| f(h).to_string()).collect::<Vec<_>>().join(",");
        let json = format!(
            r#"{{"utc_offset_seconds":25200,"current":{{"time":"2026-12-24T11:15","temperature_2m":5,"apparent_temperature":3,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1}},
          "hourly":{{"time":[{}],"temperature_2m":[{}],"weather_code":[{}],"precipitation_probability":[{}]}},
          "daily":{{"time":["2026-12-24","2026-12-25"],"temperature_2m_min":[1,2],"temperature_2m_max":[7,8],"weather_code":[95,0]}}}}"#,
            hours.join(","),
            nums(|h| h),
            nums(|_| 0),
            nums(|_| 0)
        );
        // 11:15 in Vietnam is 4:15 in UTC.
        let at = Date::new(2026, 12, 24).at(4 * 60 + 15);
        let hue = Town { name: "Huế".into(), region: String::new(), lat: 16.46, lon: 107.59 };
        let k = Kept { lat: hue.lat, lon: hue.lon, at, json };
        let k = serde_json::from_str::<Kept>(&serde_json::to_string(&k).unwrap()).unwrap();
        let w = k.read(&hue, at + 600).unwrap();
        assert_eq!((w.temp, w.sky, w.hours[0].0), (5.0, Sky::Rain, 11));
        // Ten hours later it is evening there, and warmer than it was.
        let w = k.read(&hue, at + 10 * 3600).unwrap();
        assert_eq!((w.temp, w.feels, w.sky, w.day, w.hours[0].0, w.hours.len(), w.days.len()), (21.0, 19.0, Sky::Clear, false, 21, 24, 2));
        // One day later.
        let late = Kept { at: at + 4 * 3600, ..k.clone() };
        let w = late.read(&hue, at + 13 * 3600).unwrap();
        assert_eq!((w.hours[0].0, w.days[0].0), (0, Date::new(2026, 12, 25)));
        assert!(k.read(&hue, at + Kept::LASTS).is_none() && k.read(&hue, at - 3600).is_none());
        let other = Town { lat: 21.0, ..hue.clone() };
        assert!(k.read(&other, at).is_none());
        assert_eq!((k.due(&hue, at), k.due(&hue, at + 600), k.due(&hue, at + 9999), k.due(&hue, at - 9), k.due(&other, at)), (1800, 1200, 0, 0, 0));
        assert!(Kept::default().read(&hue, 0).is_none());
    }
    #[test]
    fn asks_less_and_less_often() {
        let m: Vec<u64> = (0..8).map(|n| again(n).as_secs() / 60).collect();
        assert_eq!(m, [1, 1, 2, 5, 10, 30, 30, 30]);
    }
    #[test]
    fn what_the_server_said_goes_back() {
        let s = Seen { tag: "W/\"a1\"".into(), changed: "Thu, 24 Dec 2026 04:15:00 GMT".into() };
        assert_eq!(Seen::read(&s.text()), s);
        assert_eq!(s.headers(), [("If-None-Match", "W/\"a1\""), ("If-Modified-Since", "Thu, 24 Dec 2026 04:15:00 GMT")]);
        assert!(Seen::default().headers().is_empty() && Seen::read("").headers().is_empty());
        // Nothing in the file can add a header of its own.
        assert_eq!(Seen::read("a\rX: 1\nb").tag, "aX: 1");
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
}
