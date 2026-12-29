//! What a notification says and shows, taken from its original text (XML).

/// Without what is only a comment. Nothing changes where there is none.
fn clean(xml: &str) -> std::borrow::Cow<'_, str> {
    if !xml.contains("<!--") {
        return xml.into();
    }
    let (mut out, mut rest) = (String::new(), xml);
    while let Some(i) = rest.find("<!--") {
        // Inside of a CDATA block it is text.
        if rest[..i].rfind("<![CDATA[").is_some_and(|c| !rest[c..i].contains("]]>")) {
            let end = rest[i..].find("]]>").map_or(rest.len(), |n| i + n);
            out += &rest[..end];
            rest = &rest[end..];
            continue;
        }
        out += &rest[..i];
        rest = rest[i..].find("-->").map_or("", |n| &rest[i + n + 3..]);
    }
    (out + rest).into()
}
/// `{title}`: the program gives the words apart from the text, and they are not in it.
fn is_blank(words: &str) -> bool {
    words.strip_prefix('{').and_then(|w| w.strip_suffix('}')).is_some_and(|w| !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || c == '_'))
}

/// The words in it, one entry for each piece of text that is not empty.
pub fn lines(xml: &str) -> Vec<String> {
    let xml = &*clean(xml);
    let mut out = vec![];
    // Buttons and fields come after the visible part.
    let mut rest = &xml[..xml.find("</visual").unwrap_or(xml.len())];
    while let Some(i) = rest.find("<text") {
        rest = &rest[i + 5..];
        let Some(end) = end_of_tag(rest) else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        if tag.ends_with('/') || !tag.is_empty() && !tag.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(n) = after.find("</text") else { break };
        let words = match after[..n].trim().strip_prefix("<![CDATA[").and_then(|t| t.strip_suffix("]]>")) {
            Some(t) => t.trim().to_string(),
            None => plain(&after[..n]).trim().to_string(),
        };
        rest = &after[n..];
        if !words.is_empty() && !is_blank(&words) {
            // However a file ends its lines, XML has only one way.
            out.push(words.replace("\r\n", "\n"));
        }
    }
    out
}
/// A `>` inside of quotes does not end a tag.
fn end_of_tag(s: &str) -> Option<usize> {
    let mut quote = None;
    s.char_indices().find_map(|(i, c)| {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            _ => {}
        }
        None
    })
}

/// A picture shown beside the words, usually whoever wrote them.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub path: String,
    pub round: bool,
}

/// An action button declared inside a Windows toast notification XML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteAction {
    pub label: String,
    pub link: Option<String>,
    pub dismiss: bool,
}

/// First inline or hero image in the notification (other than `appLogoOverride`), if it is a local file.
pub fn picture(xml: &str) -> Option<String> {
    let mut rest = &xml[..xml.find("</visual").unwrap_or(xml.len())];
    while let Some(i) = rest.find("<image") {
        rest = &rest[i + 6..];
        let end = end_of_tag(rest)?;
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")) {
            continue;
        }
        if let Some(path) = attr(tag, "src").and_then(|s| file(&s)) {
            return Some(path);
        }
    }
    None
}

/// Action buttons declared in `<actions>` of a Windows toast notification XML.
pub fn actions(xml: &str) -> Vec<NoteAction> {
    let Some(start) = xml.find("<actions") else { return vec![] };
    let mut rest = &xml[start..];
    if let Some(end) = rest.find("</actions") {
        rest = &rest[..end];
    }
    let mut out = vec![];
    while let Some(i) = rest.find("<action") {
        rest = &rest[i + 7..];
        let Some(end) = end_of_tag(rest) else { break };
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if !tag.starts_with(char::is_whitespace) {
            continue;
        }
        let Some(label) = attr(tag, "content").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let act_type = attr(tag, "activationType").unwrap_or_default();
        let args = attr(tag, "arguments").unwrap_or_default();
        let dismiss = act_type.eq_ignore_ascii_case("system") && args.eq_ignore_ascii_case("dismiss");
        let link = (act_type.eq_ignore_ascii_case("protocol") && is_link(&args)).then_some(args);
        out.push(NoteAction { label, link, dismiss });
        if out.len() >= 3 {
            break;
        }
    }
    out
}

/// How a message can be answered without opening the program that brought it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// What the program calls the field.
    pub field: String,
    /// What it wants to hear along with the words: which conversation it is, most of all.
    pub args: String,
    /// The words in the empty field.
    pub hint: String,
    /// Lists to choose from, with what is chosen already.
    pub rest: Vec<(String, String)>,
}

/// The field for an answer and the button that sends it, if the notification has both.
pub fn reply(xml: &str) -> Option<Reply> {
    let part = &xml[xml.find("<actions")?..];
    let part = &part[..part.find("</actions").unwrap_or(part.len())];
    let tags = |name: &'static str| {
        let mut rest = part;
        std::iter::from_fn(move || loop {
            rest = &rest[rest.find(name)? + name.len()..];
            let end = end_of_tag(rest)?;
            let tag = &rest[..end];
            rest = &rest[end + 1..];
            if tag.starts_with(char::is_whitespace) {
                return Some(tag);
            }
        })
    };
    let text = |t: &str| attr(t, "type").is_some_and(|k| k.eq_ignore_ascii_case("text"));
    let field = tags("<input").find(|t| text(t))?;
    let id = attr(field, "id").filter(|i| !i.is_empty())?;
    // Whatever opens an address or belongs to Windows does not take the words anywhere.
    let sends = |t: &&str| attr(t, "activationType").is_none_or(|k| k.eq_ignore_ascii_case("foreground") || k.eq_ignore_ascii_case("background"));
    let button = tags("<action").filter(sends).find(|t| attr(t, "hint-inputId").as_deref() == Some(&id));
    // Without a word on which button it is, only a single one is sure to be the right one.
    let button = button.or_else(|| {
        let mut all = tags("<action").filter(sends).filter(|t| attr(t, "placement").is_none());
        all.next().filter(|_| all.next().is_none())
    })?;
    let rest = tags("<input").filter(|t| !text(t)).filter_map(|t| Some((attr(t, "id")?, attr(t, "defaultInput").unwrap_or_default()))).take(8).collect();
    Some(Reply { args: attr(button, "arguments").unwrap_or_default(), hint: attr(field, "placeHolderContent").unwrap_or_default(), field: id, rest })
}

/// The class that a package has named for its notifications, from its manifest. `app`: which of its programs.
pub fn activator(manifest: &str, app: &str) -> Option<String> {
    let of = |s: &str| {
        let at = s.find("ToastActivatorCLSID")?;
        let rest = &s[s[..at].rfind('<')?..];
        attr(&rest[..end_of_tag(rest)?], "ToastActivatorCLSID")
    };
    let mut rest = manifest;
    while let Some(i) = rest.find("<Application") {
        rest = &rest[i + 12..];
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let whole = &rest[..rest.find("</Application>").unwrap_or(rest.len())];
        if end_of_tag(whole).and_then(|e| attr(&whole[..e], "Id")).as_deref() == Some(app) {
            return of(whole);
        }
    }
    None
}

/// The picture that stands in for the app's icon, if it is a file on this PC.
pub fn face(xml: &str) -> Option<Face> {
    let mut rest = xml;
    while let Some(i) = rest.find("<image") {
        rest = &rest[i + 6..];
        let tag = &rest[..rest.find('>')?];
        if attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")) {
            let path = file(&attr(tag, "src")?)?;
            return Some(Face { path, round: attr(tag, "hint-crop").is_some_and(|c| c.eq_ignore_ascii_case("circle")) });
        }
    }
    None
}

/// Where a click on it leads, if that is an address anybody can open. Everything else in `launch` is
/// for the program that sent it.
pub fn link(xml: &str) -> Option<String> {
    let rest = &xml[xml.find("<toast")? + 6..];
    let tag = &rest[..end_of_tag(rest)?];
    if !tag.starts_with(char::is_whitespace) || !attr(tag, "activationType")?.eq_ignore_ascii_case("protocol") {
        return None;
    }
    attr(tag, "launch").filter(|l| is_link(l))
}
/// What the program that sent it wants to hear when it is clicked: which conversation it is, most of all.
pub fn launch(xml: &str) -> Option<String> {
    let rest = &xml[xml.find("<toast")? + 6..];
    let tag = &rest[..end_of_tag(rest)?];
    let ours = attr(tag, "activationType").is_none_or(|t| t.eq_ignore_ascii_case("foreground") || t.eq_ignore_ascii_case("background"));
    attr(tag, "launch").filter(|l| ours && tag.starts_with(char::is_whitespace) && !l.is_empty())
}
/// `ms-settings:…` or `https://…`, but no file and nothing that starts a program by its path.
fn is_link(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else { return false };
    // One letter is a drive.
    let named = scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    named
        && !["file", "shell", "search", "search-ms", "ms-search", "ms-msdt", "ms-officecmd", "ms-cxh", "ms-cxh-full", "javascript", "vbscript", "data", "ldap"]
            .iter()
            .any(|n| scheme.eq_ignore_ascii_case(n))
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let mut at = 0;
    loop {
        let i = at + tag[at..].find(name)?;
        at = i + name.len();
        let Some(v) = tag[at..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        if !tag[..i].ends_with(char::is_whitespace) {
            continue;
        }
        let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let v = &v[1..];
        return Some(plain(&v[..v.find(q)?]));
    }
}
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').unwrap_or(0);
        let c = match rest.get(1..end).unwrap_or("") {
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        // Whatever it is instead stays as it is.
        out.push(c.unwrap_or('&'));
        rest = &rest[if c.is_some() { end + 1 } else { 1 }..];
    }
    out + rest
}
/// `C:\…` or `file:///C:/…`. Whatever would have to be fetched is left alone.
fn file(src: &str) -> Option<String> {
    let p = match src.get(..5) {
        Some(f) if f.eq_ignore_ascii_case("file:") => decode(src[5..].trim_start_matches('/')),
        _ => src.to_string(),
    };
    let p = p.replace('/', "\\");
    let b = p.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then_some(p)
}
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_words() {
        let xml = &r#"<toast launch="a>b"><visual><binding template="ToastGeneric"><text hint-maxLines="1"> Ola &amp; Jan </text><text/><text></text>
            <image src="x"/><group><subgroup><text id='2' lang="a>b">1 &lt; 2 &#380;&#x142;&nbsp;</text></subgroup></group><text><![CDATA[a & b]]></text><text>c{end}d</text></binding></visual>
            <actions><input id="r" type="text"/><action content="x"/><text>no</text></actions></toast>"#
            .replace("{end}", "\r\n");
        assert_eq!(lines(xml), ["Ola & Jan", "1 < 2 żł&nbsp;", "a & b", "c\nd"]);
        for x in ["", "<text", "<text>", "<text>ą", "<texts>a</texts>", "<text a=\"", "<toast><visual/></toast>", "&", "<text>&</text"] {
            assert!(lines(x).iter().all(|l| l == "&"), "{x}");
        }
    }
    #[test]
    fn finds_how_to_answer() {
        // As Telegram has it.
        let xml = r#"<toast launch="action=open&amp;pid=1&amp;peer=5"><visual><binding><text>a</text></binding></visual><actions>
            <input id="fastReply" type="text" placeHolderContent="Tr&#7843; l&#7901;i"/>
            <action content="Send" arguments="action=reply&amp;pid=1&amp;peer=5" activationType="background" imageUri="file:///C:/a.png" hint-inputId="fastReply"/>
            <action content="" arguments="action=mark&amp;pid=1&amp;peer=5" activationType="background"/></actions></toast>"#;
        assert_eq!(reply(xml), Some(Reply { field: "fastReply".into(), args: "action=reply&pid=1&peer=5".into(), hint: "Trả lời".into(), rest: vec![] }));
        let one = r#"<toast><actions><input id='l' type='selection' defaultInput='2'><selection id='2' content='x'/></input><input type='text' id='t'/><action content='Send' arguments='go'/><action activationType='protocol' arguments='https://a.b' content='Open'/></actions></toast>"#;
        assert_eq!(reply(one), Some(Reply { field: "t".into(), args: "go".into(), hint: String::new(), rest: vec![("l".into(), "2".into())] }));
        for x in [
            "",
            "<actions",
            "<toast><actions><input id=\"a\" type=\"text\"",
            // Nothing to write in, nothing to send with, or no telling which.
            r#"<toast><actions><action content="a" arguments="b"/></actions></toast>"#,
            r#"<toast><actions><input id="a" type="text"/></actions></toast>"#,
            r#"<toast><actions><input id="a" type="text"/><action content="a" arguments="b"/><action content="c" arguments="d"/></actions></toast>"#,
            r#"<toast><actions><input id="a" type="text"/><action content="a" activationType="protocol" arguments="x:y" hint-inputId="a"/></actions></toast>"#,
            r#"<toast><visual><input id="a" type="text"/><action content="a" arguments="b"/></visual></toast>"#,
        ] {
            assert_eq!(reply(x), None, "{x}");
        }
    }
    #[test]
    fn finds_who_takes_the_answer() {
        let m = r#"<Package><Applications><Application Id="Other"><x/></Application><Application Id="App" Executable="a.exe"><Extensions>
            <desktop:Extension Category="windows.toastNotificationActivation"><desktop:ToastNotificationActivation ToastActivatorCLSID="0F82E845-CB89-4039-BDBF-67CA33254C76"/></desktop:Extension>
            </Extensions></Application></Applications></Package>"#;
        assert_eq!(activator(m, "App").as_deref(), Some("0F82E845-CB89-4039-BDBF-67CA33254C76"));
        for (m, a) in [
            (m, "Other"),
            (m, "x"),
            ("", "App"),
            ("<Application", "App"),
            ("ToastActivatorCLSID", ""),
            ("<Application Id=\"a\">ToastActivatorCLSID", "a"),
            ("<Application Id=\"a\">\u{1F600}ToastActivatorCLSID=\"x\">", "a"),
        ] {
            assert_eq!(activator(m, a), None);
        }
    }
    #[test]
    fn finds_who_wrote() {
        let f = |p: &str, round| Some(Face { path: p.into(), round });
        assert_eq!(face(r#"<toast><image placement="hero" src="C:\a.png"/><image placement="appLogoOverride" hint-crop="circle" src="C:\b &amp; c.png"/></toast>"#), f(r"C:\b & c.png", true));
        assert_eq!(face("<image src='file:///C%3A%5CTemp%5Cz%C4%85b.png' placement = 'appLogoOverride'/>"), f(r"C:\Temp\ząb.png", false));
        assert_eq!(face(r#"<image id="1" placement="appLogoOverride" src="C:\Temp/x"/>"#), f(r"C:\Temp\x", false));
    }
    #[test]
    fn comments_and_blanks_are_no_words() {
        let f = |b: &str| lines(&format!("<toast><visual><binding>{b}</binding></visual></toast>"));
        assert_eq!(f("<!-- <text>old</text> --><text>a</text><text>{title}</text><!-- open"), ["a"]);
        assert_eq!(f("<text><![CDATA[a <!-- b]]></text><text>{a b}</text>"), ["a <!-- b", "{a b}"]);
        for l in ["search-ms:query=x&crumb=location:\\\\pc\\x", "MS-MSDT:/id x", "javascript:x"] {
            assert!(!is_link(l), "{l}");
        }
        assert!(is_link("ms-settings:printers"));
    }
    #[test]
    fn finds_what_the_program_wants_to_hear() {
        assert_eq!(launch(r#"<toast launch="type=click&amp;tag=12"><visual/></toast>"#).as_deref(), Some("type=click&tag=12"));
        assert_eq!(launch(r#"<toast activationType="Background" launch="a"/>"#).as_deref(), Some("a"));
        for x in ["", "<toast>", r#"<toast launch=""/>"#, r#"<toast activationType="protocol" launch="https://a.b"/>"#, r#"<toast><action launch="a"/></toast>"#] {
            assert_eq!(launch(x), None, "{x}");
        }
    }
    #[test]
    fn finds_where_a_click_leads() {
        let to = |l: &str| Some(l.to_string());
        assert_eq!(link(r#"<toast activationType="protocol" launch="ms-settings:printers"><visual/></toast>"#), to("ms-settings:printers"));
        assert_eq!(link("<?xml version='1.0'?><toast launch='https://example.com/?a=1&amp;b=>' scenario='reminder' activationType = 'Protocol'/>"), to("https://example.com/?a=1&b=>"));
        for x in [
            "",
            "<toast",
            "<toast>",
            "<toasts activationType=\"protocol\" launch=\"a-b:c\"/>",
            // Only the program itself knows what this means.
            r#"<toast launch="ms-settings:printers"/>"#,
            r#"<toast activationType="foreground" launch="ms-settings:printers"/>"#,
            r#"<toast activationType="protocol"/>"#,
            // A button leads somewhere else than the notification.
            r#"<toast><actions><action activationType="protocol" launch="ms-settings:printers"/></actions></toast>"#,
            // Nothing that would start a program or open a file.
            r#"<toast activationType="protocol" launch=""/>"#,
            r#"<toast activationType="protocol" launch="calc.exe"/>"#,
            r#"<toast activationType="protocol" launch="C:\Windows\notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="\\server\a.exe"/>"#,
            r#"<toast activationType="protocol" launch="File:///C:/Windows/notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="shell:AppsFolder\x"/>"#,
            r#"<toast activationType="protocol" launch=" ms-settings:printers"/>"#,
            r#"<toast activationType="protocol" launch="1a:b"/>"#,
        ] {
            assert_eq!(link(x), None, "{x}");
        }
    }
    #[test]
    fn leaves_the_rest_alone() {
        for x in [
            "",
            "<image",
            "<image >",
            r#"<image src="C:\a.png"/>"#,
            r#"<image placement="appLogoOverride" src="https://example.com/a.png"/>"#,
            r#"<image placement="appLogoOverride" src="ms-appx:///a.png"/>"#,
            r#"<image placement="appLogoOverride" src="\\server\a.png"/>"#,
            r#"<image placement="appLogoOverride" xsrc="C:\a.png"/>"#,
            "<image placement=\"appLogoOverride\" src=\"ą",
        ] {
            assert_eq!(face(x), None, "{x}");
        }
    }
}
