//! What was deleted stays at hand for a moment, and only then is gone for good.
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::Part;
use smooth_platform::notify;

/// How long there is to think again, in milliseconds.
const LASTS: u64 = 6000;

impl App {
    /// Put something aside. Without a panel nobody would see the way back, so then it goes at once.
    fn aside_with(&mut self, put: impl FnOnce(&mut State, &mut Undo)) {
        let mut u = self.st.undo.take().unwrap_or_default();
        put(&mut self.st, &mut u);
        if u.count() == 0 && u.cfg.is_none() {
            return;
        }
        self.st.undo = Some(u);
        if self.panel().is_some() {
            self.later(Tick::Undo, LASTS);
        } else {
            self.forget_undo();
        }
        self.dirty |= topic::VIEW;
    }
    pub fn delete_todo(&mut self, i: usize) {
        self.aside_with(|st, u| _ = u.todos.take(&mut st.todos, i));
        self.st.selected_todo = None;
        self.todos_changed();
    }
    /// One of the copied things, or all that are not pinned.
    pub fn delete_copied(&mut self, id: Option<u64>) {
        self.aside_with(|st, u| {
            u.stash.extend(match id {
                Some(id) => st.stash.remove(id),
                None => st.stash.clear(),
            })
        });
        self.copied_changed();
    }
    /// Some of the notifications. Windows is told once it is certain.
    pub fn delete_notes(&mut self, which: impl Fn(u32) -> bool) {
        self.aside_with(|st, u| {
            let (gone, keep) = std::mem::take(&mut st.notes).into_iter().partition(|n| which(n.id));
            st.notes = keep;
            u.notes.extend::<Vec<_>>(gone);
            let drawn: Vec<u32> = st.drawn.keys().copied().filter(|id| which(*id)).collect();
            st.reminders.iter().filter(|r| which(r.0.id)).cloned().for_each(|r| u.reminders.push(r));
            st.reminders.retain(|r| !which(r.0.id));
            u.drawn.extend(drawn.into_iter().filter_map(|id| Some((id, st.drawn.remove(&id)?))));
        });
        self.unline(&which);
        if self.st.selected_note.is_some_and(&which) {
            self.st.selected_note = None;
        }
        if self.st.toast.as_ref().is_some_and(|t| which(t.note.id)) {
            self.next_toast();
        }
        self.dirty |= topic::NOTES;
    }
    pub fn reset_page(&mut self, part: Part) {
        let was = Box::new(self.st.cfg.clone());
        self.set(|c| c.reset(part));
        self.aside_with(|_, u| _ = u.cfg.get_or_insert(was));
    }

    pub fn undo(&mut self) {
        let Some(mut u) = self.st.undo.take() else { return };
        self.cancel(Tick::Undo);
        if !u.todos.is_empty() {
            u.todos.put_back(&mut self.st.todos);
            self.todos_changed();
        }
        if !u.stash.is_empty() {
            self.st.stash.put_back(u.stash);
            self.copied_changed();
        }
        self.st.drawn.extend(u.drawn);
        self.st.reminders.extend(u.reminders);
        self.st.notes.extend(u.notes);
        self.st.notes.sort_by_key(|n| std::cmp::Reverse(n.at));
        if let Some(c) = u.cfg {
            self.set(|now| *now = *c);
        }
        self.dirty |= topic::VIEW | topic::NOTES | topic::LISTS;
    }
    /// Now it is certain.
    pub fn forget_undo(&mut self) {
        let Some(u) = self.st.undo.take() else { return };
        self.cancel(Tick::Undo);
        self.dirty |= topic::VIEW;
        if !u.stash.is_empty() {
            // A picture that was copied again meanwhile is still needed.
            let mut files = smooth_core::stash::images(&u.stash);
            let kept = smooth_core::stash::images(&self.st.stash.items);
            files.retain(|f| !kept.contains(f));
            self.forget_pictures(files);
        }
        for (id, d) in u.drawn {
            self.st.drawn.insert(id, d);
            self.forget_drawn(id);
        }
        for n in u.notes.iter().filter(|n| n.id != 0 && n.id < crate::app::REMIND_FROM) {
            self.to.notes(notify::Cmd::Remove(n.id));
        }
    }
}
