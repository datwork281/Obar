//! Fetching documents, and new versions of the program.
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

/// HTTPS request with custom method, headers and optional body. Anything but success is an error.
pub fn request(method: &str, url: &str, headers: &[(&str, &str)], body: Option<&[u8]>) -> Result<String> {
    let (code, text) = call(method, url, headers, body)?;
    if !(200..300).contains(&code) {
        return Err(Error::new(status(code), format!("HTTP {code}")));
    }
    Ok(text)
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
/// The same, with whatever number and words the server answers.
pub fn call(method: &str, url: &str, headers: &[(&str, &str)], body: Option<&[u8]>) -> Result<(u32, String)> {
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
        let verb = HSTRING::from(method);
        let r = Handle::new(WinHttpOpenRequest(c.0, &verb, &path, None, None, std::ptr::null(), if secure { WINHTTP_FLAG_SECURE } else { Default::default() }))?;
        let mut hdr = String::new();
        for (k, v) in headers {
            hdr.push_str(k);
            hdr.push_str(": ");
            hdr.push_str(v);
            hdr.push_str("\r\n");
        }
        let hdr_u16: Vec<u16> = hdr.encode_utf16().collect();
        let hdr_slice = if hdr_u16.is_empty() { None } else { Some(hdr_u16.as_slice()) };
        let (ptr, len) = match body {
            Some(b) if !b.is_empty() => (Some(b.as_ptr() as *const c_void), b.len() as u32),
            _ => (None, 0),
        };
        WinHttpSendRequest(r.0, hdr_slice, ptr, len, len, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        let mut out = vec![];
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 || out.len() > LIMIT {
                break;
            }
            out.extend_from_slice(&b[..n as usize]);
        }
        let text = String::from_utf8_lossy(&out).into_owned();
        Ok((code, text))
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
