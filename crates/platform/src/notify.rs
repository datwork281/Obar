//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::jump::{badge, Badge};
use smooth_core::looks::Looks;
use smooth_core::toast::{actions, face, launch, lines, link, picture, Face, NoteAction, Reply};
use std::collections::{HashMap, HashSet};
use std::ffi::CStr;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
    /// Inline hero/attachment image path extracted from the toast XML, if any.
    pub picture: Option<String>,
    /// Action buttons declared in the toast XML.
    pub actions: Vec<NoteAction>,
    /// How to answer it from here, if its program can be told.
    pub reply: Option<Reply>,
    /// What to tell its program after a click, if it can be told.
    pub launch: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
    /// What store apps show on their icon, by app.
    Badges(HashMap<String, Badge>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
}

/// The list that Windows itself keeps.
fn database() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
type Stamp = (u64, SystemTime);
/// Changes whenever a notification comes or goes, and costs next to nothing to ask for. The time in the
/// folder lags behind, only an open file tells the real one.
fn stamp() -> Option<(Stamp, Option<Stamp>)> {
    let of = |p: PathBuf| {
        let m = File::open(p).ok()?.metadata().ok()?;
        Some((m.len(), m.modified().ok()?))
    };
    let db = database()?;
    // New entries go to a second file first, which is not always there.
    Some((of(db.clone())?, of(db.with_extension("db-wal"))))
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note], hears: &mut HashMap<String, bool>) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let db = Db::open(&database()?)?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        let (mut reply, mut launch) = (smooth_core::toast::reply(&xml), launch(&xml));
        // Asked again each time: a program may name somebody only once it runs.
        if (reply.is_some() || launch.is_some()) && hears.get(&sender) != Some(&true) && !*hears.entry(sender.clone()).insert_entry(crate::reply::activator(&sender).is_some()).get() {
            (reply, launch) = (None, None);
        }
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
            picture: picture(&xml),
            actions: actions(&xml),
            reply,
            launch,
        });
    }
    Some(out)
}
/// The numbers on the icons of store apps are in the same list. There is no official way to them.
fn badges() -> Option<HashMap<String, Badge>> {
    const ALL: &CStr = c"SELECT n.Payload, h.PrimaryId FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Type = 'badge' AND ?1 = 0 ORDER BY n.Id";
    let rows = Db::open(&database()?)?.rows(ALL, 0)?;
    let mut out = HashMap::new();
    for [xml, app] in rows.into_iter().filter_map(|r| <[String; 2]>::try_from(r).ok()) {
        // The last one counts, also when it says that there is nothing any more.
        match badge(&xml) {
            Some(b) => out.insert(app, b),
            None => out.remove(&app),
        };
    }
    Some(out)
}
/// Which notifications there are, by the same list.
fn listed() -> Option<Vec<u32>> {
    // 0: it does not run out. Otherwise the time in the units of a file.
    const ALL: &CStr = c"SELECT Id FROM Notification WHERE Type = 'toast' AND (ExpiryTime IS NULL OR ExpiryTime = 0 OR ExpiryTime > ?1)";
    let now = (crate::util::now() + 11_644_473_600) * 10_000_000;
    Some(Db::open(&database()?)?.rows(ALL, now)?.into_iter().filter_map(|r| r.first()?.parse().ok()).collect())
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
        picture: None,
        actions: vec![],
        reply: None,
        launch: None,
    })
}

/// Removing a notification through the listener does not always take: Windows keeps handing
/// the same ones back, so they would reappear. We remember the ids the user got rid of and leave them out
/// until Windows drops them for good. `present` are the ids it lists now.
fn still_gone(gone: &mut HashSet<u32>, present: &[u32]) {
    // Once Windows forgets one, so do we, so a later notification may reuse its id.
    gone.retain(|id| present.contains(id));
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // Which programs take answers.
        let mut hears = HashMap::new();
        // What there was at the last look, words or not.
        let (mut looked, mut late): (Vec<u32>, u32) = (vec![], 0);
        let mut seen: Option<HashSet<u32>> = None;
        // The ones the user removed or cleared, kept out until Windows stops listing them.
        let mut gone: HashSet<u32> = HashSet::new();
        // Still to be done, if the look right after it fails.
        let mut forced = false;
        let mut looks = Looks::default();
        let mut marks = HashMap::new();
        // How often Windows wrote to its list only because we asked. On some computers it does each time, and each time that
        // looked like news to us: that went on for as long as there was a notification.
        let mut loud = 0;
        loop {
            // The change event only works for packaged apps, so look every now and then. Every notification
            // there is costs several calls into another process, so ask first whether anything was written.
            match rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                    gone.insert(id);
                    forced = true;
                    looks.again();
                }
                Ok(Cmd::Look) => looks.again(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            // Before the look: what is written during it counts for the next one.
            if !looks.due(stamp()) {
                continue;
            }
            if let Some(b) = badges().filter(|b| *b != marks) {
                marks.clone_from(&b);
                post(Event::Badges(b));
            }
            if !allowed(l.GetAccessStatus()) {
                looks.again();
                continue;
            }
            let quiet = if loud >= 3 { listed() } else { None };
            let before = stamp();
            let list = match quiet {
                Some(_) => None,
                None => match l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) {
                    Ok(v) => Some(v),
                    Err(_) => {
                        looks.again();
                        continue;
                    }
                },
            };
            let ids: Vec<u32> = quiet.unwrap_or_else(|| list.iter().flatten().filter_map(|n| n.Id().ok()).collect());
            if list.is_some() && ids == looked && stamp() != before {
                loud += 1;
            }
            still_gone(&mut gone, &ids);
            if !forced && seen.is_some() && ids.len() == looked.len() && ids.iter().all(|i| looked.contains(i)) {
                continue;
            }
            let mut now = match read(&ids, &last, &mut hears) {
                Some(v) => v,
                None if late < 5 => {
                    late += 1;
                    looks.again();
                    continue;
                }
                // Neither way to the words works like this, so ask Windows again.
                None if list.is_none() => {
                    loud = 0;
                    looks.again();
                    continue;
                }
                None => list.into_iter().flatten().filter_map(|n| ask(&n).ok()).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            looked = if late == 0 {
                ids
            } else {
                looks.again();
                vec![]
            };
            forced = false;
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            // Leave out the ones the user got rid of, so a closed panel stays cleared.
            now.retain(|n| !gone.contains(&n.id));
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            seen = Some(ids);
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleared_notifications_stay_gone_until_windows_drops_them() {
        // The user removed all of 1, 2 and 3.
        let mut gone = HashSet::from([1, 2, 3]);
        // Windows keeps handing the same ones back: still left out, so the reopened panel is empty.
        still_gone(&mut gone, &[3, 2, 1]);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        // Windows finally drops 2: forgotten, the other two stay out.
        still_gone(&mut gone, &[1, 3]);
        assert_eq!(gone, HashSet::from([1, 3]));
        // A genuinely new notification is not held back.
        still_gone(&mut gone, &[1, 3, 4]);
        assert!(!gone.contains(&4));
        // Once they all leave, nothing is remembered and an id may be reused.
        still_gone(&mut gone, &[]);
        assert!(gone.is_empty());
    }

    #[test]
    fn one_removed_notification_does_not_come_back() {
        // The user dismissed 7 while 7 and 8 were listed.
        let mut gone = HashSet::from([7]);
        still_gone(&mut gone, &[7, 8]);
        assert!(gone.contains(&7), "held back while Windows still lists it");
        still_gone(&mut gone, &[8]);
        assert!(gone.is_empty(), "forgotten once Windows drops it");
    }
}
