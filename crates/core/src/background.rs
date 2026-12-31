//! What is known about programs in the background, so that it survives a restart of ours. Windows gives nobody the list of
//! icons, programs send theirs only once, and quite a few do not send them again when asked.
use serde::{Deserialize, Serialize};

/// An icon as it is kept in a file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub window: i64,
    pub uid: u32,
    /// Hexadecimal; empty for an icon without one.
    pub guid: String,
    pub callback: u32,
    pub version: u32,
    pub hidden: bool,
    pub key: String,
    pub name: String,
    pub tip: String,
    /// The process, and when it began: numbers are used again.
    pub process: u32,
    pub born: u64,
    /// A PNG file in hexadecimal letters.
    pub picture: String,
    /// Its program adds one more each time it is asked for its icons.
    pub repeats: bool,
}

impl Kept {
    /// Is the window still that of the program that sent the icon?
    pub fn lives(&self, owner: Option<(u32, u64)>) -> bool {
        self.window != 0 && self.process != 0 && owner == Some((self.process, self.born))
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = s.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    let (pairs, rest) = digits.as_chunks::<2>();
    rest.is_empty().then(|| pairs.iter().map(|p| p[0] << 4 | p[1]).collect())
}

/// `{699E423D-73DA-42BA-B94E-881FF8672467}` as the number it is in memory.
pub fn guid(s: &str) -> Option<u128> {
    let s = s.trim().strip_prefix('{')?.strip_suffix('}')?;
    let parts: Vec<&str> = s.split('-').collect();
    if parts.iter().map(|p| p.len()).ne([8, 4, 4, 4, 12]) {
        return None;
    }
    let mut b = unhex(&parts.concat())?;
    // The first three are numbers, the rest are bytes.
    b[..4].reverse();
    b[4..6].reverse();
    b[6..8].reverse();
    Some(u128::from_le_bytes(b.try_into().ok()?)).filter(|v| *v != 0)
}

/// Windows notes down where a program with an icon is, but names some folders by their id: `{6D80…}\Riot Vanguard\vgtray.exe`.
pub fn is_program(noted: &str, path: &str) -> bool {
    let (noted, path) = (noted.to_lowercase(), path.to_lowercase());
    match noted.strip_prefix('{').and_then(|s| s.split_once('}')) {
        Some((_, rest)) => rest.starts_with('\\') && rest.len() > 1 && path.ends_with(rest),
        None => !noted.is_empty() && noted == path,
    }
}

/// The apps to open for a program that only keeps an icon for them, by the names Windows knows them by. The first that is
/// there is the one. A `!` at the end stands for whatever comes after it.
pub fn stands_for(program: &str) -> &'static [&'static str] {
    let file = program.rsplit('\\').next().unwrap_or(program).to_lowercase();
    match file.as_str() {
        "nvcontainer.exe" | "nvdisplay.container.exe" => &["com.nvidia.nvapp", "NVIDIACorp.NVIDIAControlPanel_56jybvy8sckqj!"],
        _ => &[],
    }
}
pub fn is_app(wanted: &str, id: &str) -> bool {
    match wanted.strip_suffix('!') {
        Some(package) => id.split_once('!').is_some_and(|(p, _)| p.eq_ignore_ascii_case(package)),
        None => id.eq_ignore_ascii_case(wanted),
    }
}

/// What is known of an app in the list of apps.
#[derive(Clone, Copy, Debug)]
pub struct Installed<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub target: &'a str,
    /// The folder of a package.
    pub place: &'a str,
}
/// The folders below those that many programs share, and how many of them have to be the same to mean one program.
fn below(path: &str) -> Option<(Vec<String>, usize)> {
    let mut p: Vec<String> = path.split('\\').map(|s| s.to_lowercase()).collect();
    if p.len() < 3 || !p[0].ends_with(':') {
        return None;
    }
    p.pop();
    let (skip, need) = match p[1].as_str() {
        "windows" => return None,
        "program files" | "program files (x86)" | "programdata" => (2, 2),
        "users" if p.get(3).is_some_and(|s| s == "appdata") => (if p.get(5).is_some_and(|s| s == "programs") { 6 } else { 5 }, 1),
        "users" => return None,
        _ => (1, 2),
    };
    Some((p.split_off(skip.min(p.len())), need))
}
/// The app to open for an icon that cannot be told about clicks, and whether that is certain enough to do it at once.
pub fn app_for(program: &str, tip: &str, apps: &[Installed]) -> Option<(usize, bool)> {
    if program.is_empty() {
        return None;
    }
    if let Some(i) = apps.iter().position(|a| a.target.eq_ignore_ascii_case(program)) {
        return Some((i, true));
    }
    if let Some(i) = stands_for(program).iter().find_map(|w| apps.iter().position(|a| is_app(w, a.id))) {
        return Some((i, true));
    }
    let low = program.to_lowercase();
    let inside = |place: &str| !place.is_empty() && low.strip_prefix(&place.to_lowercase()).is_some_and(|r| r.starts_with('\\'));
    let (own, need) = below(program).unwrap_or_default();
    let removes = |a: &Installed| ["unins", "gỡ "].iter().any(|w| a.name.to_lowercase().contains(w)) || a.target.to_lowercase().rsplit('\\').next().is_some_and(|f| f.starts_with("unins"));
    // How many folders it has in common with each.
    let near: Vec<(usize, usize)> = (apps.iter().enumerate())
        .filter(|(_, a)| !removes(a))
        .filter_map(|(i, a)| {
            if inside(a.place) {
                return Some((i, usize::MAX));
            }
            let (its, _) = below(a.target)?;
            let n = own.iter().zip(&its).take_while(|(x, y)| x == y).count();
            let shared = ["common files", "microsoft", "packages", "temp"];
            (n > 1 || n == 1 && !shared.contains(&own[0].as_str())).then_some((i, n))
        })
        .collect();
    let best = near.iter().map(|n| n.1).max()?;
    let mut of: Vec<usize> = near.iter().filter(|n| n.1 == best).map(|n| n.0).collect();
    if of.len() > 1 {
        of.retain(|i| !tip.is_empty() && tip.to_lowercase().contains(&apps[*i].name.to_lowercase()));
    }
    // Of several nobody can say which is meant.
    (of.len() == 1).then(|| (of[0], best >= need.max(1)))
}

/// Which pin an icon has. Some programs number theirs anew each time, so a pin whose icon is not there goes to another of
/// the same program. `keys`: those of all icons that are there.
pub fn pin_for<'a>(pins: &'a [String], key: &str, keys: &[&str]) -> Option<&'a str> {
    if let Some(p) = pins.iter().find(|p| *p == key) {
        return Some(p);
    }
    let of = |k: &str| k.rsplit_once(':').filter(|_| !k.starts_with("guid:")).map(|p| p.0.to_owned());
    let own = of(key)?;
    let mut left: Vec<&str> = keys.iter().copied().filter(|k| of(k).as_ref() == Some(&own) && !pins.iter().any(|p| p == k)).collect();
    left.dedup();
    let at = left.iter().position(|k| *k == key)?;
    pins.iter().filter(|p| of(p).as_ref() == Some(&own) && !keys.contains(&p.as_str())).nth(at).map(|p| p.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_of_an_icon_that_cannot_be_clicked() {
        let app = |id, name, target| Installed { id, name, target, place: "" };
        let apps = [
            app("gcc", "GIGABYTE Control Center", r"C:\Program Files\GIGABYTE\Control Center\LaunchGCC.exe"),
            app("un", "Uninstall", r"C:\Program Files\GIGABYTE\Control Center\uninst.exe"),
            app("smart", "Smart Backup", r"C:\Program Files\GIGABYTE\Smart Backup\RPMMgr.exe"),
            app("edge", "Microsoft Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
            app("git1", "Git Bash", r"C:\Program Files\Git\git-bash.exe"),
            app("git2", "Git CMD", r"C:\Program Files\Git\git-cmd.exe"),
            app("riot", "Riot Client", r"C:\Riot Games\Riot Client\RiotClientServices.exe"),
            app("chat", "Chat", r"C:\Users\me\AppData\Local\Programs\Chat\Chat.exe"),
            app("acme", "Acme One", r"C:\Program Files\Acme\One\one.exe"),
            Installed { id: "wa", name: "WhatsApp", target: "", place: r"C:\Program Files\WindowsApps\WhatsApp_1_x64" },
        ];
        let of = |p: &str, tip: &str| app_for(p, tip, &apps).map(|(i, sure)| (apps[i].id, sure));
        assert_eq!(of(r"c:\program files\git\GIT-CMD.exe", ""), Some(("git2", true)));
        assert_eq!(of(r"C:\Program Files\GIGABYTE\Control Center\Lib\GCC.exe", ""), Some(("gcc", true)), "never what removes it");
        assert_eq!(of(r"C:\Program Files\WindowsApps\WhatsApp_1_x64\WhatsApp.Root.exe", ""), Some(("wa", true)));
        assert_eq!(of(r"C:\Users\me\AppData\Local\Programs\Chat\tray\t.exe", ""), Some(("chat", true)));
        assert_eq!(of(r"C:\Riot Games\Riot Client\x\tray.exe", ""), Some(("riot", true)));
        // The same maker is a guess, and one of several is none.
        assert_eq!(of(r"C:\Program Files\Acme\Two\tray.exe", ""), Some(("acme", false)));
        assert_eq!(of(r"C:\Program Files\GIGABYTE\Other\a.exe", ""), None);
        assert_eq!(of(r"C:\Program Files\Git\tray.exe", ""), None);
        assert_eq!(of(r"C:\Program Files\Git\tray.exe", "Git Bash: ready"), Some(("git1", false)));
        for none in ["", "tray.exe", r"C:\Windows\System32\a.exe", r"C:\Program Files\Microsoft\OneDrive\OneDrive.exe", r"C:\a.exe", r"\\", r"C:\Program Files\a.exe"] {
            assert_eq!(of(none, ""), None, "{none}");
        }
    }
    #[test]
    fn a_pin_follows_a_program_that_counts_up() {
        let pins = ["app:intel:2".to_string(), "guid:77".into(), "app:chat:1".into()];
        assert_eq!(pin_for(&pins, "app:intel:2", &["app:intel:2"]), Some("app:intel:2"));
        assert_eq!(pin_for(&pins, "app:intel:8", &["app:chat:1", "app:intel:8"]), Some("app:intel:2"));
        assert_eq!(pin_for(&pins, "app:intel:8", &["app:intel:2", "app:intel:8"]), None, "the pinned one is there");
        assert_eq!(pin_for(&pins, "app:intel:9", &["app:intel:8", "app:intel:9"]), None, "one pin, one icon");
        assert_eq!(pin_for(&pins, "guid:78", &["guid:78"]), None);
        assert_eq!(pin_for(&pins, "", &[""]), None);
    }

    #[test]
    fn an_icon_opens_the_app_it_is_there_for() {
        let of = |p: &str, id: &str| stands_for(p).iter().any(|w| is_app(w, id));
        let nv = r"C:\Program Files\NVIDIA Corporation\NvContainer\NvContainer.exe";
        assert!(of(nv, "com.nvidia.nvapp") && of("NVDisplay.Container.exe", "NVIDIACorp.NVIDIAControlPanel_56jybvy8sckqj!NVIDIACorp.NVIDIAControlPanel"));
        assert!(!of(nv, "com.nvidia.nvapp2") && !of(nv, "NVIDIACorp.NVIDIAControlPanel_56jybvy8sckqj") && !of(r"C:\zalo.exe", "com.nvidia.nvapp"));
    }

    #[test]
    fn a_number_used_again_is_another_program() {
        let k = Kept { window: 5, process: 7, born: 100, ..Default::default() };
        assert!(k.lives(Some((7, 100))));
        assert!(!k.lives(Some((7, 101))), "started later");
        assert!(!k.lives(Some((8, 100))));
        assert!(!k.lives(None), "the window is gone");
        assert!(!Kept::default().lives(Some((0, 0))));
    }
    #[test]
    fn bytes_there_and_back() {
        let b: Vec<u8> = (0..=255).collect();
        assert_eq!(unhex(&hex(&b)), Some(b));
        assert_eq!((unhex(""), unhex("0"), unhex("0g"), unhex("ộộ")), (Some(vec![]), None, None, None));
    }
    #[test]
    fn a_guid_is_read_as_programs_send_it() {
        let v = guid("{7820AE73-23E3-4229-82C1-E41CB67D5B9C}").unwrap();
        assert_eq!(v as u32, 0x7820_AE73);
        assert_eq!(v.to_le_bytes()[8..], [0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C]);
        for bad in ["", "{}", "7820AE73-23E3-4229-82C1-E41CB67D5B9C", "{7820AE73-23E3-4229-82C1-E41CB67D5B9}", "{00000000-0000-0000-0000-000000000000}", "{ộ820AE73-23E3-4229-82C1-E41CB67D5B9C}"] {
            assert_eq!(guid(bad), None, "{bad}");
        }
    }
    #[test]
    fn programs_in_folders_with_an_id() {
        let noted = r"{6D809377-6AF0-444B-8957-A3773F02200E}\Riot Vanguard\vgtray.exe";
        assert!(is_program(noted, r"C:\Program Files\Riot Vanguard\VGTRAY.exe"));
        assert!(!is_program(noted, r"C:\Program Files\Other\vgtray.exe"));
        assert!(is_program(r"C:\A\b.exe", r"c:\a\B.exe") && !is_program(r"C:\A\b.exe", r"D:\C:\A\b.exe"));
        assert!(!is_program("", "") && !is_program("{x}", r"C:\a.exe") && !is_program(r"{x}\", r"C:\a\"));
    }
}
