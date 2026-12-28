//! Lyrics with a time for every line, as LRCLIB (lrclib.net) gives them.

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Seconds from the start of the song.
    pub at: f64,
    pub text: String,
}

/// What to ask, most exact first, with how far the length may be off. Spotify adds to titles what
/// LRCLIB does not have (" - Remastered 2011", "(feat. …)") and lists every artist.
pub fn searches(title: &str, artist: &str) -> Vec<(String, f64)> {
    use crate::search::encode;
    let base = "https://lrclib.net/api/search?";
    let (short, main) = (clean(title), artist.split([',', ';', '&']).next().unwrap_or(artist).trim());
    let by_name = |t: &str, a: &str| format!("{base}track_name={}&artist_name={}", encode(t), encode(a));
    let mut out = vec![(by_name(title, artist), 12.0), (by_name(&short, main), 12.0)];
    out.push((format!("{base}q={}", encode(&format!("{short} {main}"))), 8.0));
    // By the title alone only a version of just this length can be trusted.
    out.push((format!("{base}track_name={}", encode(&short)), 2.0));
    let mut seen = std::collections::HashSet::new();
    out.retain(|x| seen.insert(x.0.clone()));
    out
}

/// A title without what was added to tell releases apart.
fn clean(title: &str) -> String {
    let mut t = title.split(" - ").next().unwrap_or(title);
    for mark in [" (", " [", " feat.", " ft."] {
        t = t.split(mark).next().unwrap_or(t);
    }
    let t = t.trim();
    if t.is_empty() {
        title.to_string()
    } else {
        t.to_string()
    }
}

/// `[mm:ss.xx] words`, one or more stamps before each line.
pub fn parse(lrc: &str) -> Vec<Line> {
    let mut out = vec![];
    for row in lrc.lines() {
        let (mut rest, mut stamps) = (row.trim(), vec![]);
        while let Some((stamp, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some((m, s)) = stamp.split_once(':') else { break };
            let (Ok(m), Ok(s)) = (m.parse::<u32>(), s.parse::<f64>()) else { break };
            stamps.push(m as f64 * 60.0 + s);
            rest = after.trim_start();
        }
        out.extend(stamps.into_iter().map(|at| Line { at, text: rest.to_string() }));
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// From the answer to a search: the timed lyrics of the version whose length is closest.
pub fn pick(json: &str, duration: f64, within: f64) -> Vec<Line> {
    let Ok(serde_json::Value::Array(all)) = serde_json::from_str(json) else { return vec![] };
    let off = |v: &serde_json::Value| (v["duration"].as_f64().unwrap_or(0.0) - duration).abs();
    all.iter()
        .filter(|v| v["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty()))
        // Another cut of the song would run ahead or behind.
        .filter(|v| duration <= 0.0 || off(v) <= within)
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .and_then(|v| v["syncedLyrics"].as_str())
        .map(parse)
        .unwrap_or_default()
}

/// The line being sung at `t` and how much of it has passed, 0 to 1. LRC times lines, not words.
pub fn at(lines: &[Line], t: f64) -> Option<(usize, f32)> {
    let i = lines.partition_point(|l| l.at <= t).checked_sub(1)?;
    let next = lines.get(i + 1).map_or(lines[i].at + 5.0, |l| l.at);
    // Singing ends before a long pause does.
    let sung = (next - lines[i].at).min(1.0 + lines[i].text.chars().count() as f64 * 0.11).max(0.3);
    Some((i, ((t - lines[i].at) / sung).clamp(0.0, 1.0) as f32))
}

/// Break a line into rows no wider than `width`, between words where there are any.
pub fn rows(text: &str, width: f32, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut row = String::new();
    for word in text.split_whitespace() {
        let longer = if row.is_empty() { word.to_string() } else { format!("{row} {word}") };
        if measure(&longer) <= width {
            row = longer;
            continue;
        }
        if !row.is_empty() {
            out.push(std::mem::take(&mut row));
        }
        // Some languages put no spaces between words.
        for c in word.chars() {
            row.push(c);
            if row.chars().count() > 1 && measure(&row) > width {
                row.pop();
                out.push(std::mem::replace(&mut row, c.to_string()));
            }
        }
    }
    if !row.is_empty() || out.is_empty() {
        out.push(row);
    }
    out
}

/// How far the words of a song are moved, in thousandths of a second, for songs whose lyrics run ahead or behind.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Shifts {
    /// The one changed last at the end.
    songs: Vec<(String, i32)>,
}
impl Shifts {
    const MOST: usize = 500;
    const FARTHEST: i32 = 15_000;
    pub fn get(&self, song: &str) -> i32 {
        self.songs.iter().rev().find(|s| s.0 == song).map_or(0, |s| s.1.clamp(-Self::FARTHEST, Self::FARTHEST))
    }
    pub fn set(&mut self, song: &str, ms: i32) {
        self.songs.retain(|s| s.0 != song);
        let ms = ms.clamp(-Self::FARTHEST, Self::FARTHEST);
        if ms != 0 {
            self.songs.push((song.to_string(), ms));
        }
        self.songs.drain(..self.songs.len().saturating_sub(Self::MOST));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read_in_order_and_followed() {
        let l = parse("[ar:x]\n[00:12.50] second\n[00:01.00]first\n[01:00.00][00:30.00] again");
        assert_eq!(l.iter().map(|l| (l.at, l.text.as_str())).collect::<Vec<_>>(), [(1.0, "first"), (12.5, "second"), (30.0, "again"), (60.0, "again")]);
        assert_eq!(at(&l, 0.5), None);
        assert_eq!(at(&l, 1.0), Some((0, 0.0)));
        assert_eq!(at(&l, 13.0).map(|x| x.0), Some(1));
    }

    #[test]
    fn long_lines_are_broken_between_words() {
        let w = |s: &str| s.chars().count() as f32;
        assert_eq!(rows("one two three", 7.0, w), ["one two", "three"]);
        assert_eq!(rows("short", 7.0, w), ["short"]);
        assert_eq!(rows("", 7.0, w), [""]);
        assert_eq!(rows("\u{6b4c}\u{8a5e}\u{6b4c}\u{8a5e}\u{6b4c}", 2.0, w), ["\u{6b4c}\u{8a5e}", "\u{6b4c}\u{8a5e}", "\u{6b4c}"]);
        assert_eq!(rows("a", 0.0, w), ["a"]);
    }
    #[test]
    fn a_song_keeps_how_far_its_words_were_moved() {
        let mut s = Shifts::default();
        s.set("a", 250);
        s.set("b", -500);
        s.set("a", 500);
        assert_eq!((s.get("a"), s.get("b"), s.get("c")), (500, -500, 0));
        s.set("a", 0);
        assert_eq!(s, Shifts { songs: vec![("b".into(), -500)] });
        (0..700).for_each(|i| s.set(&i.to_string(), 99_999));
        assert_eq!((s.songs.len(), s.get("b"), s.get("699")), (500, 0, 15_000));
    }
    #[test]
    fn titles_are_cleaned_for_a_second_try() {
        assert_eq!(clean("Song - Remastered 2011"), "Song");
        assert_eq!(clean("Bài Hát (feat. Ai Đó)"), "Bài Hát");
        assert_eq!(searches("Song", "A").len(), 3);
    }

    #[test]
    fn the_closest_length_wins() {
        let j = r#"[{"duration":300,"syncedLyrics":"[00:01.00]long"},{"duration":201,"syncedLyrics":"[00:01.00]right"},{"duration":200,"syncedLyrics":null}]"#;
        assert_eq!(pick(j, 200.0, 4.0)[0].text, "right");
        assert!(pick(j, 100.0, 4.0).is_empty() && pick("nonsense", 1.0, 4.0).is_empty());
    }
}
