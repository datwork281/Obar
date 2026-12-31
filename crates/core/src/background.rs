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

#[cfg(test)]
mod tests {
    use super::*;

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
