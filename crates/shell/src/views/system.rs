//! The pill while the system has something to say.
use super::bar::Flow;
use crate::state::{Act, DriveStage, IconRef, Said, State};
use crate::ui::{bytes, g, Kind};
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_platform::drives::{Drive, Gone};

const WIDEST: f32 = 280.0;

pub fn drive_name(d: &Drive) -> String {
    format!("{} ({}:)", if d.label.is_empty() { tr("USB drive") } else { &d.label }, d.letter)
}
/// What it says: the first line and the second.
pub fn words(st: &State, s: &Said) -> (String, String) {
    let of = |s: &'static str, app: &str| tr(s).replace("{}", &st.program(app));
    match s {
        Said::Mic(app) => {
            let state = if st.mic.off { tr("Microphone is off") } else { tr("Microphone is on") };
            match app {
                Some(a) if st.in_use.microphone.contains(a) => (of("{} is listening", a), if st.mic.off { tr("It hears nothing").into() } else { state.into() }),
                _ => (state.into(), if st.mic.off { tr("For every app").into() } else { String::new() }),
            }
        }
        Said::Camera(a) => (of("{} is using the camera", a), String::new()),
        Said::Drive(d, stage) => (
            drive_name(d),
            match stage {
                DriveStage::Here => tr("{} free").replace("{}", &bytes(d.free)),
                DriveStage::Going => tr("Ejecting…").into(),
                DriveStage::Safe => tr("You can unplug it now").into(),
                DriveStage::Kept(Gone::Busy) => tr("Still in use. Close what is open on it").into(),
                DriveStage::Kept(_) => tr("Windows did not allow it").into(),
            },
        ),
        Said::Stuck { app, sure: false, .. } => (of("{} is not responding", app), tr("It may come back by itself").into()),
        Said::Stuck { app, .. } => (of("End {}?", app), tr("What is not saved is lost").into()),
    }
}
/// What a click beside the buttons does.
pub fn main_act(s: &Said) -> Act {
    match s {
        Said::Mic(_) => Act::Url("ms-settings:privacy-microphone".into()),
        Said::Camera(_) => Act::Url("ms-settings:privacy-webcam".into()),
        Said::Drive(d, DriveStage::Here | DriveStage::Kept(_)) => Act::OpenDrive(d.letter),
        Said::Drive(..) => Act::WordDone,
        Said::Stuck { win, .. } => Act::Window(*win),
    }
}
fn buttons(st: &State, s: &Said) -> Vec<(&'static str, Kind, Act)> {
    match s {
        Said::Mic(_) if !st.mic.there => vec![],
        Said::Mic(_) if st.mic.off => vec![(tr("Turn on"), Kind::Normal, Act::MicOff(false))],
        Said::Mic(_) => vec![(tr("Turn off"), Kind::Primary, Act::MicOff(true))],
        Said::Camera(_) => vec![(tr("Permissions"), Kind::Normal, main_act(s))],
        Said::Drive(d, DriveStage::Here) => {
            let mut v = vec![(tr("Open"), Kind::Primary, Act::OpenDrive(d.letter))];
            if d.ejects {
                v.push((tr("Eject"), Kind::Normal, Act::Eject(d.letter)));
            }
            v
        }
        Said::Drive(d, DriveStage::Kept(_)) => vec![(tr("Try again"), Kind::Normal, Act::Eject(d.letter))],
        Said::Drive(..) => vec![],
        Said::Stuck { sure: false, .. } => vec![(tr("Wait"), Kind::Primary, Act::WordDone), (tr("End it"), Kind::Normal, Act::EndStuck)],
        // The other way round, so that a double click does not end anything.
        Said::Stuck { .. } => vec![(tr("End it"), Kind::Normal, Act::EndStuck), (tr("Wait"), Kind::Primary, Act::WordDone)],
    }
}

pub(super) fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    let Some(s) = st.word.as_ref().map(|w| &w.said) else { return };
    f.gap(10.0);
    f.add(30.0, |ui, r| {
        let r = r.center(30.0, 30.0);
        let (glyph, col) = match s {
            Said::Stuck { app, .. } => return ui.picture(&IconRef::App(app.clone()), r.center(28.0, 28.0)),
            Said::Mic(_) if st.mic.off => (g::MIC_OFF, c.bad),
            Said::Mic(_) => (g::MIC, c.warn),
            Said::Camera(_) => (g::CAMERA, c.good),
            Said::Drive(_, DriveStage::Safe) => (g::CHECK, c.good),
            Said::Drive(_, DriveStage::Kept(_)) => (g::USB, c.warn),
            Said::Drive(..) => (g::USB, c.accent),
        };
        ui.p.circle(r.cx(), r.cy(), 15.0, col.alpha(0.2));
        ui.p.icon(glyph, r, 15.0, col);
    });
    f.gap(10.0);
    let (title, sub) = words(st, s);
    let w = f.sh.measure(&title, 13.0, 600, None).0.max(f.sh.measure(&sub, 11.5, 400, None).0).ceil() + 2.0;
    f.add(w.min(WIDEST), |ui, r| {
        if sub.is_empty() {
            return ui.text(&title, r, 13.0, 600, c.text);
        }
        ui.text(&title, rect(r.x, r.cy() - 17.0, r.w, 18.0), 13.0, 600, c.text);
        ui.text(&sub, rect(r.x, r.cy(), r.w, 16.0), 11.5, 400, c.dim);
    });
    f.gap(12.0);
    let h = (f.h - 12.0).min(30.0);
    let all = buttons(st, s);
    let bare = all.is_empty();
    for (label, kind, act) in all {
        let w = f.sh.measure(label, 13.0, 600, None).0.ceil() + 26.0;
        f.add(w, |ui, r| {
            ui.button(r.center(w, h), None, label, kind, act);
        });
        f.gap(6.0);
    }
    f.gap(if bare { 6.0 } else { 3.0 });
}
