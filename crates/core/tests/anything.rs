//! What comes from outside (typed, from the network, from other programs) may be anything. None of it may end the
//! program or keep it busy for ever.
use smooth_core::date::Date;
use smooth_core::*;

struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }
}
const BITS: &[&str] = &[
    "",
    " ",
    "ư",
    "đường",
    "🎵",
    "\u{0301}",
    "İ",
    "ß",
    "%",
    "%%",
    "%appdata%",
    "\\",
    "\\\\",
    "/",
    "C:\\",
    ":",
    "\"",
    "'",
    "<",
    ">",
    "</",
    "/>",
    "&amp;",
    "&#",
    "&#x1F600;",
    "&",
    ";",
    "(",
    ")",
    "((((",
    "-",
    "--",
    "+",
    "^",
    "*",
    "0",
    "1",
    "99999999999999999999",
    "1.5e999",
    ".",
    ",",
    "=",
    "[",
    "]",
    "{",
    "}",
    "[00:12.34]",
    "[99:99.99]",
    "\n",
    "\r\n",
    "\t",
    "\0",
    "BEGIN:VEVENT",
    "END:VEVENT",
    "DTSTART:20261301T996199",
    "DTSTART;TZID=X:20260101",
    "RRULE:FREQ=DAILY;INTERVAL=0",
    "RRULE:FREQ=MONTHLY;BYMONTHDAY=31;BYDAY=-9MO",
    "DURATION:-P99999999W",
    "<text>",
    "<image src=\"",
    "<badge value=\"",
    "<action content=\"x\" arguments=\"",
    "launch=\"",
    "v1.2.3",
    "tomorrow",
    "25:61",
    "31/2",
    "tối mai",
    "5 phút",
    "99999999999h",
    "uninstall",
    "Gỡ cài đặt",
    "MsiExec.exe /I{",
    "{\"a\":",
    "null",
    "data-date=\"2026-02-30\"",
    "data-level=\"9\"",
    "id=\"contribution",
    "http://",
    "www.",
    ".com",
    "cmd ",
    "--",
    "x",
];
const WHOLE: &[&str] = &[
    "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART:20260105T100000Z\r\nDTEND:20260105T110000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=MO;UNTIL=20270101\r\nSUMMARY:Họp\r\nEND:VEVENT\r\nEND:VCALENDAR",
    r#"<toast launch="a=1"><visual><binding template="ToastGeneric"><text>Tên</text><text>Lời nhắn</text><image src="file:///C:/a.png" placement="appLogoOverride"/></binding></visual><actions><action content="Mở" arguments="b"/></actions></toast>"#,
    r#"{"tag_name":"v1.2.0","body":"- Một\n- Hai","assets":[{"name":"obar.exe","browser_download_url":"https://x/y","size":5,"digest":"sha256:00"}]}"#,
    r#"[{"duration":214.0,"syncedLyrics":"[00:10.00] Thành phố\n[00:17.00] Lên đèn","trackName":"a"}]"#,
    r#""C:\Program Files\Ứng dụng\uninst.exe" /S --all"#,
    r#"<toast><actions><input id="fastReply" type="text" placeHolderContent="Trả lời"/><action content="Gửi" arguments="a&amp;b" hint-inputId="fastReply"/></actions></toast>"#,
    r#"<Applications><Application Id="App"><x:Extension><y ToastActivatorCLSID="0F82E845-CB89-4039-BDBF-67CA33254C76"/></x:Extension></Application></Applications>"#,
    r#"{"data":[{"title":"Hello","duration":295,"artist":{"name":"Adele"},"album":{"cover_medium":"https://x.y/1.jpg"}}]}"#,
    r#"{"tracks":{"items":[{"name":"Hello","duration_ms":295500,"uri":"spotify:track:4PTG3Z6ehGkBFwjybzWkR8","artists":[{"name":"Adele"}],"album":{"uri":"spotify:album:0K4","images":[{"width":64,"url":"https://i/3"}]}}]}}"#,
    r#"{"devices":[{"id":"1","is_active":true,"is_restricted":false,"name":"A","type":"Computer"}]}"#,
    "GET /callback?code=a%2Fb&state=s HTTP/1.1",
    "2 * (3 + 4,5) / 7 - 10%",
    "họp nhóm thứ hai tuần sau lúc 9h30 đến 10h",
    "[bar]\nedge = \"top\"\nmagnify = 3\norder = [\"pill\", \"apps\", 5]\n[look]\nwindows = \"genie\"\nwindow_ms = -4",
    "<td data-date=\"2026-03-01\" data-level=\"2\" id=\"a\"></td><tool-tip for=\"a\">3 contributions on March 1st.</tool-tip>",
];
fn garbage(d: &mut Dice) -> String {
    let mut s = String::new();
    if d.roll(2) == 0 {
        // Something real, with a few things wrong in it.
        let mut c: Vec<char> = WHOLE[d.roll(WHOLE.len())].chars().collect();
        for _ in 0..d.roll(5) {
            let at = d.roll(c.len());
            match d.roll(3) {
                0 => c.truncate(at),
                1 => drop(c.drain(at..(at + 1 + d.roll(6)).min(c.len()))),
                _ => drop(c.splice(at..at, BITS[d.roll(BITS.len())].chars())),
            }
        }
        s.extend(c);
    } else {
        (0..d.roll(9)).for_each(|_| s.push_str(BITS[d.roll(BITS.len())]));
    }
    s
}

fn feed(s: &str) {
    let day = Date::new(2026, 12, 28);
    calc::eval(s, true);
    if let Some(v) = calc::eval(s, false) {
        calc::show(v);
    }
    families::removes(s);
    feeds::towns(s);
    feeds::weather(s);
    feeds::contributions(s);
    feeds::vdf(s, "path");
    ics::events(s, day, Date::new(2027, 1, 28), &|t| t + 7 * 3600);
    jump::file_name(s);
    jump::links(s.as_bytes());
    jump::badge(s);
    quickadd::parse(s, day, day);
    quickadd::timer(s);
    quickadd::duration(s);
    release::Version::parse(s);
    release::read(s);
    removal::split(s, |_| false);
    removal::split(s, |_| true);
    removal::msi(s);
    search::score(s, "Cài đặt Windows");
    search::score("cai", s);
    search::shortcut(s);
    search::variables(s);
    search::folder(s);
    search::asks(s);
    search::begins(s, s);
    search::as_path(s, |_| Some("C:\\Đường".into()));
    search::as_url(s);
    toast::lines(s);
    toast::picture(s);
    toast::actions(s);
    toast::face(s);
    toast::link(s);
    toast::reply(s);
    toast::activator(s, "App");
    songs::number(s);
    spotify::client(s);
    spotify::callback(s, "s");
    spotify::callback(&format!("GET /callback?{s}&state=s HTTP/1.1"), "s");
    spotify::tokens(s, i64::from(u32::MAX), &Default::default());
    spotify::Tokens::read(s.as_bytes());
    spotify::name(s);
    spotify::songs(s);
    spotify::here(&spotify::devices(s), s);
    spotify::why(403, s);
    let one = songs::Song { title: s.into(), artist: s.into(), ..Default::default() };
    songs::same(&one, s, s);
    songs::button([s, "Play x by y"].into_iter(), &one);
    songs::itunes(s, s);
    for x in songs::read(s).unwrap_or_default() {
        songs::ask_numbers(&x);
        songs::words(&x);
    }
    lyrics::searches(s, s);
    lyrics::at(&lyrics::parse(s), 12.0);
    lyrics::pick(s, 214.0, 3.0);
    lyrics::rows(s, 40.0, |t| t.chars().count() as f32 * 7.0);
    phone::companion(s);
    phone::device_name(s);
    phone::picture(s);
    codes::find(s);
    thumbs::read(s.as_bytes());
    player::program(s, true, std::iter::once((s, s)), &[(s, true)]);
    let c = config::Config::parse(s);
    assert!(config::Look::WINDOW_MS_MIN <= c.look.window_ms && c.look.window_ms <= config::Look::WINDOW_MS_MAX);
    backup::Backup::read(s);
}

#[test]
fn nothing_from_outside_ends_the_program() {
    let mut d = Dice(0x9E37_79B9_7F4A_7C15);
    for _ in 0..12_000 {
        let s = garbage(&mut d);
        if std::panic::catch_unwind(|| feed(&s)).is_err() {
            panic!("with {s:?}");
        }
    }
}
#[test]
fn neither_does_a_great_deal_of_it() {
    for s in ["(", "-", "[", "{\"a\":", "<text>", "%", "&", "\"", "1+", "2^", "đ", "[bar.", "a=[", "BEGIN:VEVENT\n"] {
        let started = std::time::Instant::now();
        feed(&s.repeat(20_000));
        assert!(started.elapsed().as_secs() < 20, "{s:?} takes {:?}", started.elapsed());
    }
}
