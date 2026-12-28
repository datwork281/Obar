//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, fit_labels, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
/// Between the pill and what has come out of it.
const DROP_GAP: f32 = 6.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    // What has come out of the pill goes back into it when the pill opens.
    let guests: Vec<Item<Island>> =
        [Island::Files, Island::Drop].into_iter().filter(|_| grown.is_none_or(|g| g.0 != Island::Pill)).map(|kind| Item { kind, w: bar::size(st, sh, *ctx, kind).0 }).filter(|i| i.w > 0.0).collect();
    let mut items: Vec<_> = order.iter().filter(|i| !i.guest()).map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Lyrics) || i.w > 0.0);
    // At the top the pill is alone and the row is laid out without it.
    let pill_top = st.cfg.bar.pill_top();
    if !pill_top {
        for g in &guests {
            let at = items.iter().position(|i| i.kind == Island::Pill).unwrap_or(0);
            items.insert(if g.kind == Island::Files { at } else { at + 1 }, *g);
        }
    }
    let lone = if pill_top { items.iter().position(|i| i.kind == Island::Pill).map(|at| items.remove(at)) } else { None };
    // Lyrics keep to the left corner. Background programs, the clock and the desktop button keep to the right one, in this order.
    let mut take = |k: Island| items.iter().position(|i| i.kind == k).map(|at| items.remove(at));
    let mut left: Vec<Item<Island>> = [Island::Settings, Island::Desktops, Island::Lyrics].into_iter().filter_map(&mut take).collect();
    let mut right: Vec<Item<Island>> = [Island::Tray, Island::Status, Island::ShowDesktop].into_iter().filter_map(&mut take).collect();
    let width = |v: &[Item<Island>]| v.iter().map(|i| i.w + GAP).sum::<f32>();
    // The apps take what the others leave. The row stays in the middle, so both sides need as much as the wider one.
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len();
    let slot = bar::app_slot(st);
    let extras = bar::app_extras_width(st);
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (l, r) = (width(&left), width(&right));
        let (least, centred, between) = (10.0 + slot + extras, ctx.w - MARGIN * 2.0 - others - 2.0 * l.max(r), ctx.w - MARGIN * 2.0 - others - l - r);
        // Rather off the middle than short of apps.
        let room = if centred >= least + slot * 3.0 { centred } else { between };
        if st.cfg.bar.titles {
            let counts: Vec<usize> = tasks.iter().map(|t| t.windows.len()).collect();
            (ctx.apps, ctx.label) = fit_labels(&counts, slot, room - least);
        } else {
            (ctx.apps, ctx.label) = (fit_apps(n, slot, least, room), 0.0);
        }
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        if let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) {
            items.retain(|i| i.kind != out);
        } else if left.iter().any(|i| i.kind == Island::Lyrics) {
            left.retain(|i| i.kind != Island::Lyrics);
        } else if left.iter().any(|i| i.kind == Island::Desktops) {
            left.retain(|i| i.kind != Island::Desktops);
        } else {
            break;
        }
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    if let Some((i, s)) = grown {
        for item in right.iter_mut().chain(left.iter_mut()).filter(|x| x.kind == i) {
            item.w = s.0;
        }
    }
    let mut x = ctx.w - MARGIN + GAP;
    let mut corner: Vec<Placed<Island>> = right
        .iter()
        .rev()
        .map(|i| {
            x = (x - i.w - GAP).floor();
            Placed { kind: i.kind, x: x.max(MARGIN), w: i.w }
        })
        .collect();
    corner.reverse();
    let mut at = MARGIN;
    let start: Vec<Placed<Island>> = left
        .iter()
        .map(|i| {
            let p = Placed { kind: i.kind, x: at, w: i.w };
            at = (at + i.w + GAP).ceil();
            p
        })
        .collect();
    let lo = start.last().map_or(MARGIN, |p| p.x + p.w + GAP);
    let hi = corner.first().map_or(ctx.w - MARGIN, |p| p.x - GAP);
    let mut placed = row(&items, ctx.w, GAP);
    // Slide the row off the middle when a corner needs the room.
    if let (Some(a), Some(b)) = (placed.first().map(|p| p.x), placed.last().map(|p| p.x + p.w)) {
        let dx = if b > hi {
            (hi - b).max(lo - a)
        } else if a < lo {
            (lo - a).min(hi - b)
        } else {
            0.0
        };
        placed.iter_mut().for_each(|p| p.x = (p.x + dx).round());
    }
    let mut sides: Vec<Placed<Island>> = start.into_iter().chain(corner).collect();
    if let Some((i, s)) = grown.filter(|g| !(pill_top && g.0 == Island::Pill)) {
        if let Some(panel) = sides.iter().find(|p| p.kind == i).copied() {
            // A panel in a corner covers what is under it.
            let clear = |p: &Placed<Island>| p.kind == i || p.x + p.w + GAP <= panel.x || p.x >= panel.x + panel.w + GAP;
            placed.retain(clear);
            sides.retain(clear);
        } else {
            // A panel stays over its island, and one from the side opens away from the pill.
            let at = order.iter().position(|o| *o == i).unwrap_or(mid);
            let hold = match at.cmp(&mid) {
                Ordering::Less => 1.0,
                Ordering::Equal => 0.5,
                Ordering::Greater => 0.0,
            };
            placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
            if let Some(panel) = placed.iter().find(|p| p.kind == i).copied() {
                sides.retain(|p| p.x + p.w + GAP <= panel.x || p.x >= panel.x + panel.w + GAP);
            }
        }
    }
    placed.extend(sides);
    if let Some(p) = lone {
        let w = grown.filter(|g| g.0 == Island::Pill).map_or(p.w, |g| g.1 .0);
        let x = ((ctx.w - w) / 2.0).floor();
        placed.push(Placed { kind: Island::Pill, x, w });
        // The pill keeps the middle, and the drops hang on both sides of it.
        placed.extend(guests.iter().map(|g| Placed { kind: g.kind, x: if g.kind == Island::Files { x - DROP_GAP - g.w } else { x + w + DROP_GAP }, w: g.w }));
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind.of_pill() { bar::pill_rest(st) } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind.of_pill() || p.kind == Island::Apps => bar::size(st, sh, *ctx, p.kind).1,
            _ => rest,
        };
        // Panels grow away from the edge.
        let y = if pill_top && p.kind.of_pill() {
            MARGIN
        } else if bottom {
            line + rest / 2.0 - h
        } else {
            line - rest / 2.0
        };
        (p.kind, rect(p.x, y, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Away from the edge: up from the bar, down from a pill at the top.
fn opens_up(st: &State, from: Rect) -> bool {
    st.cfg.bar.edge == Edge::Bottom && !(st.cfg.bar.pill_top() && from.cy() < STRIP)
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.magnifies() { 16.0 } else { 10.0 };
    let inset = MARGIN + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if opens_up(st, from) { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if opens_up(st, from) { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { label: 0.0, apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn drops_hang_on_the_pill_and_go_back_into_it() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        for top in [true, false] {
            st.cfg.bar.island_top = top;
            (st.timer, st.track) = (None, None);
            st.pile.clear();
            let before = islands(&st, &sh, &mut ctx, None);
            assert!(!before.iter().any(|i| i.0.guest()));
            st.pile = vec!["a".into(), "b".into()];
            st.timer = Some(crate::state::Timer { total: 60, ends: std::time::Instant::now() + std::time::Duration::from_secs(30), paused: None, focus: false });
            // A timer alone is on the pill itself.
            assert_eq!(islands(&st, &sh, &mut ctx, None).iter().filter(|i| i.0.guest()).count(), 1);
            st.track = Some(smooth_platform::media::Track {
                app: "Spotify".into(),
                title: "a".into(),
                artist: "b".into(),
                cover: None,
                playing: true,
                position: 0.0,
                duration: 100.0,
                at: std::time::Instant::now(),
                can_next: true,
                can_prev: true,
                can_seek: true,
                sources: 1,
            });
            let v = islands(&st, &sh, &mut ctx, None);
            let at = |i| v.iter().find(|x| x.0 == i).unwrap().1;
            let (files, pill, drop) = (at(Island::Files), at(Island::Pill), at(Island::Drop));
            assert!(files.right() < pill.x && pill.right() < drop.x, "{top}");
            assert!((files.y, files.h) == (pill.y, pill.h) && (drop.y, drop.h) == (pill.y, pill.h));
            for (i, a) in &v {
                assert!(a.x >= 0.0 && a.right() <= ctx.w);
                assert!(v.iter().all(|(j, b)| i == j || a.right() <= b.x || b.right() <= a.x || (a.cy() - b.cy()).abs() > 100.0), "{i:?}");
            }
            assert!(!islands(&st, &sh, &mut ctx, Some((Island::Pill, (456.0, 700.0)))).iter().any(|i| i.0.guest()));
            st.cfg.island.split = false;
            assert!(!islands(&st, &sh, &mut ctx, None).iter().any(|i| i.0 == Island::Drop));
            st.cfg.island.split = true;
        }
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            st.cfg.bar.island_top = false;
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_corners_keep_their_islands() {
        let sh = shared();
        let (mut ctx, st) = screen(1920.0, 1080.0);
        let v = islands(&st, &sh, &mut ctx, None);
        let of = |i: Island| v.iter().find(|x| x.0 == i).map(|x| x.1).unwrap();
        assert_eq!(of(Island::Settings).x, MARGIN);
        let desktop = of(Island::ShowDesktop);
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&desktop.right()));
        assert!(of(Island::Status).right() < desktop.x);
        // The pill is by itself at the top, in the middle.
        let pill = of(Island::Pill);
        assert!(pill.y == MARGIN && (pill.cx() - ctx.w / 2.0).abs() <= 1.0);
        assert!(v.iter().filter(|i| i.0 != Island::Pill).all(|i| i.1.y > ctx.h / 2.0));
        // With a panel open it grows in its place.
        let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (500.0, 600.0))));
        let pill = v.iter().find(|x| x.0 == Island::Pill).unwrap().1;
        assert_eq!((pill.w, pill.h, pill.y), (500.0, 600.0, MARGIN));
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for apart in [true, false] {
            st.cfg.bar.island_top = apart;
            for w in [1920.0, 1366.0, 1080.0, 800.0] {
                let mut ctx = screen(w, 900.0).0;
                let v = islands(&st, &sh, &mut ctx, None);
                for must in [Island::Pill, Island::Status, Island::Apps] {
                    assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
                }
                // None of them lies over another.
                for (n, (i, a)) in v.iter().enumerate() {
                    assert!(a.x >= MARGIN - 1.0 && a.right() <= w - MARGIN + 1.0, "{i:?} {a:?} on {w}");
                    for (j, b) in &v[n + 1..] {
                        let clear = a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                        assert!(clear, "{i:?} {a:?} over {j:?} {b:?} on {w}, apart: {apart}");
                    }
                }
            }
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
