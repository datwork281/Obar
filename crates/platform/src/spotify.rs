//! Spotify itself, by the way it offers to others: signed in once, it is told what to play, and none of its windows is
//! needed for that. What proves who is asking stays on this computer and can only be read by this user.
use crate::{util, web};
use smooth_core::songs::Song;
use smooth_core::spotify::{self as words, No, Tokens};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

type Answer<T> = std::result::Result<T, No>;

/// Where the two halves of Spotify are. A test has its own.
struct Places {
    accounts: String,
    api: String,
}
fn places() -> Places {
    #[cfg(test)]
    if let Some(p) = tests::PLACE.lock().unwrap().clone() {
        return Places { accounts: p.clone(), api: p };
    }
    Places { accounts: "https://accounts.spotify.com".into(), api: "https://api.spotify.com".into() }
}

fn file() -> PathBuf {
    util::data_dir().join("spotify.bin")
}
/// Lock it with the account of this user, or open it again.
fn seal(b: &[u8], lock: bool) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        if lock {
            CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        }
        .ok()?;
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        Some(bytes)
    }
}

/// Held while it is renewed, so that two threads do not both use up the same key.
static TOKENS: Mutex<Option<Tokens>> = Mutex::new(None);
/// Where the last song was played, to save asking.
static DEVICE: Mutex<Option<String>> = Mutex::new(None);

fn held() -> std::sync::MutexGuard<'static, Option<Tokens>> {
    let mut t = TOKENS.lock().unwrap_or_else(|e| e.into_inner());
    if t.is_none() {
        *t = std::fs::read(file()).ok().and_then(|b| seal(&b, false)).and_then(|b| Tokens::read(&b));
    }
    t
}
fn keep(t: &Tokens) -> bool {
    seal(&t.write(), true).is_some_and(|b| smooth_core::store::write_atomic(&file(), &b).is_ok())
}

/// Who is signed in, if anybody is.
pub fn who() -> Option<String> {
    held().as_ref().map(|t| t.name.clone())
}
pub fn forget() {
    *TOKENS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *DEVICE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let _ = std::fs::remove_file(file());
}

fn token_page(pairs: &[(&str, &str)], was: &Tokens) -> Answer<Tokens> {
    let url = format!("{}/api/token", places().accounts);
    let (code, body) = web::call("POST", &url, &[("Content-Type", "application/x-www-form-urlencoded")], Some(words::form(pairs).as_bytes())).map_err(|_| No::Silence)?;
    if code != 200 {
        return Err(words::why(code, &body));
    }
    words::tokens(&body, util::now(), was).ok_or(No::Other)
}
/// Something to show at the door. `fresh`: the one there is has been turned down.
fn access(fresh: Option<&str>) -> Answer<String> {
    let mut held = held();
    let t = held.as_ref().ok_or(No::SignIn)?;
    if util::now() < t.until && fresh != Some(t.access.as_str()) {
        return Ok(t.access.clone());
    }
    let new = token_page(&[("grant_type", "refresh_token"), ("refresh_token", &t.refresh), ("client_id", &t.client)], t);
    match new {
        Ok(t) => {
            keep(&t);
            let a = t.access.clone();
            *held = Some(t);
            Ok(a)
        }
        Err(e) => {
            // It is good for half a year, or until the user takes it back. Then only signing in again helps.
            if e == No::SignIn {
                *held = None;
                let _ = std::fs::remove_file(file());
            }
            Err(e)
        }
    }
}
fn ask(method: &str, path: &str, body: Option<&str>) -> Answer<String> {
    let mut turned_down: Option<String> = None;
    loop {
        let token = access(turned_down.as_deref())?;
        let bearer = format!("Bearer {token}");
        let headers = [("Authorization", bearer.as_str()), ("Content-Type", "application/json")];
        let (code, text) = web::call(method, &format!("{}{path}", places().api), &headers, Some(body.unwrap_or("").as_bytes())).map_err(|_| No::Silence)?;
        match code {
            200..=299 => return Ok(text),
            401 if turned_down.is_none() => turned_down = Some(token),
            _ => return Err(words::why(code, &text)),
        }
    }
}

/// The latest attempt to sign in. An earlier one stops waiting.
static ATTEMPT: AtomicU32 = AtomicU32::new(0);

/// Let the user sign in with the browser, and wait for that. Returns their name.
pub fn connect(client: &str, open: impl Fn(&str)) -> Answer<String> {
    let mine = ATTEMPT.fetch_add(1, SeqCst) + 1;
    let door = TcpListener::bind(("127.0.0.1", words::PORT)).or_else(|_| TcpListener::bind(("127.0.0.1", 0))).map_err(|_| No::Other)?;
    door.set_nonblocking(true).map_err(|_| No::Other)?;
    let back = words::redirect(door.local_addr().map_err(|_| No::Other)?.port());
    let mut dice = [0u8; 48];
    unsafe { BCryptGenRandom(None, &mut dice, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|_| No::Other)?;
    let (secret, state) = (words::base64(&dice[..32]), words::base64(&dice[32..]));
    let mut sum = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, secret.as_bytes(), &mut sum) }.ok().map_err(|_| No::Other)?;
    open(&words::sign_in(&places().accounts, client, &back, &words::base64(&sum), &state));

    let since = Instant::now();
    let code = loop {
        if ATTEMPT.load(SeqCst) != mine {
            return Err(No::Over);
        }
        if since.elapsed() > Duration::from_secs(300) {
            return Err(No::Refused);
        }
        let Ok((s, _)) = door.accept() else {
            std::thread::sleep(Duration::from_millis(80));
            continue;
        };
        let _ = (s.set_nonblocking(false), s.set_read_timeout(Some(Duration::from_secs(3))), s.set_write_timeout(Some(Duration::from_secs(3))));
        let mut line = String::new();
        let _ = BufReader::new((&s).take(8192)).read_line(&mut line);
        let said = words::callback(&line, &state);
        let page = match &said {
            Some(Ok(_)) => smooth_core::i18n::tr("Obar is connected to Spotify. You can close this page."),
            Some(Err(_)) => smooth_core::i18n::tr("Not connected. You can try again in Obar."),
            None => "",
        };
        let html = format!("<!doctype html><meta charset=utf-8><title>Obar</title><body style=\"font:18px system-ui;text-align:center;padding:20vh 24px;background:#17171b;color:#fff\">{page}");
        let status = if said.is_some() { "200 OK" } else { "404 Not Found" };
        let _ = (&s).write_all(format!("HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}", html.len()).as_bytes());
        match said {
            Some(Ok(code)) => break code,
            Some(Err(_)) => return Err(No::Refused),
            None => {}
        }
    };
    let was = Tokens { client: client.into(), ..Default::default() };
    let t = token_page(&[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &back), ("client_id", client), ("code_verifier", &secret)], &was)?;
    if t.refresh.is_empty() {
        return Err(No::Other);
    }
    *TOKENS.lock().unwrap_or_else(|e| e.into_inner()) = Some(t);
    let name = match ask("GET", "/v1/me", None) {
        Ok(me) => words::name(&me),
        Err(e) => {
            forget();
            return Err(e);
        }
    };
    if let Some(t) = held().as_mut() {
        t.name = name.clone();
        keep(t);
    }
    Ok(name)
}

pub fn search(q: &str, from: usize) -> Answer<Vec<Song>> {
    words::songs(&ask("GET", &words::search(q, from), None)?).ok_or(No::Other)
}

fn find_device() -> Answer<Option<String>> {
    let all = words::devices(&ask("GET", "/v1/me/player/devices", None)?);
    let me = std::env::var("COMPUTERNAME").unwrap_or_default();
    let d = words::here(&all, &me).map(|d| d.id.clone());
    DEVICE.lock().unwrap_or_else(|e| e.into_inner()).clone_from(&d);
    Ok(d)
}
/// Have everything at hand before a song is chosen.
pub fn ready() {
    let _ = find_device();
}

/// Play it on this computer. `start`: opens Spotify, out of sight, when it is not running.
pub fn play(s: &Song, start: impl Fn()) -> Answer<()> {
    let tell = |d: &str| {
        let path = format!("/v1/me/player/play?device_id={}", smooth_core::search::encode(d));
        match ask("PUT", &path, Some(&words::play(s, true))) {
            // Some songs cannot be played as part of their album.
            Err(No::Other) => ask("PUT", &path, Some(&words::play(s, false))),
            x => x,
        }
    };
    let known = DEVICE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(d) = known {
        match tell(&d) {
            Ok(_) => return Ok(()),
            // It has been closed since, or has another number.
            Err(No::Nowhere | No::Other) => {}
            Err(e) => return Err(e),
        }
    }
    let mut here = find_device()?;
    if here.is_none() {
        start();
        let since = Instant::now();
        while here.is_none() && since.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(700));
            here = find_device()?;
        }
    }
    let d = here.ok_or(No::Nowhere)?;
    match tell(&d) {
        // Just started, it may be listed a moment before it listens.
        Err(No::Nowhere) => {
            std::thread::sleep(Duration::from_millis(1200));
            tell(&d).map(drop)
        }
        x => x.map(drop),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub static PLACE: Mutex<Option<String>> = Mutex::new(None);

    /// Something that answers like Spotify does, and remembers what it was asked.
    fn stand_in(log: std::sync::Arc<Mutex<Vec<String>>>, device: std::sync::Arc<Mutex<bool>>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(&s);
                let (mut head, mut length) = (String::new(), 0usize);
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) < 3 {
                        break;
                    }
                    if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                        length = n.trim().parse().unwrap();
                    }
                    head += &line;
                }
                let mut body = vec![0; length];
                r.read_exact(&mut body).unwrap();
                let body = String::from_utf8(body).unwrap();
                let first = head.lines().next().unwrap_or("").trim_end_matches(" HTTP/1.1").to_string();
                let good = head.contains("Bearer second");
                let there = *device.lock().unwrap();
                let (code, text) = match first.as_str() {
                    "POST /api/token" if body.contains("grant_type=authorization_code") && body.contains("code=the%20code") && body.contains("code_verifier=") => {
                        (200, r#"{"access_token":"first","refresh_token":"r1","expires_in":3600}"#)
                    }
                    "POST /api/token" if body.contains("refresh_token=r1") => (200, r#"{"access_token":"second","refresh_token":"r2","expires_in":3600}"#),
                    "POST /api/token" => (400, r#"{"error":"invalid_grant"}"#),
                    // The first token has been taken back already.
                    _ if !good => (401, "{}"),
                    "GET /v1/me" => (200, r#"{"display_name":"Đạt","id":"d"}"#),
                    "GET /v1/me/player/devices" if there => (200, r#"{"devices":[{"id":"dev","name":"x","type":"Computer","is_active":false,"is_restricted":false}]}"#),
                    "GET /v1/me/player/devices" => (200, r#"{"devices":[]}"#),
                    p if p.starts_with("GET /v1/search?") => {
                        (200, r#"{"tracks":{"items":[{"name":"Hello","duration_ms":1000,"uri":"spotify:track:abc","artists":[{"name":"Adele"}],"album":{"uri":"spotify:album:xyz","images":[]}}]}}"#)
                    }
                    "PUT /v1/me/player/play?device_id=dev" if body.contains("context_uri") => (400, "{}"),
                    "PUT /v1/me/player/play?device_id=dev" => (204, ""),
                    _ => (404, "{}"),
                };
                log.lock().unwrap().push(format!("{first} {body}"));
                let _ = (&s).write_all(format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).as_bytes());
            }
        });
        at
    }

    #[test]
    fn from_signing_in_to_a_song() {
        let (log, device) = (std::sync::Arc::new(Mutex::new(vec![])), std::sync::Arc::new(Mutex::new(false)));
        *PLACE.lock().unwrap() = Some(stand_in(log.clone(), device.clone()));
        let _ = std::fs::create_dir_all(util::data_dir());
        forget();
        assert_eq!((who(), search("x", 0)), (None, Err(No::SignIn)));
        // The browser: goes to the page and is sent back, after asking for an icon.
        let name = connect("0123456789abcdef0123456789abcdef", |url| {
            let q = |k: &str| url.split(['?', '&']).find_map(|p| p.strip_prefix(k)).unwrap().to_string();
            let port = q("redirect_uri=http%3A%2F%2F127.0.0.1%3A").split('%').next().unwrap().parse::<u16>().unwrap();
            let state = q("state=");
            std::thread::spawn(move || {
                for path in ["/favicon.ico".to_string(), "/callback?code=wrong&state=wrong".into(), format!("/callback?code=the%20code&state={state}")] {
                    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
                    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).unwrap();
                    let _ = s.read_to_string(&mut String::new());
                }
            });
        });
        assert_eq!(name, Ok("Đạt".into()));
        // Not readable for anybody else, and still there after a restart.
        let b = std::fs::read(file()).unwrap();
        assert!(!b.windows(2).any(|w| w == b"r2"));
        *TOKENS.lock().unwrap() = None;
        assert_eq!(who().as_deref(), Some("Đạt"));
        assert_eq!(held().as_ref().unwrap().refresh, "r2");
        let found = search("chào & hỏi", 0).unwrap();
        assert_eq!(found[0].title, "Hello");
        // Spotify has to be started first, and does not want to play the album.
        let started = std::cell::Cell::new(0);
        let song = play(&found[0], || {
            started.set(started.get() + 1);
            *device.lock().unwrap() = true;
        });
        assert_eq!((song, started.get()), (Ok(()), 1));
        // The next one goes straight there.
        let before = log.lock().unwrap().len();
        assert_eq!(play(&found[0], || panic!("it runs")), Ok(()));
        let all = log.lock().unwrap().clone();
        assert!(all[before..].iter().all(|l| l.starts_with("PUT")) && all.len() == before + 2, "{all:?}");
        assert!(all.iter().any(|l| l.contains("q=ch%C3%A0o%20%26%20h%E1%BB%8Fi")), "{all:?}");
        // Taken back by the user: gone here too.
        held().as_mut().unwrap().until = 0;
        assert_eq!(search("x", 0), Err(No::SignIn));
        assert!(who().is_none() && !file().exists());
        *PLACE.lock().unwrap() = None;
    }
}
