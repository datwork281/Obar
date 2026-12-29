//! When the bar and the pill come out, and when they stay away.

/// Whether to step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening our bar and Start menu underneath it.
pub fn step_aside(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}
/// Is the program a game, by where it lies or because the user said so?
pub fn is_game(exe: &str, said: &[String]) -> bool {
    let exe = exe.to_lowercase();
    exe.contains("\\steamapps\\common\\") || said.iter().any(|e| !e.is_empty() && exe.ends_with(&e.to_lowercase()))
}

/// What the pill has to say at the moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Says {
    /// The volume, the brightness or the language of the keyboard, just changed.
    pub keys: bool,
    /// Something brief: a message, a code, a screenshot, a new song, a download, or files that are being carried.
    pub brief: bool,
    /// The words of a song, as long as it plays.
    pub words: bool,
}
/// How things stand where it would come out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct There {
    /// A video or a game has the whole screen.
    pub full: bool,
    /// A window needs the place, such as for its tabs.
    pub crowded: bool,
    /// The user has pushed the pill away.
    pub tucked: bool,
}
impl Says {
    /// Is that worth coming out for? Over a video only what the keys did is. Where a window needs the place, only what is
    /// brief, not what lasts as long as music plays. Pushed away, it stays there for everything but what is new.
    /// `stay`: the user wants it to be there always.
    pub fn worth(self, stay: bool, at: There) -> bool {
        self.keys || !at.full && (self.brief || (stay || self.words) && !at.crowded && !at.tucked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside(true, true, false, false, false));
        assert!(!step_aside(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside(true, false, false, false, true));
        assert!(!step_aside(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside(false, true, true, true, false));
        assert!(!step_aside(false, true, true, false, true));
    }
    #[test]
    fn games_by_their_place_or_their_name() {
        let said = ["Osu!.exe".to_string(), String::new()];
        assert!(is_game(r"D:\SteamLibrary\SteamApps\common\Hades\Hades.exe", &[]));
        assert!(is_game(r"C:\Games\osu!.exe", &said));
        assert!(!is_game(r"C:\Windows\notepad.exe", &said), "an empty line in the list is no game");
        assert!(!is_game("", &said));
    }
    #[test]
    fn the_pill_comes_out_for_what_matters_there() {
        let (free, full) = (There::default(), There { full: true, ..Default::default() });
        let (crowded, tucked) = (There { crowded: true, ..Default::default() }, There { tucked: true, ..Default::default() });
        let (keys, brief, words) = (Says { keys: true, ..Default::default() }, Says { brief: true, ..Default::default() }, Says { words: true, ..Default::default() });
        // Free, over a video, over tabs, pushed away.
        for (what, stay, want) in [
            (Says::default(), false, [false, false, false, false]),
            (Says::default(), true, [true, false, false, false]),
            (keys, false, [true, true, true, true]),
            (brief, false, [true, false, true, true]),
            (words, false, [true, false, false, false]),
        ] {
            assert_eq!([free, full, crowded, tucked].map(|at| what.worth(stay, at)), want, "{what:?} {stay}");
        }
    }
}
