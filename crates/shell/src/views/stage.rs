//! The music stage: the cover, the colours of it behind everything, and the words large enough to sing along.
use super::bar::percent;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Bitmap;
use smooth_core::color::Color;
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::{lyrics, rect, Rect};
use smooth_platform::image::Pixels;
use smooth_platform::media::Cmd;
use std::cell::RefCell;
use std::rc::Rc;

const PAD: f32 = 32.0;
const COVER: f32 = 272.0;
/// Under the cover: names, position, buttons, the volume, and how the words are moved.
const UNDER: f32 = 246.0;
/// The last of these, which is only there with words.
const SHIFT: f32 = 46.0;
/// Over the cover when it is alone: the buttons.
const HEAD: f32 = 28.0;
const LETTERS: f32 = 26.0;
const ROW: f32 = 34.0;
const GAP: f32 = 20.0;
/// How bright the words are that are not being sung.
const REST: f32 = 0.42;
/// How much one click moves the words.
const NUDGE: i32 = 250;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    // Without words there is nothing to put beside the cover.
    if st.wordless() && st.find.is_none() {
        return (PAD * 2.0 + COVER, (PAD * 2.0 + HEAD + COVER + UNDER - SHIFT).min(ctx.h - 60.0));
    }
    (960f32.min(ctx.w - 32.0), (PAD * 2.0 + COVER + UNDER).min(ctx.h - 60.0))
}

/// The colours of a cover as they stand behind the stage.
pub fn light(p: &Pixels) -> Rc<Bitmap> {
    const FEW: u32 = 12;
    let small = p.shrink(FEW, FEW);
    let n = if small.w == small.h { small.w as usize } else { 0 };
    let side = smooth_core::aura::SIZE as u32;
    Bitmap::new(side, side, smooth_core::aura::aura(&small.bgra, n))
}

thread_local! {
    /// For a song without a cover.
    static NIGHT: Rc<Bitmap> = Bitmap::new(1, 1, vec![0x1c, 0x18, 0x18, 0xff]);
}

/// What the list is about: another song, or words that have come, take its place softly.
pub fn list(st: &State) -> String {
    if let Some(f) = &st.find {
        return format!("find:{}:{}", f.asked, f.songs.len());
    }
    format!("{}:{}", st.track.as_ref().map(song).unwrap_or_default(), st.words().map_or(0, |w| w.len()))
}

/// The rows of a line and where it stands in the list.
#[derive(Clone)]
struct Verse {
    rows: Vec<String>,
    at: Rect,
}
/// What they were laid out for, the width and the height, and the lines.
type Laid = (String, f32, f32, Rc<Vec<Verse>>);
thread_local! {
    /// Breaking lines takes measuring, and the stage is painted many times a second.
    static SET: RefCell<Option<Laid>> = const { RefCell::new(None) };
}
fn verses(sh: &Shared, st: &State, w: f32, h: f32) -> Rc<Vec<Verse>> {
    let key = format!("{}:{}", list(st), st.cfg.look.font);
    SET.with(|c| {
        if let Some(x) = c.borrow().as_ref().filter(|x| x.0 == key && x.1 == w && x.2 == h) {
            return x.3.clone();
        }
        let mut y = above(h);
        let made: Vec<Verse> = st
            .words()
            .unwrap_or_default()
            .iter()
            .map(|l| {
                let text = if l.text.trim().is_empty() { "\u{266a}" } else { l.text.trim() };
                let rows = lyrics::rows(text, w - 24.0, |s| sh.measure(s, LETTERS, 600, None).0);
                let tall = rows.len() as f32 * ROW;
                let v = Verse { at: rect(0.0, y, w, tall), rows };
                y += tall + GAP;
                v
            })
            .collect();
        let made = Rc::new(made);
        *c.borrow_mut() = Some((key, w, h, made.clone()));
        made
    })
}
/// The first line can stand where every other one does while it is sung.
fn above(h: f32) -> f32 {
    (h * 0.34).round()
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    // Never without: the words are white, and the glass under them may be light.
    ui.out.aura = Some(st.track.as_ref().and(st.aura.clone()).unwrap_or_else(|| NIGHT.with(Rc::clone)));
    let area = ui.p.area();
    let mut a = area.inset(PAD, PAD);
    if st.wordless() && st.find.is_none() {
        a.cut_top(HEAD);
        song_side(ui, a, COVER.min(a.h - UNDER + SHIFT).max(96.0), UNDER - SHIFT);
        return corner(ui, area);
    }
    let cover = COVER.min(a.h - UNDER).max(96.0);
    let left = a.cut_left(COVER.min(a.w * 0.4));
    song_side(ui, left, cover, UNDER);
    a.cut_left(44.0);
    corner(ui, area);

    if let Some(f) = &st.find {
        return find(ui, f, rect(a.x, 62.0, a.w, area.h - 62.0));
    }
    // Up to the edges of the glass, where the words fade.
    let words = rect(a.x - 12.0, 56.0, a.w + 12.0, area.h - 56.0 - 12.0);
    match st.words() {
        Some(_) => {
            let end = verses(ui.p.shared(), st, words.w, words.h).last().map_or(0.0, |v| v.at.bottom());
            ui.out.body = Some((words, end + words.h * 0.55));
        }
        None => {
            let why = match &st.track {
                None => tr("Nothing is playing"),
                Some(_) if st.lyrics_asked => tr("Looking for the words…"),
                Some(_) => tr("No words for this song yet"),
            };
            ui.center(why, rect(words.x, area.cy() - 20.0, words.w, 40.0), 19.0, 600, c.dim);
        }
    }
}

fn corner(ui: &mut Ui, area: Rect) {
    let top = rect(area.right() - 20.0 - 68.0, 18.0, 68.0, 30.0);
    let (glyph, label) = if ui.st.find.is_some() { (g::MIC, tr("Back to the song")) } else { (g::SEARCH, tr("Find music")) };
    if ui.st.find.is_none() || ui.st.track.is_some() {
        ui.icon_button(rect(top.x - 38.0, top.y, 30.0, 30.0), glyph, label, Act::FindSong).tip = Some(label.into());
    }
    ui.icon_button(rect(top.x, top.y, 30.0, 30.0), g::HOME, tr("Home panel"), Act::Open(What::Home));
    ui.icon_button(rect(top.right() - 30.0, top.y, 30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
}

const SONG: f32 = 58.0;

/// The field and, under it, what was found.
fn find(ui: &mut Ui, f: &Find, mut a: Rect) {
    let c = ui.c;
    ui.field(a.cut_top(42.0), Field::Song, tr("A song or an artist"), Some(g::SEARCH), 15.0);
    let own = ui.st.spotify.name.is_some();
    let says = match (f.chosen, f.trouble, ui.st.spotify_plays()) {
        (Some(_), ..) => tr("Spotify is getting it…"),
        (_, Some(e), _) => trouble(e),
        (.., true) => tr("Plays in Spotify"),
        (.., false) => tr("Opens in YouTube Music"),
    };
    let mut row = a.cut_top(38.0).inset(14.0, 0.0);
    if !own {
        let label = tr("Connect Spotify to play at once");
        let w = ui.p.measure(label, 12.0, 600) + 24.0;
        let r = row.cut_right(w).center(w, 26.0);
        ui.p.fill(r, 13.0, c.track);
        ui.center(label, r, 12.0, 600, c.text);
        ui.spot(r, label, 13.0, Act::Open(What::Settings(Page::Music)));
    }
    ui.text(says, row, 12.0, 400, if f.trouble.is_some() && f.chosen.is_none() { c.text } else { c.dim });
    if !f.songs.is_empty() {
        ui.out.body = Some((rect(a.x, a.y, a.w, a.h - 14.0), f.songs.len() as f32 * SONG));
        return;
    }
    let (title, sub) = if f.looking {
        (tr("Looking…"), "")
    } else if f.silent {
        (tr("No answer"), tr("Is there a network?"))
    } else if !f.asked.is_empty() {
        (tr("Nothing found"), f.asked.as_str())
    } else {
        return;
    };
    ui.empty(a, g::SEARCH, title, sub);
}
fn found(ui: &mut Ui, f: &Find) {
    let (c, w) = (ui.c, ui.p.area().w);
    for (i, s) in f.songs.iter().enumerate() {
        let row = rect(0.0, i as f32 * SONG, w, SONG);
        if i == f.at {
            ui.out.ring = Some((row.inset(0.0, 2.0), 14.0));
        }
        if ui.p.sees(row) {
            let mut r = row.inset(10.0, 0.0);
            let pic = r.cut_left(42.0).center(42.0, 42.0);
            match Some(&s.cover).filter(|u| !u.is_empty()).and_then(|u| ui.st.icon(&format!("{}{u}", crate::icons::COVER))) {
                Some(b) => ui.p.image(&b, pic, 9.0, 1.0),
                None => {
                    ui.p.fill(pic, 9.0, c.track);
                    ui.p.icon(g::MIC, pic, 15.0, c.dim);
                }
            }
            r.cut_left(12.0);
            let end = r.cut_right(48.0);
            if f.chosen == Some(i) {
                ui.p.icon(g::MORE, end, 16.0, c.text);
            } else if s.secs > 0.0 {
                ui.right(&countdown(s.secs as i64), end, 12.0, 400, c.dim);
            }
            r.cut_right(8.0);
            ui.text(&s.title, rect(r.x, r.cy() - 19.0, r.w, 20.0), 14.0, 600, c.text);
            ui.text(&s.artist, rect(r.x, r.cy() + 1.0, r.w, 17.0), 12.5, 400, c.dim);
        }
        ui.spot(row.inset(0.0, 2.0), &format!("{} – {}", s.title, s.artist), 14.0, Act::PlaySong(i));
    }
}

/// How loud the player is, apart from everything else.
fn volume(ui: &mut Ui, mut row: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(s) = st.player() else { return };
    let v = if s.muted { 0.0 } else { s.volume.clamp(0.0, 1.0) };
    let name = st.app_name(&s.exe);
    let key = row.cut_left(30.0).center(28.0, 28.0);
    ui.icon_button(key, if v > 0.0 { g::SPEAKER } else { g::MUTE }, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), Act::MuteApp(s.exe.clone(), !s.muted));
    row.cut_left(8.0);
    ui.right(&percent(v), row.cut_right(42.0), 11.5, 400, c.dim);
    let line = row.center(row.w, 18.0);
    let bar = rect(line.x, line.cy() - 2.5, line.w, 5.0);
    ui.p.fill(bar, 2.5, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(5.0), 5.0), 2.5, c.text);
    ui.p.circle(bar.x + 6.0 + (bar.w - 12.0) * v, bar.cy(), 6.0, c.text);
    let spot = ui.spot(line, &tr("Volume of {}").replace("{}", &name), 0.0, Act::Slide(Slide::App(s.exe.clone())));
    (spot.role, spot.glow, spot.value) = (Role::Slider, None, v);
    spot.detail = percent(v);
}

fn song_side(ui: &mut Ui, mut a: Rect, cover: f32, under: f32) {
    let (st, c) = (ui.st, ui.c);
    // On a tall enough screen there is nothing left over.
    let spare = a.h - cover - under;
    a.cut_top((spare / 2.0).max(0.0));
    let pic = a.cut_top(cover);
    let pic = rect(if st.wordless() && st.find.is_none() { pic.cx() - cover / 2.0 } else { pic.x }, pic.y, cover, cover);
    for (g, dark) in [(10.0, 0.05), (6.0, 0.07), (3.0, 0.1)] {
        ui.p.fill(rect(pic.x - g, pic.y - g + 6.0, pic.w + 2.0 * g, pic.h + 2.0 * g), 18.0 + g, Color::BLACK.alpha(dark));
    }
    match (&st.cover, &st.track) {
        (Some(k), _) => ui.p.image(&k.1, pic, 18.0, 1.0),
        (None, t) => {
            ui.p.fill(pic, 18.0, c.track);
            if let Some(t) = t {
                ui.picture(&IconRef::App(t.app.clone()), pic.center(72.0, 72.0));
            }
        }
    }
    a.cut_top(18.0);
    let Some(t) = &st.track else {
        return ui.center(tr("Nothing is playing"), a.cut_top(44.0), 16.0, 600, c.dim);
    };
    let mut names = a.cut_top(44.0);
    if t.playing {
        ui.out.wave = Some((names.cut_right(28.0).center(26.0, 20.0), c.text));
        names.cut_right(8.0);
    }
    ui.text(&t.title, rect(names.x, names.y, names.w, 25.0), 18.0, 600, c.text);
    ui.text(if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist }, rect(names.x, names.y + 25.0, names.w, 19.0), 13.5, 400, c.dim);
    a.cut_top(12.0);

    let line = a.cut_top(14.0);
    let mut times = a.cut_top(16.0);
    if t.duration > 0.0 {
        let v = (t.now() / t.duration).clamp(0.0, 1.0) as f32;
        let bar = rect(line.x, line.cy() - 2.5, line.w, 5.0);
        ui.p.fill(bar, 2.5, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(5.0), 5.0), 2.5, c.text);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 6.0, c.text);
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            (s.role, s.glow, s.value) = (Role::Slider, None, v);
            s.detail = percent(v);
        }
        ui.text(&countdown(t.now() as i64), times.cut_left(64.0), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), times.cut_right(64.0), 11.5, 400, c.dim);
    }
    a.cut_top(8.0);
    super::home::transport_keys(ui, a.cut_top(36.0), t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));

    a.cut_top(10.0);
    volume(ui, a.cut_top(28.0));

    if st.words().is_none() || st.wordless() {
        return;
    }
    a.cut_top(16.0);
    let mut row = a.cut_top(30.0);
    let by = st.shifts.get(&song(t));
    for (left, sign, label, act) in [(true, "\u{2212}", tr("Words later"), -NUDGE), (false, "+", tr("Words earlier"), NUDGE)] {
        let r = if left { row.cut_left(34.0) } else { row.cut_right(34.0) }.center(30.0, 30.0);
        ui.p.fill(r, 15.0, c.track);
        ui.center(sign, r, 16.0, 600, c.text);
        ui.spot(r, label, 15.0, Act::LyricShift(Some(act))).tip = Some(label.into());
    }
    let secs = format!("{}", by.abs() as f32 / 1000.0);
    let secs = if smooth_core::i18n::tag().starts_with("vi") { secs.replace('.', ",") } else { secs };
    let label = match by {
        0 => tr("Words on time").to_string(),
        1.. => tr("Words {} s earlier").replace("{}", &secs),
        _ => tr("Words {} s later").replace("{}", &secs),
    };
    ui.center(&label, row, 12.5, 400, c.dim);
    if by != 0 {
        ui.spot(row.inset(4.0, 2.0), tr("Back to how they were"), 13.0, Act::LyricShift(None)).tip = Some(tr("Back to how they were").into());
    }
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    if let Some(f) = &st.find {
        return found(ui, f);
    }
    let (Some(t), Some(lines), Some((_, h))) = (&st.track, st.words(), window(ui)) else { return };
    let w = ui.p.area().w;
    let set = verses(ui.p.shared(), st, w, h);
    let time = st.song_time(t);
    let now = lyrics::at(lines, time);
    // A line lights up and goes out within a moment.
    let ease = now.map_or(1.0, |(i, _)| {
        let x = ((time - lines[i].at) / 0.3).clamp(0.0, 1.0) as f32;
        if st.look.animations {
            x * x * (3.0 - 2.0 * x)
        } else {
            1.0
        }
    });
    for (i, v) in set.iter().enumerate() {
        let (dim, lit) = match now {
            Some((n, passed)) if n == i => (REST + 0.14 * ease, Some(passed)),
            Some((n, _)) if n == i + 1 => (1.0 + (REST - 1.0) * ease, None),
            _ => (REST, None),
        };
        paint(ui, v, dim, lit);
        if t.can_seek {
            // A hair later, or a rounded answer from the player lands in the line before.
            let to = (lines[i].at + time_back(st, t) + 0.05).max(0.0);
            ui.spot(v.at.inset(0.0, -GAP / 2.0 + 3.0), &v.rows.join(" "), 14.0, Act::Media(Cmd::Seek(to)));
        }
    }
    let n = now.map_or(0, |n| n.0);
    if let Some(v) = set.get(n) {
        ui.out.follow = Some((v.at.y - above(h)).max(0.0));
        let from = set[n.saturating_sub(1)].at.y;
        ui.out.live = Some(rect(0.0, from, w, v.at.bottom() - from));
    }
}
/// From the time of the words to that of the song.
fn time_back(st: &State, t: &smooth_platform::media::Track) -> f64 {
    -(st.shifts.get(&song(t)) as f64) / 1000.0
}
/// The part of the list that can be seen, as `draw` has laid it out.
fn window(ui: &Ui) -> Option<(f32, f32)> {
    let (_, h) = size(ui.st, ui.ctx);
    Some((ui.p.area().w, h - 56.0 - 12.0))
}

fn paint(ui: &Ui, v: &Verse, dim: f32, lit: Option<f32>) {
    if !ui.p.sees(v.at) {
        return;
    }
    let widths: Vec<f32> = v.rows.iter().map(|s| if lit.is_some() { ui.p.measure(s, LETTERS, 600) } else { 0.0 }).collect();
    let mut sung = lit.unwrap_or(0.0) * widths.iter().sum::<f32>();
    for (i, s) in v.rows.iter().enumerate() {
        let r = rect(v.at.x + 12.0, v.at.y + i as f32 * ROW, v.at.w - 14.0, ROW);
        ui.text(s, r, LETTERS, 600, Color::WHITE.alpha(dim));
        if sung > 0.0 {
            let part = sung.min(widths[i]);
            ui.sung(s, r, part, LETTERS);
            sung -= widths[i];
        }
    }
}
