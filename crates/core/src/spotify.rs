//! The words exchanged with Spotify: signing in, looking for songs and saying which one to play. No calls are made here.
use crate::search::encode;
use crate::songs::Song;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Where the browser comes back to. Spotify wants to know it beforehand, but takes any other port in its place.
pub const PORT: u16 = 43821;
pub fn redirect(port: u16) -> String {
    format!("http://127.0.0.1:{port}/callback")
}
const SCOPES: &str = "user-read-playback-state user-modify-playback-state";
/// Where an app is registered.
pub const DASHBOARD: &str = "https://developer.spotify.com/dashboard/create";

/// 32 letters and digits, as shown on the page of the app.
pub fn client(s: &str) -> Option<String> {
    let s = s.trim();
    (s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tokens {
    /// The app they were given to.
    pub client: String,
    pub access: String,
    pub refresh: String,
    /// Seconds since 1970, UTC.
    pub until: i64,
    /// What the user is called there.
    pub name: String,
}

impl Tokens {
    pub fn read(b: &[u8]) -> Option<Tokens> {
        serde_json::from_slice(b).ok().filter(|t: &Tokens| !t.refresh.is_empty())
    }
    pub fn write(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }
}

pub fn form(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&")
}
/// Base64 as addresses can carry it.
pub fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..=c.len()).for_each(|i| out.push(SIGNS[(n >> (18 - 6 * i) & 63) as usize] as char));
    }
    out
}
pub fn sign_in(accounts: &str, client: &str, redirect: &str, challenge: &str, state: &str) -> String {
    let q = form(&[
        ("client_id", client),
        ("response_type", "code"),
        ("redirect_uri", redirect),
        ("scope", SCOPES),
        ("code_challenge_method", "S256"),
        ("code_challenge", challenge),
        ("state", state),
    ]);
    format!("{accounts}/authorize?{q}")
}
/// What the browser brings back: the code, or what it says instead. `None`: that was something else, like a request for an icon.
pub fn callback(line: &str, state: &str) -> Option<Result<String, String>> {
    let (path, q) = line.split_whitespace().nth(1)?.split_once('?')?;
    if path != "/callback" {
        return None;
    }
    let get = |k: &str| q.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| decode(p.1));
    // Whoever does not know what was sent out has nothing to say here.
    if get("state").as_deref() != Some(state) {
        return None;
    }
    Some(get("code").filter(|c| !c.is_empty()).ok_or_else(|| get("error").unwrap_or_default()))
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 2;
            }
            (b'+', _) => out.push(b' '),
            (c, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
/// Take over what the token page answers. The key for the next time is only there when it has changed.
pub fn tokens(json: &str, now: i64, was: &Tokens) -> Option<Tokens> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from);
    let lasts = v.get("expires_in").and_then(Value::as_i64).unwrap_or(3600).clamp(60, 86_400);
    Some(Tokens { access: text("access_token")?, refresh: text("refresh_token").unwrap_or_else(|| was.refresh.clone()), until: now + lasts - 60, ..was.clone() })
}
pub fn name(json: &str) -> String {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    ["display_name", "id"].iter().find_map(|k| v.get(k).and_then(Value::as_str).filter(|s| !s.trim().is_empty())).unwrap_or("Spotify").trim().to_string()
}

/// More are not given at once.
pub const PAGE: usize = 10;
pub fn search(q: &str, from: usize) -> String {
    format!("/v1/search?type=track&limit={PAGE}&offset={from}&q={}", encode(q))
}
pub fn songs(json: &str) -> Option<Vec<Song>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let uri = |v: &Value, kind: &str| Some(text(v, "uri")).filter(|u| is_uri(u, kind));
    let song = |t: &Value| {
        let artists: Vec<String> = t.get("artists")?.as_array()?.iter().map(|a| text(a, "name")).filter(|n| !n.is_empty()).collect();
        let album = t.get("album").cloned().unwrap_or_default();
        // Small, but not smaller than it is shown.
        let covers = album.get("images").and_then(Value::as_array).cloned().unwrap_or_default();
        let wide = |i: &&Value| i.get("width").and_then(Value::as_i64).unwrap_or(9999);
        let cover = covers.iter().filter(|i| wide(i) >= 64).min_by_key(wide).map(|i| text(i, "url")).filter(|u| u.starts_with("https://"));
        Some(Song {
            title: Some(text(t, "name")).filter(|n| !n.is_empty())?,
            artist: artists.join(", "),
            cover: cover.unwrap_or_default(),
            secs: t.get("duration_ms").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) / 1000.0,
            uri: uri(t, "track")?,
            album: uri(&album, "album").unwrap_or_default(),
        })
    };
    Some(v.get("tracks")?.get("items")?.as_array()?.iter().filter_map(song).collect())
}
fn is_uri(s: &str, kind: &str) -> bool {
    s.strip_prefix("spotify:").and_then(|s| s.strip_prefix(kind)).and_then(|s| s.strip_prefix(':')).is_some_and(|i| !i.is_empty() && i.len() <= 40 && i.bytes().all(|b| b.is_ascii_alphanumeric()))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub computer: bool,
    pub active: bool,
}
pub fn devices(json: &str) -> Vec<Device> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let flag = |d: &Value, k: &str| d.get(k).and_then(Value::as_bool).unwrap_or(false);
    let text = |d: &Value, k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let all = v.get("devices").and_then(Value::as_array).cloned().unwrap_or_default();
    // Some do not let others tell them what to play.
    all.iter().filter(|d| !flag(d, "is_restricted")).map(|d| Device { id: text(d, "id"), name: text(d, "name"), computer: text(d, "type").eq_ignore_ascii_case("computer"), active: flag(d, "is_active") }).filter(|d| !d.id.is_empty()).collect()
}
/// Where to play: here. Another computer or a phone would start to sing in another room.
pub fn here<'a>(all: &'a [Device], computer: &str) -> Option<&'a Device> {
    let mine: Vec<&Device> = all.iter().filter(|d| d.computer).collect();
    mine.iter().find(|d| d.name.eq_ignore_ascii_case(computer)).or_else(|| mine.first().filter(|d| mine.len() == 1 && !d.name.to_lowercase().starts_with("web player"))).copied()
}

/// `whole`: the rest of the album follows.
pub fn play(s: &Song, whole: bool) -> String {
    if whole && !s.album.is_empty() {
        json!({ "context_uri": s.album, "offset": { "uri": s.uri }, "position_ms": 0 }).to_string()
    } else {
        json!({ "uris": [s.uri], "position_ms": 0 }).to_string()
    }
}

/// Why something did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum No {
    /// Nobody has answered.
    Silence,
    /// The user has to sign in, once more or for the first time.
    SignIn,
    /// Only for those who pay.
    Premium,
    /// The app does not know this user.
    Stranger,
    /// Spotify is not running here.
    Nowhere,
    /// Asked too often.
    Often,
    /// The user has said no, or closed the page.
    Refused,
    /// Another attempt has begun.
    Over,
    Other,
}
pub fn why(code: u32, body: &str) -> No {
    let b = body.to_lowercase();
    match code {
        401 => No::SignIn,
        400 if b.contains("invalid_grant") || b.contains("invalid_client") => No::SignIn,
        403 if b.contains("premium") => No::Premium,
        403 if b.contains("not registered") || b.contains("developer dashboard") || b.contains("allowlist") => No::Stranger,
        404 if b.contains("device") => No::Nowhere,
        429 => No::Often,
        _ => No::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_in() {
        assert_eq!([base64(b""), base64(b"f"), base64(b"fo"), base64(b"foo"), base64(&[0xfb, 0xff])], ["", "Zg", "Zm8", "Zm9v", "-_8"]);
        assert_eq!(client(" 0123456789abcdef0123456789ABCDEF\n").as_deref(), Some("0123456789abcdef0123456789abcdef"));
        assert!(client("0123").is_none() && client("https://developer.spotify.com/xx").is_none() && client("").is_none());
        let u = sign_in("https://a.b", "id", &redirect(5), "ch", "st");
        assert!(u.starts_with("https://a.b/authorize?client_id=id&") && u.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A5%2Fcallback") && u.contains("playback-state%20user-modify"), "{u}");
        assert_eq!(callback("GET /callback?code=a%2Fb&state=s HTTP/1.1", "s"), Some(Ok("a/b".into())));
        assert_eq!(callback("GET /callback?error=access_denied&state=s HTTP/1.1", "s"), Some(Err("access_denied".into())));
        for other in ["", "GET", "GET /favicon.ico HTTP/1.1", "GET /callback HTTP/1.1", "GET /callback?code=a&state=x HTTP/1.1", "GET /x?code=a&state=s HTTP/1.1"] {
            assert_eq!(callback(other, "s"), None, "{other}");
        }
        let was = Tokens { client: "c".into(), refresh: "old".into(), name: "Đạt".into(), ..Default::default() };
        let t = tokens(r#"{"access_token":"a","expires_in":3600}"#, 1000, &was).unwrap();
        assert_eq!((t.access.as_str(), t.refresh.as_str(), t.until, t.name.as_str()), ("a", "old", 4540, "Đạt"));
        assert_eq!(tokens(r#"{"access_token":"a","refresh_token":"new"}"#, 0, &was).unwrap().refresh, "new");
        assert_eq!(tokens(r#"{"error":"invalid_grant"}"#, 0, &was), None);
        assert_eq!([name(r#"{"display_name":"Đạt","id":"x"}"#), name(r#"{"display_name":null,"id":"x"}"#), name("")], ["Đạt", "x", "Spotify"]);
    }
    #[test]
    fn finding() {
        let one = r#"{"name":"Hello","duration_ms":295500,"uri":"spotify:track:4PTG3Z6ehGkBFwjybzWkR8","artists":[{"name":"Adele"},{"name":"X"}],
            "album":{"uri":"spotify:album:0K4pIOOsfJ9lK8OjrZfXzd","images":[{"width":640,"url":"https://i/1"},{"width":300,"url":"https://i/2"},{"width":64,"url":"https://i/3"}]}}"#;
        let v = songs(&format!(r#"{{"tracks":{{"items":[{one},null,{{"name":"x","artists":[],"uri":"spotify:track:../y"}}]}}}}"#)).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].title.as_str(), v[0].artist.as_str(), v[0].cover.as_str(), v[0].secs), ("Hello", "Adele, X", "https://i/3", 295.5));
        assert_eq!(play(&v[0], true), r#"{"context_uri":"spotify:album:0K4pIOOsfJ9lK8OjrZfXzd","offset":{"uri":"spotify:track:4PTG3Z6ehGkBFwjybzWkR8"},"position_ms":0}"#);
        assert_eq!(play(&v[0], false), r#"{"uris":["spotify:track:4PTG3Z6ehGkBFwjybzWkR8"],"position_ms":0}"#);
        assert!(songs("{}").is_none() && songs("").is_none());
    }
    #[test]
    fn plays_here_and_nowhere_else() {
        let d = |n: &str, computer, active| Device { id: n.into(), name: n.into(), computer, active };
        let at = |v: &[Device]| here(v, "DESKTOP-1").map(|d| d.name.clone());
        assert_eq!(at(&[d("Phone", false, true), d("Laptop", true, false), d("desktop-1", true, false)]).as_deref(), Some("desktop-1"));
        // It can have been given another name.
        assert_eq!(at(&[d("Phone", false, true), d("My PC", true, false)]).as_deref(), Some("My PC"));
        assert_eq!(at(&[d("Phone", false, true)]), None);
        assert_eq!(at(&[d("Web Player (Chrome)", true, true)]), None);
        assert_eq!(at(&[d("A", true, true), d("B", true, false)]), None);
        let v = devices(r#"{"devices":[{"id":"1","is_active":true,"is_restricted":false,"name":"A","type":"Computer"},{"id":"2","is_restricted":true,"name":"B","type":"Computer"},{"id":null}]}"#);
        assert_eq!(v, [Device { id: "1".into(), name: "A".into(), computer: true, active: true }]);
        assert!(devices("").is_empty());
    }
    #[test]
    fn reasons() {
        assert_eq!(why(401, ""), No::SignIn);
        assert_eq!(why(400, r#"{"error":"invalid_grant"}"#), No::SignIn);
        assert_eq!(why(403, r#"{"error":{"message":"Player command failed: Premium required","reason":"PREMIUM_REQUIRED"}}"#), No::Premium);
        assert_eq!(why(403, "User not registered in the Developer Dashboard"), No::Stranger);
        assert_eq!(why(404, r#"{"error":{"reason":"NO_ACTIVE_DEVICE"}}"#), No::Nowhere);
        assert_eq!((why(429, ""), why(500, "")), (No::Often, No::Other));
    }
}
