//! All settings in one file, to keep or to take along to another computer.
use crate::config::Config;
use crate::lyrics::Shifts;
use crate::store::{OwnEvent, Todo};
use serde::{Deserialize, Serialize};

pub const ENDING: &str = "obar";
/// Nothing this program writes is anywhere near as large.
pub const LARGEST: u64 = 8 << 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    /// Tells our files from others.
    /// Files of the program under its old name open too.
    #[serde(alias = "orangebar")]
    obar: u32,
    /// Who has written it, for people who look into the file.
    #[serde(default)]
    version: String,
    config: String,
    #[serde(default)]
    pub todos: Vec<Todo>,
    #[serde(default)]
    pub events: Vec<OwnEvent>,
    #[serde(default)]
    pub lyrics: Shifts,
}

impl Backup {
    /// What was copied and the notifications are never in it.
    pub fn new(c: &Config, todos: &[Todo], events: &[OwnEvent], lyrics: &Shifts) -> Option<Backup> {
        Some(Backup { obar: 1, version: env!("CARGO_PKG_VERSION").into(), config: toml::to_string_pretty(c).ok()?, todos: todos.to_vec(), events: events.to_vec(), lyrics: lyrics.clone() })
    }
    pub fn text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
    /// `None` for any file that is not one of ours, or is damaged.
    pub fn read(text: &str) -> Option<Backup> {
        let b: Backup = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        // Settings with a mistake in them would silently become the defaults.
        (b.obar >= 1 && b.config.parse::<toml::Table>().is_ok()).then_some(b)
    }
    pub fn config(&self) -> Config {
        Config::parse(&self.config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;

    #[test]
    fn everything_comes_back() {
        let mut c = Config::default();
        (c.look.accent, c.general.name) = ("#112233".into(), "Đạt".into());
        let todos = [Todo { text: "Mua cam".into(), done: false, day: Date::new(2026, 12, 28) }];
        let mut l = Shifts::default();
        l.set("song", 250);
        let text = Backup::new(&c, &todos, &[], &l).unwrap().text();
        let b = Backup::read(&text).unwrap();
        assert_eq!((&b.todos[..], &b.lyrics), (&todos[..], &l));
        assert_eq!(b.config(), c);
    }
    #[test]
    fn other_files_are_refused() {
        for bad in ["", "{}", "[]", "hello", r#"{"obar":0,"config":""}"#, r#"{"obar":1,"config":"= broken"}"#, r#"{"obar":1}"#] {
            assert_eq!(Backup::read(bad), None, "{bad}");
        }
        assert!(Backup::read(r#"{"obar":2,"config":"","something":"newer"}"#).is_some());
    }
}
