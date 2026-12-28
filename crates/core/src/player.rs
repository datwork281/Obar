//! Which program in the volume list a song comes from. Media controls name a player by its app id, the volume list
//! by the path of its program, and nothing in Windows ties the two together.

/// `app`: the id the media controls give. `windows`: app ids and programs of what is open. `heard`: programs that have
/// a volume of their own, and whether they make a sound right now.
pub fn program<'a>(app: &str, playing: bool, windows: impl Iterator<Item = (&'a str, &'a str)>, heard: &[(&'a str, bool)]) -> Option<&'a str> {
    let heard: Vec<(&str, bool)> = heard.iter().copied().filter(|(exe, _)| !exe.is_empty()).collect();
    let find = |is: &dyn Fn(&str) -> bool| heard.iter().find(|(exe, _)| is(exe)).map(|(exe, _)| *exe);
    // Its window has the same id. Firefox and others go by an id that is only a number.
    for (id, exe) in windows {
        if !id.is_empty() && id.eq_ignore_ascii_case(app) {
            if let Some(exe) = find(&|e| e.eq_ignore_ascii_case(exe)) {
                return Some(exe);
            }
        }
    }
    // Apps from the Store: `Name_hash!App` lives in a folder called `Name_1.2.3_x64__hash`.
    if let Some((name, hash)) = app.split_once('!').and_then(|(family, _)| family.rsplit_once('_')) {
        let (from, to) = (format!("{}_", name.to_lowercase()), format!("__{}", hash.to_lowercase()));
        if let Some(exe) = find(&|e| e.to_lowercase().split('\\').any(|d| d.starts_with(&from) && d.ends_with(&to))) {
            return Some(exe);
        }
    }
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let id = plain(app);
    let stem = |exe: &str| plain(exe.rsplit('\\').next().unwrap_or(exe).rsplit_once('.').map_or(exe, |(s, _)| s));
    if let Some(exe) = find(&|e| Some(stem(e)).is_some_and(|s| s.chars().count() > 2 && id.contains(&s))) {
        return Some(exe);
    }
    // The only one to be heard while the song plays.
    let mut loud = heard.iter().filter(|(_, on)| *on);
    match (loud.next(), loud.next()) {
        (Some((exe, _)), None) if playing => Some(exe),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SPOTIFY: &str = r"C:\Users\a\AppData\Roaming\Spotify\Spotify.exe";
    const STORE: &str = r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.250.0_x64__zpdnekdrzrea0\Spotify.exe";
    const PLAYER: &str = r"C:\Program Files\WindowsApps\Microsoft.ZuneMusic_11.2_x64__8wekyb3d8bbwe\Microsoft.Media.Player.exe";
    const FOX: &str = r"C:\Program Files\Mozilla Firefox\firefox.exe";
    const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
    const ZING: &str = r"C:\Users\a\AppData\Local\Programs\zing-mp3\Zing MP3.exe";
    const GAME: &str = r"C:\Games\game.exe";

    #[test]
    fn players_are_found_by_name_folder_or_window() {
        let none = || std::iter::empty();
        let all = [(GAME, true), (SPOTIFY, false), (PLAYER, false), (FOX, true), (EDGE, true), (ZING, false)];
        assert_eq!(program("Spotify.exe", true, none(), &all), Some(SPOTIFY));
        assert_eq!(program("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", true, none(), &[(GAME, true), (STORE, true)]), Some(STORE));
        assert_eq!(program("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", false, none(), &all), Some(PLAYER));
        assert_eq!(program("MSEdge", false, none(), &all), Some(EDGE));
        assert_eq!(program("com.vng.zingmp3", false, none(), &all), Some(ZING));
        assert_eq!(program("308046B0AF4A39CB", true, [("308046B0AF4A39CB", FOX)].into_iter(), &all), Some(FOX));
    }
    #[test]
    fn a_guess_only_when_nothing_else_is_heard() {
        let none = || std::iter::empty();
        assert_eq!(program("308046B0AF4A39CB", true, none(), &[(FOX, true), (SPOTIFY, false), ("", true)]), Some(FOX));
        assert_eq!(program("308046B0AF4A39CB", true, none(), &[(FOX, true), (GAME, true)]), None);
        assert_eq!(program("308046B0AF4A39CB", false, none(), &[(FOX, true)]), None);
        assert_eq!(program("Spotify.exe", true, none(), &[]), None);
    }
}
