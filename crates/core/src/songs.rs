//! Finding a song by its name, and telling whether it is the one that plays. Nobody lets a program search Spotify
//! without an account and a key, so open catalogues are asked what there is, and Spotify only plays it.
use crate::search::encode;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// Address of a small picture, or nothing.
    pub cover: String,
    pub secs: f64,
    /// What Spotify calls the song and its album, if it was asked itself.
    pub uri: String,
    pub album: String,
}

pub const MOST: usize = 25;

pub fn deezer(q: &str) -> String {
    format!("https://api.deezer.com/search?limit={MOST}&q={}", encode(q))
}
/// `country`: two letters.
pub fn itunes(q: &str, country: &str) -> String {
    let country = if country.len() == 2 && country.bytes().all(|b| b.is_ascii_alphabetic()) { country } else { "US" };
    format!("https://itunes.apple.com/search?media=music&entity=song&limit={MOST}&country={country}&term={}", encode(q))
}

/// The answer of either of them. `None`: it is no list of songs, as when somebody has asked too often.
pub fn read(json: &str) -> Option<Vec<Song>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let safe = |url: String| if url.starts_with("https://") { url } else { String::new() };
    let number = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).filter(|n| n.is_finite() && *n > 0.0).unwrap_or(0.0);
    let all: Vec<Song> = if let Some(list) = v.get("data").and_then(Value::as_array) {
        let of = |s: &Value| Song {
            title: text(s, "title"),
            artist: s.get("artist").map_or(String::new(), |a| text(a, "name")),
            cover: s.get("album").map_or(String::new(), |a| safe(text(a, "cover_medium"))),
            secs: number(s, "duration"),
            ..Default::default()
        };
        list.iter().map(of).collect()
    } else {
        let of =
            |s: &Value| Song { title: text(s, "trackName"), artist: text(s, "artistName"), cover: safe(text(s, "artworkUrl100")), secs: number(s, "trackTimeMillis") / 1000.0, ..Default::default() };
        v.get("results")?.as_array()?.iter().map(of).collect()
    };
    // The same song stands on its album, on a single and on ten collections.
    let mut out: Vec<Song> = vec![];
    for s in all {
        if !s.title.is_empty() && !out.iter().any(|o| plain(&o.title) == plain(&s.title) && plain(&o.artist) == plain(&s.artist)) {
            out.push(s);
        }
    }
    out.truncate(MOST);
    Some(out)
}

/// What to ask ListenBrainz for the numbers Spotify has for a song.
pub const NUMBERS: &str = "https://labs.api.listenbrainz.org/spotify-id-from-metadata/json";
pub fn ask_numbers(s: &Song) -> String {
    serde_json::json!([{ "artist_name": s.artist, "release_name": "", "track_name": bare(&s.title) }]).to_string()
}
pub fn number(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let ids = v.as_array()?.iter().find_map(|r| r.get("spotify_track_ids")?.as_array())?;
    // It becomes part of an address, so nothing else gets through.
    ids.iter().filter_map(Value::as_str).find(|i| i.len() == 22 && i.bytes().all(|b| b.is_ascii_alphanumeric())).map(String::from)
}

/// Without what stands in brackets at the end: who else sings, or which year it was polished.
fn bare(title: &str) -> &str {
    let cut = title.find(" (").into_iter().chain(title.find(" [")).chain(title.find(" - ")).min();
    cut.map_or(title, |i| &title[..i]).trim()
}
/// What to look for in a player.
pub fn words(s: &Song) -> String {
    format!("{} {}", bare(&s.title), s.artist).trim().to_string()
}
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Whether what plays is that song. Every player writes the names a little differently.
pub fn same(s: &Song, title: &str, artist: &str) -> bool {
    let near = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && (a.contains(b) || b.contains(a));
    near(&plain(bare(&s.title)), &plain(bare(title))) && (artist.trim().is_empty() || s.artist.is_empty() || near(&plain(&s.artist), &plain(artist)) || first(artist) == first(&s.artist))
}
fn first(artists: &str) -> String {
    plain(artists.split([',', '&', ';']).next().unwrap_or(""))
}

/// Which of the buttons in a window plays the song, by their names: “Play X by Y”.
pub fn button<'a>(names: impl Iterator<Item = &'a str>, s: &Song) -> Option<usize> {
    let (title, artist) = (plain(bare(&s.title)), first(&s.artist));
    if title.is_empty() {
        return None;
    }
    let mut only_title = None;
    for (i, n) in names.enumerate() {
        let lower = n.trim().to_lowercase();
        let Some(rest) = ["play ", "phát "].iter().find_map(|w| lower.strip_prefix(w)) else { continue };
        let rest = plain(rest);
        if !rest.starts_with(&title) {
            continue;
        }
        if !artist.is_empty() && rest.contains(&artist) {
            return Some(i);
        }
        // An album can be called like the song, but then nobody is named.
        only_title = only_title.or((rest == title).then_some(i));
    }
    only_title
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(t: &str, a: &str) -> Song {
        Song { title: t.into(), artist: a.into(), ..Default::default() }
    }

    #[test]
    fn both_catalogues() {
        let d = r#"{"data":[{"title":"Hello","duration":295,"artist":{"name":"Adele"},"album":{"cover_medium":"https://x.y/1.jpg"}},
            {"title":"HELLO","duration":296,"artist":{"name":"Adele"},"album":{}},{"title":"","artist":{}},{"title":"Hello","artist":{"name":"Lionel Richie"},"album":{"cover_medium":"http://x.y/2.jpg"}}]}"#;
        let v = read(d).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], Song { title: "Hello".into(), artist: "Adele".into(), cover: "https://x.y/1.jpg".into(), secs: 295.0, ..Default::default() });
        assert_eq!((v[1].cover.as_str(), v[1].secs), ("", 0.0));
        let i = r#"{"resultCount":1,"results":[{"trackName":"Lạc Trôi","artistName":"Sơn Tùng M-TP","artworkUrl100":"https://a.b/c.jpg","trackTimeMillis":232500}]}"#;
        assert_eq!(read(i).unwrap()[0], Song { title: "Lạc Trôi".into(), artist: "Sơn Tùng M-TP".into(), cover: "https://a.b/c.jpg".into(), secs: 232.5, ..Default::default() });
        assert_eq!(read(r#"{"data":[]}"#), Some(vec![]));
        for bad in ["", "[]", "{}", r#"{"error":{"code":4}}"#, r#"{"data":5}"#] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
    #[test]
    fn addresses() {
        assert!(deezer("a & b").ends_with("&q=a%20%26%20b"));
        assert!(itunes("x", "VN").contains("country=VN"));
        assert!(itunes("x", "V&").contains("country=US"));
        assert_eq!(words(&song("Hello (feat. X) [Live]", "Adele")), "Hello Adele");
    }
    #[test]
    fn numbers() {
        let id = "4PTG3Z6ehGkBFwjybzWkR8";
        assert_eq!(number(&format!(r#"[{{"artist_name":"a","spotify_track_ids":["bad/one","{id}"]}}]"#)).as_deref(), Some(id));
        for bad in ["", "[]", "{}", r#"[{"spotify_track_ids":[]}]"#, r#"[{"spotify_track_ids":["x"]}]"#] {
            assert_eq!(number(bad), None);
        }
    }
    #[test]
    fn the_same_song() {
        let s = song("Chúng Ta Của Tương Lai", "Sơn Tùng M-TP");
        assert!(same(&s, "Chúng ta của tương lai", "Sơn Tùng M-TP"));
        assert!(same(&song("Stay (feat. X)", "A, B"), "Stay - Remastered 2011", "A"));
        assert!(!same(&s, "Lạc Trôi", "Sơn Tùng M-TP") && !same(&song("Hello", "Adele"), "Hello", "Lionel Richie") && !same(&s, "", ""));
    }
    #[test]
    fn the_right_button() {
        let s = song("Hello", "Adele");
        let at = |v: &[&str]| button(v.iter().copied(), &s);
        assert_eq!(at(&["Play", "More options for Hello by Adele", "Play Hello by Lionel Richie", "Play Hello by Adele"]), Some(3));
        assert_eq!(at(&["Phát", "Phát Hello của Adele"]), Some(1));
        assert_eq!(at(&["Play Hello", "Pause Hello by Adele"]), Some(0));
        // Never the one that only goes on with what was on.
        assert_eq!(at(&["Play", "Phát", "Play Jello by Adele", "Pause Hello by Adele", ""]), None);
        assert_eq!(button(["Play x"].into_iter(), &song("(", "")), None);
    }
}
