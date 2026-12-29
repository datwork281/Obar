//! Does a copied text look like a password or a key? Password managers say so themselves; this is for the rest. It is a
//! guess: what it takes for one is only not kept in the list, and can be pasted all the same.

/// What the keys of well-known services begin with, and how long they are at least.
const KEYS: &[(&str, usize)] = &[
    ("sk-", 20),
    ("sk_live_", 20),
    ("sk_test_", 20),
    ("rk_live_", 20),
    ("pk_live_", 20),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("github_pat_", 30),
    ("glpat-", 20),
    ("xoxb-", 20),
    ("xoxp-", 20),
    ("xapp-", 20),
    ("AKIA", 20),
    ("ASIA", 20),
    ("AIza", 35),
    ("ya29.", 30),
    ("hf_", 30),
    ("npm_", 30),
    ("dop_v1_", 30),
    ("SG.", 40),
];

pub fn looks_secret(text: &str) -> bool {
    let t = text.trim();
    if t.contains("PRIVATE KEY-----") {
        return true;
    }
    if t.contains(char::is_whitespace) || !t.is_ascii() || t.len() < 8 {
        return false;
    }
    if KEYS.iter().any(|(k, n)| t.len() >= *n && t.starts_with(k)) || token(t) {
        return true;
    }
    if t.len() > 128 || address(t) {
        return false;
    }
    let has = |f: fn(&u8) -> bool| t.bytes().any(|b| f(&b));
    let (lower, upper, digit) = (has(u8::is_ascii_lowercase), has(u8::is_ascii_uppercase), has(u8::is_ascii_digit));
    if !(lower && upper && digit) {
        return false;
    }
    // One of the signs that a name, a version or a line of code has no use for at such a place.
    let odd = t.bytes().filter(|b| b"!@#$%^&*?~+=".contains(b)).count();
    let code = t.bytes().any(|b| b"(){}[]<>;\"'`,|".contains(&b));
    if odd > 0 && t.len() <= 40 && !code {
        return true;
    }
    // A long string in which letters and figures take turns without a word in it.
    let plain = t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_+/=".contains(&b));
    plain && t.len() >= 24 && turns(t) * 3 >= t.len()
}
/// `eyJ….eyJ….…`, which opens a door for whoever has it.
fn token(t: &str) -> bool {
    let mut p = t.split('.');
    t.len() > 40 && t.starts_with("eyJ") && p.by_ref().take(3).all(|x| x.len() > 8) && p.next().is_none()
}
/// Links, mail addresses, paths and names of files.
fn address(t: &str) -> bool {
    let mail = t
        .split_once('@')
        .is_some_and(|(a, b)| !a.is_empty() && !b.contains('@') && b.rsplit_once('.').is_some_and(|(h, end)| !h.is_empty() && end.len() >= 2 && end.bytes().all(|c| c.is_ascii_alphabetic())));
    let file = t
        .rsplit_once('.')
        .is_some_and(|(n, e)| !n.is_empty() && (2..=5).contains(&e.len()) && e.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && e.bytes().any(|c| c.is_ascii_lowercase()));
    t.contains("://") || t.starts_with("www.") || t.starts_with("mailto:") || t.contains('\\') || t.as_bytes().get(1) == Some(&b':') || t.starts_with(['/', '.', '~', '%', '#', '@']) || mail || file
}
/// How often the kind of character changes: small, large, figure.
fn turns(t: &str) -> usize {
    let kind = |b: u8| (b.is_ascii_lowercase(), b.is_ascii_uppercase(), b.is_ascii_digit());
    t.as_bytes().windows(2).filter(|w| kind(w[0]) != kind(w[1])).count()
}

#[cfg(test)]
mod tests {
    use super::looks_secret;

    #[test]
    fn passwords_and_keys() {
        for t in [
            "Tr0ub4dor&3",
            "  hN7$kq2!Lp  ",
            "P@ssw0rd2026",
            &["sk-", "ant-api03-abcdefghijklmnop"].concat(),
            &["ghp", "_abcdefghijklmnopqrstuvwxyz0123456789"].concat(),
            &["AKIA", "IOSFODNN7EXAMPLE"].concat(),
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U",
            "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXk\n-----END",
            "wJalrXUtnFEMI7K8MDENG9bPxRfiCYEXAMPLEKEY2x9QzT4",
        ] {
            assert!(looks_secret(t), "{t}");
        }
    }
    #[test]
    fn what_people_copy_all_day() {
        for t in [
            "",
            "12345678",
            "Xin chào",
            "Obar 0.2.0 is out!",
            "https://Example.com/a?B=1&c=2#D3",
            "Jan.Nowak2@Example.com",
            r"C:\Users\Me\A1.txt",
            "Report_2026-Q3(final).docx",
            "IMG_20261229_A1.jpeg",
            "#A1b2C3",
            "3f2504e0-4f89-41d3-9a0c-0305e82c3301",
            "9dc1b1f3c2a4e5d60718293a4b5c6d7e8f901234",
            "getUserById2",
            "smooth_core::places::Find2",
            "let x1=Foo(2);",
            "2026-12-29T15:41:23Z",
            "+84901234567",
            "MicrosoftWindowsNotepad8wekyb3d8bbwe",
        ] {
            assert!(!looks_secret(t), "{t}");
        }
    }
}
