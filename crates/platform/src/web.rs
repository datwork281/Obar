//! Fetching documents, and new versions of the program.
use smooth_core::feeds::Seen;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::{E_ACCESSDENIED, E_INVALIDARG};
use windows::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Result<Handle> {
        if p.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Handle(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

const LIMIT: usize = 8 << 20;

/// The user wants this program to stay offline.
static OFFLINE: AtomicBool = AtomicBool::new(false);

/// Every connection goes through this file, so none gets past this.
pub fn allow(on: bool) {
    OFFLINE.store(!on, Relaxed);
}
fn allowed(offline: bool) -> Result<()> {
    if offline {
        return Err(Error::new(E_ACCESSDENIED, smooth_core::i18n::tr("Obar is set to stay offline")));
    }
    Ok(())
}

pub fn get(url: &str) -> Result<String> {
    fetch(url, LIMIT, |_| {}).map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// One for the whole program: it keeps connections open for a while, which makes the next request twice as fast.
fn session() -> Result<*mut c_void> {
    static ONE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    if let Some(s) = ONE.get() {
        return Ok(*s as *mut c_void);
    }
    unsafe {
        let agent = HSTRING::from(concat!("Obar/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 8000, 8000, 12000)?;
        // Whoever comes second closes theirs again.
        if ONE.set(s.0 as usize).is_ok() {
            std::mem::forget(s);
        }
    }
    session()
}
/// A document of which there is a copy already, and what the server said when it sent that: `None` if it is still the same.
pub fn renew(url: &str, seen: &Seen) -> Result<Option<(String, Seen)>> {
    allowed(OFFLINE.load(Relaxed))?;
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Only a test talks to itself without encryption.
        let secure = u.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;
        if !secure && !(cfg!(test) && url.starts_with("http://127.0.0.1:")) {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        let path = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszUrlPath.0, wide.as_ptr_range().end.offset_from(u.lpszUrlPath.0) as usize));
        let c = Handle::new(WinHttpConnect(session()?, &host, u.nPort, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), if secure { WINHTTP_FLAG_SECURE } else { Default::default() }))?;
        let mut hdr = String::new();
        for (k, v) in seen.headers() {
            hdr.push_str(k);
            hdr.push_str(": ");
            hdr.push_str(v);
            hdr.push_str("\r\n");
        }
        let hdr_u16: Vec<u16> = hdr.encode_utf16().collect();
        let hdr_slice = if hdr_u16.is_empty() { None } else { Some(hdr_u16.as_slice()) };
        WinHttpSendRequest(r.0, hdr_slice, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code == 304 && hdr_slice.is_some() {
            return Ok(None);
        }
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let said = |what: u32| {
            let mut b = [0u16; 512];
            let mut n = size_of_val(&b) as u32;
            let there = WinHttpQueryHeaders(r.0, what, None, Some(b.as_mut_ptr() as _), &mut n, std::ptr::null_mut()).is_ok();
            if there {
                String::from_utf16_lossy(&b[..n as usize / 2])
            } else {
                String::new()
            }
        };
        let now = Seen { tag: said(WINHTTP_QUERY_ETAG), changed: said(WINHTTP_QUERY_LAST_MODIFIED) };
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 {
                break;
            }
            // Half a document would be taken for the whole one from now on.
            if out.len() > LIMIT {
                return Err(E_INVALIDARG.into());
            }
            out.extend_from_slice(&b[..n as usize]);
        }
        Ok(Some((String::from_utf8_lossy(&out).into_owned(), now)))
    }
}
/// The server has answered that there is no such thing.
pub fn missing(e: &Error) -> bool {
    e.code() == status(404)
}
fn status(code: u32) -> HRESULT {
    HRESULT(0x8019_0000u32 as i32 | code as i32)
}

/// Not more than about `limit` bytes. `so_far` hears how many there are.
pub fn fetch(url: &str, limit: usize, mut so_far: impl FnMut(usize)) -> Result<Vec<u8>> {
    allowed(OFFLINE.load(Relaxed))?;
    unsafe {
        let wide: Vec<u16> = url.encode_utf16().collect();
        // A length of 0 tells WinHTTP to look for a terminating NUL, which wide does not have.
        if wide.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let mut u = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, ..Default::default() };
        WinHttpCrackUrl(&wide, 0, &mut u)?;
        // Nothing the shell fetches has a reason to travel unencrypted.
        if u.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
            return Err(E_INVALIDARG.into());
        }
        let host = HSTRING::from_wide(std::slice::from_raw_parts(u.lpszHostName.0, u.dwHostNameLength as usize));
        // SAFETY: the host pointer lies inside wide, which outlives this block.
        let after = u.lpszHostName.0.offset_from(wide.as_ptr()) as usize + u.dwHostNameLength as usize;
        let path = HSTRING::from_wide(&request_path(&wide[after..]));
        let agent = HSTRING::from(concat!("Obar/", env!("CARGO_PKG_VERSION")));
        let s = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10000)?;
        // No compression: with it, reading fails on some machines, and the documents are small.
        let c = Handle::new(WinHttpConnect(s.0, &host, u.nPort, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            return Err(Error::new(status(code), format!("HTTP {code}")));
        }
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || out.len() > limit {
                break;
            }
            out.extend_from_slice(&b[..n as usize]);
            so_far(out.len());
        }
        Ok(out)
    }
}

/// What follows the host in a URL, as the path of a request: `:port` is dropped, a missing path
/// becomes `/` (also before a query), and the `#fragment` is never sent.
fn request_path(rest: &[u16]) -> Vec<u16> {
    let rest = rest.strip_prefix(&[b':' as u16]).map_or(rest, |r| {
        let n = r.iter().take_while(|c| (b'0' as u16..=b'9' as u16).contains(c)).count();
        &r[n..]
    });
    let rest = &rest[..rest.iter().position(|c| *c == b'#' as u16).unwrap_or(rest.len())];
    let mut out = vec![];
    if rest.first() != Some(&(b'/' as u16)) {
        out.push(b'/' as u16);
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn path(s: &str) -> String {
        String::from_utf16(&request_path(&s.encode_utf16().collect::<Vec<_>>())).unwrap()
    }
    #[test]
    fn a_missing_path_is_the_root() {
        assert_eq!(path(""), "/");
        assert_eq!(path("?ics=1"), "/?ics=1");
        assert_eq!(path(":8443"), "/");
        assert_eq!(path(":8443?x=1#f"), "/?x=1");
    }
    #[test]
    fn paths_stay_and_fragments_go() {
        assert_eq!(path("/a/b?x=1#frag"), "/a/b?x=1");
        assert_eq!(path(":443/cal.ics#top"), "/cal.ics");
    }
    /// The switch itself is not touched here: other tests go through it at the same time.
    #[test]
    fn staying_offline_is_not_a_missing_page() {
        assert!(allowed(false).is_ok());
        let e = allowed(true).unwrap_err();
        // A missing page would be looked for once more, with another program.
        assert!(e.code() == E_ACCESSDENIED && !missing(&e));
    }
    /// A server on this computer that sends a document once and then only says that it is the same.
    #[test]
    fn a_document_is_sent_once() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/a.ics", server.local_addr().unwrap().port());
        let all = std::thread::spawn(move || {
            (0..4)
                .map(|n| {
                    let (mut s, _) = server.accept().unwrap();
                    let mut asked = vec![];
                    let mut b = [0u8; 1024];
                    while !asked.ends_with(b"\r\n\r\n") {
                        let k = s.read(&mut b).unwrap();
                        assert!(k > 0);
                        asked.extend_from_slice(&b[..k]);
                    }
                    let answer = match n {
                        0 => "200 OK\r\nETag: \"one\"\r\nLast-Modified: Thu, 24 Dec 2026 04:15:00 GMT\r\nContent-Length: 5",
                        1 => "304 Not Modified",
                        2 => "500 Broken\r\nContent-Length: 5",
                        _ => "200 OK\r\nContent-Length: 5",
                    };
                    let body = if n == 1 { "" } else { "hello" };
                    write!(s, "HTTP/1.1 {answer}\r\nConnection: close\r\n\r\n{body}").unwrap();
                    String::from_utf8(asked).unwrap()
                })
                .collect::<Vec<_>>()
        });
        let (text, seen) = renew(&url, &Seen::default()).unwrap().unwrap();
        assert_eq!((text.as_str(), seen.tag.as_str(), seen.changed.as_str()), ("hello", "\"one\"", "Thu, 24 Dec 2026 04:15:00 GMT"));
        assert_eq!(renew(&url, &seen).unwrap(), None);
        assert!(renew(&url, &seen).is_err());
        assert_eq!(renew(&url, &seen).unwrap().unwrap().1, Seen::default());
        let all = all.join().unwrap();
        assert!(!all[0].contains("If-None-Match") && all[1].contains("If-None-Match: \"one\"\r\n") && all[1].contains("If-Modified-Since: Thu, 24 Dec 2026 04:15:00 GMT\r\n"));
    }
    #[test]
    fn only_https_is_fetched() {
        assert!(fetch("http://example.com/a", 10, |_| {}).is_err());
        assert!(fetch("", 10, |_| {}).is_err());
    }
    #[test]
    #[ignore = "needs the internet"]
    fn words_for_videos() {
        use smooth_core::lyrics::{asks, pick, wanted};
        for (app, title, artist, length) in [
            ("MSEdge", "Rick Astley - Never Gonna Give You Up (Official Video) (4K Remaster)", "Rick Astley", 213.0),
            ("MSEdge", "Yellow", "Coldplay - Topic", 267.0),
            ("MSEdge", "Hãy Trao Cho Anh | Sơn Tùng M-TP ft. Snoop Dogg | Official MV", "Sơn Tùng M-TP Official", 245.0),
            ("com.vng.zingmp3", "Lạc Trôi", "Sơn Tùng M-TP", 233.0),
            ("MSEdge", "How to fix a bicycle wheel", "Bike Channel", 420.0),
        ] {
            let song = wanted(app, title, artist, length, true).unwrap();
            let found = asks(&song).into_iter().map(|(url, within)| pick(&get(&url).unwrap_or_default(), length, within)).find(|l| !l.is_empty());
            println!("{} / {} -> {:?}", song.title, song.artist, found.map(|l| l.len()));
        }
    }
}
