//! Ranking for Start and Alt+Tab: accent-blind, forgiving, and fast enough to run on every key.

pub fn fold(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'ą' | 'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ă' | 'ạ' | 'ả' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => 'a',
        'ć' | 'ç' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'ę' | 'é' | 'è' | 'ê' | 'ë' | 'ě' | 'ẹ' | 'ẻ' | 'ẽ' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ł' | 'ľ' | 'ĺ' => 'l',
        'ń' | 'ñ' | 'ň' => 'n',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ő' | 'ọ' | 'ỏ' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' => 'o',
        'ř' | 'ŕ' => 'r',
        'ś' | 'š' | 'ß' | 'ș' | 'ş' => 's',
        'ť' | 'ț' | 'ţ' => 't',
        'ú' | 'ù' | 'û' | 'ü' | 'ů' | 'ű' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ź' | 'ż' | 'ž' => 'z',
        'ý' | 'ÿ' | 'ỳ' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
        c => c,
    }
}

/// Higher is better; `None` when `query` does not match. Every query word must match somewhere.
pub fn score(query: &str, name: &str) -> Option<i32> {
    let name: Vec<char> = name.chars().collect();
    let low: Vec<char> = name.iter().map(|&c| fold(c)).collect();
    let start = |i: usize| i == 0 || !low[i - 1].is_alphanumeric() || (name[i].is_uppercase() && name[i - 1].is_lowercase()) || (low[i].is_ascii_digit() && !low[i - 1].is_ascii_digit());
    let mut total = 0;
    let mut any = false;
    for word in query.split_whitespace() {
        any = true;
        let q: Vec<char> = word.chars().map(fold).collect();
        total += word_score(&q, &low, &start)?;
    }
    any.then_some(total - (low.len() as i32) / 4)
}

fn word_score(q: &[char], low: &[char], start: &dyn Fn(usize) -> bool) -> Option<i32> {
    let n = q.len();
    if n > low.len() {
        return None;
    }
    let mut best: Option<i32> = None;
    for i in 0..=low.len() - n {
        if low[i..i + n] == *q {
            let s = if i == 0 && n == low.len() {
                1000
            } else if i == 0 {
                800
            } else if start(i) {
                600
            } else {
                300 - i.min(40) as i32
            };
            best = best.max(Some(s + n as i32 * 4));
        }
    }
    if best.is_some() {
        return best;
    }
    // Initials: "vsc" finds Visual Studio Code.
    let initials: Vec<char> = (0..low.len()).filter(|&i| low[i].is_alphanumeric() && start(i)).map(|i| low[i]).collect();
    if n >= 2 && initials.starts_with(q) {
        return Some(500 + n as i32 * 4);
    }
    // Letters in order, starting at a word, without big holes.
    if n < 3 {
        return None;
    }
    let in_order = (0..low.len())
        .filter(|&i| low[i] == q[0] && start(i))
        .filter_map(|s| {
            let (mut at, mut gaps) = (s, 0i32);
            for &c in &q[1..] {
                let next = low[at + 1..].iter().position(|&x| x == c)?;
                gaps += next as i32;
                at += next + 1;
            }
            (gaps <= n as i32).then_some(200 - gaps * 15)
        })
        .max();
    in_order.or_else(|| (0..low.len()).any(|i| start(i) && slip(q, &low[i..])).then_some(SLIP))
}

/// What a word with a slip in it is worth: less than anything that fits, more than asking the web.
const SLIP: i32 = 90;
/// Does `name` begin with `q`, but for one slip of the fingers: two letters swapped, one wrong, missing or too many?
/// The first letter has to be right. Of short words only swapped letters are forgiven, or everything would look alike.
fn slip(q: &[char], name: &[char]) -> bool {
    let n = q.len();
    if n < 4 || q.first() != name.first() || !q.iter().all(|c| c.is_alphabetic()) {
        return false;
    }
    let Some(i) = (0..n).find(|&i| name.get(i) != Some(&q[i])) else { return true };
    let rest = |of: &[char], from: usize| name.get(from..).is_some_and(|r| r.starts_with(of));
    let swapped = i + 1 < n && name.get(i) == Some(&q[i + 1]) && name.get(i + 1) == Some(&q[i]) && rest(&q[i + 2..], i + 2);
    swapped || n > 4 && (rest(&q[i + 1..], i + 1) && i < name.len() || rest(&q[i + 1..], i) || rest(&q[i..], i + 1))
}

/// `yt lofi` and friends. Returns the label and the address.
pub fn shortcut(query: &str) -> Option<(&'static str, String)> {
    let (key, rest) = query.trim().split_once(' ')?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let (name, base) = match key.to_lowercase().as_str() {
        "yt" => ("YouTube", "https://www.youtube.com/results?search_query="),
        "gh" => ("GitHub", "https://github.com/search?q="),
        "wiki" | "w" => ("Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
        "maps" => ("Google Maps", "https://www.google.com/maps/search/"),
        "so" => ("Stack Overflow", "https://stackoverflow.com/search?q="),
        "crates" => ("crates.io", "https://crates.io/search?q="),
        _ => return None,
    };
    Some((name, format!("{base}{}", encode(rest))))
}

/// To put names in order.
pub fn folded(s: &str) -> String {
    s.trim().chars().map(fold).collect()
}
pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The names between per cent signs that people know.
pub const VARIABLES: &[&str] =
    &["APPDATA", "LOCALAPPDATA", "TEMP", "USERPROFILE", "PROGRAMDATA", "PROGRAMFILES", "PROGRAMFILES(X86)", "WINDIR", "SYSTEMROOT", "SYSTEMDRIVE", "PUBLIC", "ONEDRIVE", "TMP"];

/// The keys behind a word, in no order. Typing Vietnamese by Telex turns `appdata` into `appdât`.
fn keys(s: &str) -> Vec<char> {
    let mut v = vec![];
    for c in s.to_lowercase().chars() {
        v.push(fold(c));
        match c {
            'â' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' => v.push('a'),
            'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => v.push('e'),
            'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' => v.push('o'),
            'đ' => v.push('d'),
            'ă' | 'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' | 'ơ' | 'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => v.push('w'),
            _ => {}
        }
        // And a tone is a key as well.
        v.extend(match c {
            'á' | 'ấ' | 'ắ' | 'é' | 'ế' | 'í' | 'ó' | 'ố' | 'ớ' | 'ú' | 'ứ' | 'ý' => Some('s'),
            'à' | 'ầ' | 'ằ' | 'è' | 'ề' | 'ì' | 'ò' | 'ồ' | 'ờ' | 'ù' | 'ừ' | 'ỳ' => Some('f'),
            'ả' | 'ẩ' | 'ẳ' | 'ẻ' | 'ể' | 'ỉ' | 'ỏ' | 'ổ' | 'ở' | 'ủ' | 'ử' | 'ỷ' => Some('r'),
            'ã' | 'ẫ' | 'ẵ' | 'ẽ' | 'ễ' | 'ĩ' | 'õ' | 'ỗ' | 'ỡ' | 'ũ' | 'ữ' | 'ỹ' => Some('x'),
            'ạ' | 'ậ' | 'ặ' | 'ẹ' | 'ệ' | 'ị' | 'ọ' | 'ộ' | 'ợ' | 'ụ' | 'ự' | 'ỵ' => Some('j'),
            _ => None,
        });
    }
    v.sort_unstable();
    v
}

/// `%app` on its way to `%appdata%`.
pub fn variables(q: &str) -> Vec<&'static str> {
    let Some(start) = q.trim().strip_prefix('%').filter(|s| !s.contains(['%', ' ', '\\'])) else { return vec![] };
    let start: String = start.chars().map(fold).collect();
    VARIABLES.iter().filter(|v| v.to_lowercase().starts_with(&start)).copied().collect()
}

/// Folders by the names people have for them, and what Explorer calls them.
const FOLDERS: &[(&str, &[&str])] = &[
    ("shell:Downloads", &["Downloads", "Tải xuống", "Tải về"]),
    ("shell:Desktop", &["Desktop", "Màn hình nền", "Màn hình chính"]),
    ("shell:Personal", &["Documents", "Tài liệu"]),
    ("shell:My Pictures", &["Pictures", "Ảnh", "Hình ảnh"]),
    ("shell:My Music", &["Music", "Nhạc", "Âm nhạc"]),
    ("shell:My Video", &["Videos", "Phim"]),
    ("shell:AppData", &["AppData", "Roaming"]),
    ("shell:Local AppData", &["LocalAppData", "Local AppData"]),
    ("shell:Common AppData", &["ProgramData"]),
    ("shell:Profile", &["User folder", "Home folder", "Thư mục người dùng"]),
    ("shell:ProgramFiles", &["Program Files"]),
    ("shell:ProgramFilesX86", &["Program Files (x86)"]),
    ("shell:Windows", &["Windows folder"]),
    ("shell:System", &["System32"]),
    ("shell:Fonts", &["Fonts", "Phông chữ"]),
    ("shell:Startup", &["Startup folder", "Thư mục khởi động"]),
    ("shell:Screenshots", &["Screenshots", "Ảnh chụp màn hình"]),
    ("shell:RecycleBinFolder", &["Recycle Bin", "Thùng rác"]),
    ("shell:MyComputerFolder", &["This PC", "My Computer", "Máy tính", "PC này"]),
    ("%TEMP%", &["Temp", "Temp folder", "Tệp tạm"]),
];
pub fn begins(q: &str, name: &str) -> bool {
    folded(name).starts_with(&folded(q))
}
/// The folder that is called like this, or begins like it: where it is, that name, and how well it fits.
pub fn folder(q: &str) -> Option<(&'static str, &'static str, i32)> {
    if q.chars().count() < 3 {
        return None;
    }
    let all = FOLDERS.iter().flat_map(|(at, names)| names.iter().map(move |n| (*at, *n)));
    let fits = all.filter_map(|(at, n)| Some((at, n, if keys(n) == keys(q) { score(n, n)? } else { begins(q, n).then_some(780)? })));
    fits.max_by_key(|f| (f.2, std::cmp::Reverse(f.1.len())))
}

/// Tools of Windows that are asked for by the name of their file. Many others are called like ordinary words, such as
/// `help`, `find` or `sort`, and who types those means something else.
pub fn is_tool(name: &str) -> bool {
    const TOOLS: &[&str] = &[
        "cmd",
        "powershell",
        "pwsh",
        "regedit",
        "regedt32",
        "taskmgr",
        "msconfig",
        "msinfo32",
        "dxdiag",
        "winver",
        "notepad",
        "calc",
        "mspaint",
        "explorer",
        "control",
        "mstsc",
        "charmap",
        "magnify",
        "osk",
        "narrator",
        "cleanmgr",
        "dfrgui",
        "resmon",
        "perfmon",
        "eventvwr",
        "gpedit",
        "secpol",
        "lusrmgr",
        "devmgmt",
        "diskmgmt",
        "compmgmt",
        "services",
        "taskschd",
        "certmgr",
        "fsmgmt",
        "wf",
        "appwiz",
        "ncpa",
        "sysdm",
        "firewall",
        "inetcpl",
        "main",
        "mmsys",
        "powercfg",
        "timedate",
        "desk",
        "intl",
        "optionalfeatures",
        "sndvol",
        "snippingtool",
        "write",
        "wt",
        "mrt",
        "sigverif",
        "verifier",
        "psr",
        "netplwiz",
        "systempropertiesadvanced",
        "rstrui",
        "recdisc",
        "sdclt",
        "msra",
        "colorcpl",
        "dccw",
        "cttune",
        "fxscover",
        "isoburn",
        "mdsched",
        "odbcad32",
        "printmanagement",
        "shrpubw",
        "slui",
        "wscui",
    ];
    let low = name.to_ascii_lowercase();
    [".exe", ".msc", ".cpl"].iter().any(|e| low.ends_with(e)) || TOOLS.contains(&low.as_str()) && low != "main" && low != "desk" && low != "write"
}

/// A question, for the web to answer.
pub fn asks(q: &str) -> bool {
    let q: String = q.trim().chars().map(fold).collect();
    let words = q.split_whitespace().count();
    const FIRST: &[&str] = &[
        "how",
        "what",
        "whats",
        "what's",
        "why",
        "when",
        "where",
        "who",
        "which",
        "can",
        "does",
        "is",
        "are",
        "should",
        "cach",
        "lam sao",
        "lam the nao",
        "tai sao",
        "vi sao",
        "khi nao",
        "bao gio",
        "o dau",
        "ai la",
        "co nen",
        "huong dan",
        "gia",
    ];
    const LAST: &[&str] = &["la gi", "la ai", "o dau", "bao nhieu", "khong", "the nao", "khi nao", "nhu nao"];
    let q = q.trim_end_matches(['?', '.', '!', ' ']).to_string() + if q.trim_end().ends_with('?') { "?" } else { "" };
    words >= 2 && (q.ends_with('?') || FIRST.iter().any(|w| words >= 3 && q.starts_with(&format!("{w} "))) || LAST.iter().any(|w| q.ends_with(&format!(" {w}"))))
}

/// `%appdata%\Code`, `C:\`, `~\Desktop`, `shell:startup`: what Explorer's address bar would understand.
pub fn as_path(q: &str, var: impl Fn(&str) -> Option<String>) -> Option<String> {
    let q = q.trim().trim_matches('"');
    if q.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("shell:")) {
        return (q.len() > 6).then(|| q.to_string());
    }
    let mut p = String::new();
    let mut rest = q;
    while let Some(a) = rest.find('%') {
        let Some(n) = rest[a + 1..].find('%') else { break };
        p.push_str(&rest[..a]);
        let name = &rest[a + 1..a + 1 + n];
        p.push_str(&var(name).or_else(|| var(VARIABLES.iter().find(|v| keys(v) == keys(name))?))?);
        rest = &rest[a + n + 2..];
    }
    p.push_str(rest);
    if p == "~" || p.starts_with("~\\") || p.starts_with("~/") {
        p = var("USERPROFILE")? + &p[1..];
    }
    let p = p.replace('/', "\\");
    let b = p.as_bytes();
    let drive = b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
    match b.len() {
        2 if drive => Some(p + "\\"),
        _ if drive && b[2] == b'\\' => Some(p),
        _ => (p.starts_with("\\\\") && p.len() > 2).then_some(p),
    }
}

/// `example.com/x` typed into search is an address, `file.txt` is not.
pub fn as_url(q: &str) -> Option<String> {
    let q = q.trim();
    if q.contains(char::is_whitespace) {
        return None;
    }
    if ["https://", "http://"].iter().any(|s| q.get(..s.len()).is_some_and(|b| b.eq_ignore_ascii_case(s))) {
        return (q.len() > 10).then(|| q.to_string());
    }
    let host = q.split(['/', '?', '#']).next()?;
    let (host, port) = host.split_once(':').unwrap_or((host, "443"));
    let tld = host.rsplit('.').next()?.to_ascii_lowercase();
    let known = [
        "com", "org", "net", "io", "dev", "pl", "eu", "de", "uk", "app", "ai", "gg", "tv", "me", "co", "gov", "edu", "xyz", "rs", "vn", "info", "us", "ca", "fr", "it", "es", "nl", "jp", "kr", "cn",
        "tw", "sg", "th", "au", "in", "ru", "ch", "se", "no", "fi", "cz", "online", "site", "store", "shop", "tech", "cloud", "link", "fm", "to", "ly", "blog", "news",
    ];
    (host.contains('.') && !host.starts_with('.') && !host.contains('@') && port.parse::<u16>().is_ok() && known.contains(&tld.as_str())).then(|| format!("https://{q}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn best<'a>(q: &str, names: &[&'a str]) -> Option<&'a str> {
        names.iter().filter_map(|n| score(q, n).map(|s| (s, *n))).max_by_key(|x| x.0).map(|x| x.1)
    }
    #[test]
    fn ranks() {
        let apps = ["Visual Studio Code", "Discord", "Disk Cleanup", "Microsoft Edge", "Settings", "Źródło", "Paint 3D", "Notepad++", "Steam"];
        assert_eq!(best("disc", &apps), Some("Discord"));
        assert_eq!(best("vsc", &apps), Some("Visual Studio Code"));
        assert_eq!(best("code", &apps), Some("Visual Studio Code"));
        assert_eq!(best("zrodlo", &apps), Some("Źródło"));
        assert_eq!(best("edge mic", &apps), Some("Microsoft Edge"));
        assert_eq!(best("dscrd", &apps), Some("Discord"));
        assert_eq!(best("qqq", &apps), None);
        assert_eq!(best("", &apps), None);
        assert!(score("steam", "Steam") > score("steam", "Steam Support Center"));
    }
    #[test]
    fn a_slip_of_the_fingers_is_forgiven() {
        for (typed, name) in [
            ("chorme", "Google Chrome"),
            ("chrpme", "Google Chrome"),
            ("chroome", "Google Chrome"),
            ("ntoepad", "Notepad"),
            ("sptoi", "Spotify"),
            ("telgeram", "Telegram"),
            ("wrod", "Word"),
            ("visaul code", "Visual Studio Code"),
        ] {
            let found = score(typed, name);

            assert!(found.is_some_and(|s| s > 40), "{typed}: {found:?}");
        }
        for (typed, name) in [("work", "Word"), ("mail", "Main"), ("hcrome", "Chrome"), ("chxxme", "Chrome"), ("2024x", "2025x"), ("qq", "Qt")] {
            assert_eq!(score(typed, name), None, "{typed}");
        }
        // What really fits stays in front.
        assert_eq!(best("steam", &["Stream Deck", "Steam"]), Some("Steam"));
        assert!(score("dscrd", "Discord") > score("dicsord", "Discord"));
    }
    #[test]
    fn accents_need_not_be_typed() {
        for (typed, name) in
            [("priklad", "Příklad"), ("tazky", "Ťažký"), ("dabel", "Ďábel"), ("lubica", "Ľubica"), ("erzsebet furdo", "Erzsébet Fürdő"), ("stiri tari", "Știri Țări"), ("dorde", "Đorđe")]
        {
            assert!(score(typed, name).is_some(), "{typed}");
            assert_eq!(score(typed, name), score(name, name), "{typed}");
        }
    }
    #[test]
    fn paths_as_explorer_reads_them() {
        let var = |n: &str| match n.to_lowercase().as_str() {
            "appdata" => Some(r"C:\Users\a\AppData\Roaming".to_string()),
            "userprofile" => Some(r"C:\Users\a".to_string()),
            _ => None,
        };
        let p = |q| as_path(q, var);
        assert_eq!(p("%APPDATA%").as_deref(), Some(r"C:\Users\a\AppData\Roaming"));
        assert_eq!(p(r"%appdata%\Code").as_deref(), Some(r"C:\Users\a\AppData\Roaming\Code"));
        assert_eq!(p("~/Desktop").as_deref(), Some(r"C:\Users\a\Desktop"));
        assert_eq!(p("d:").as_deref(), Some(r"d:\"));
        assert_eq!(p(r#""C:\Program Files""#).as_deref(), Some(r"C:\Program Files"));
        assert_eq!(p(r"\\nas\music").as_deref(), Some(r"\\nas\music"));
        assert_eq!(p("shell:startup").as_deref(), Some("shell:startup"));
        for q in ["notepad", "50%", "100% sure %", "%nothing%", "a:b", "yt lofi", "~5", "shell:"] {
            assert_eq!(p(q), None, "{q}");
        }
    }
    #[test]
    fn telex_gets_in_the_way_of_names() {
        let var = |n: &str| (n == "APPDATA").then(|| r"C:\R".to_string());
        for q in ["%appdât%", "%appdata%", "%APPDATA%"] {
            assert_eq!(as_path(q, |n| var(&n.to_uppercase())).as_deref(), Some(r"C:\R"), "{q}");
        }
        assert_eq!(variables("%app"), ["APPDATA"]);
        assert!(variables("50%").is_empty() && variables("%a%").is_empty() && variables("app").is_empty());
    }
    #[test]
    fn folders_have_names() {
        let at = |q| folder(q).map(|f| f.0);
        for (q, to) in [
            ("appdata", "shell:AppData"),
            ("appdât", "shell:AppData"),
            ("tai xuong", "shell:Downloads"),
            ("Tải xuống", "shell:Downloads"),
            ("downl", "shell:Downloads"),
            ("thùng rác", "shell:RecycleBinFolder"),
            ("temp", "%TEMP%"),
            ("this pc", "shell:MyComputerFolder"),
        ] {
            assert_eq!(at(q), Some(to), "{q}");
        }
        for q in ["ap", "notepad", "spotify", "folder", "x86"] {
            assert_eq!(at(q), None, "{q}");
        }
    }
    #[test]
    fn questions_are_for_the_web() {
        for q in ["how tall is the eiffel tower", "thời tiết hà nội thế nào", "cách nấu phở", "Rust là gì", "best phone?? really?", "giá vàng hôm nay", "tại sao trời xanh?"] {
            assert!(asks(q), "{q}");
        }
        for q in ["notepad", "visual studio code", "what?", "tải xuống", "is it"] {
            assert!(!asks(q), "{q}");
        }
        assert!(is_tool("regedit") && is_tool("CMD") && is_tool("services.msc") && !is_tool("help") && !is_tool("sort"));
    }
    #[test]
    fn urls_and_shortcuts() {
        assert_eq!(as_url("github.com/x").as_deref(), Some("https://github.com/x"));
        assert_eq!(as_url("notes.txt"), None);
        assert!(as_url("vnexpress.vn").is_some() && as_url("dantri.com.vn/x").is_some());
        assert_eq!(as_url("hello world.com"), None);
        for q in ["GITHUB.COM", "example.com:8443/x", "example.com?q=a.b", "example.com#top"] {
            assert_eq!(as_url(q), Some(format!("https://{q}")));
        }
        assert_eq!(as_url("HTTPS://Example.com").as_deref(), Some("HTTPS://Example.com"));
        for q in ["ola@example.com", "example.com:x", "example.com:", "example.com:99999", "notes.txt?a.com", ".com:80", "https://"] {
            assert_eq!(as_url(q), None, "{q}");
        }
        assert_eq!(shortcut("yt lo fi").unwrap().1, "https://www.youtube.com/results?search_query=lo%20fi");
        assert_eq!(encode("zażółć"), "za%C5%BC%C3%B3%C5%82%C4%87");
    }
}
