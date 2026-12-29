//! The places of Vietnam as they are since July 2025: 34 provinces, and communes right below them. No service on the net
//! knows them all yet, so the list comes along. A name from before finds the place it has become part of; what is shown
//! is always the name of today. The list is read anew for each question, which takes a few milliseconds, so not for the interface.
use crate::feeds::Town;
use crate::search::folded;

const LIST: &str = include_str!("../res/places.txt");

struct Province {
    name: &'static str,
    at: (f64, f64),
    /// Old districts, each with its old province.
    districts: Vec<(&'static str, &'static str)>,
    communes: Vec<Commune>,
}
struct Commune {
    name: &'static str,
    at: (f64, f64),
    /// The communes it was made of.
    old: &'static str,
    districts: Vec<usize>,
    /// The old province whose city this was.
    city: &'static str,
}

fn read() -> Vec<Province> {
    let mut out: Vec<Province> = vec![];
    let point = |a: Option<&str>, b: Option<&str>| Some((a?.parse().ok()?, b?.parse().ok()?));
    for line in LIST.lines() {
        let mut f = line.split('\t');
        match (f.next(), f.next()) {
            (Some("P"), Some(name)) => {
                if let Some(at) = point(f.next(), f.next()) {
                    out.push(Province { name, at, districts: vec![], communes: vec![] });
                }
            }
            (Some("D"), Some(name)) => {
                if let Some(p) = out.last_mut() {
                    p.districts.push((name, f.next().unwrap_or("")));
                }
            }
            (Some("W"), Some(name)) => {
                if let (Some(at), Some(p)) = (point(f.next(), f.next()), out.last_mut()) {
                    let old = f.next().unwrap_or("");
                    let districts = f.next().unwrap_or("").split(';').filter_map(|n| n.parse().ok()).collect();
                    p.communes.push(Commune { name, at, old, districts, city: f.next().unwrap_or("") });
                }
            }
            _ => {}
        }
    }
    out
}

fn country() -> &'static str {
    if crate::i18n::language_code().starts_with("vi") {
        "Việt Nam"
    } else {
        "Vietnam"
    }
}
fn town(name: &str, region: Option<&str>, at: (f64, f64)) -> Town {
    Town { name: name.into(), region: region.map_or(country().into(), |r| format!("{r}, {}", country())), lat: at.0, lon: at.1 }
}

/// Without accents, commas and the word for what kind of place it is.
fn plain(s: &str) -> String {
    let s = folded(s).replace([',', '.', '-', '/'], " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = match s.as_str() {
        "sai gon" | "saigon" | "hcm" | "tphcm" | "tp hcm" | "ho chi minh city" => "ho chi minh",
        "hanoi" => "ha noi",
        "danang" => "da nang",
        "dalat" => "da lat",
        s => s,
    };
    ["thanh pho ", "tp ", "tinh ", "thi xa ", "thi tran ", "dac khu ", "quan ", "huyen ", "phuong ", "xa "]
        .iter()
        // `Quận 1` is all there is to that name.
        .find_map(|u| s.strip_prefix(u).filter(|r| !r.starts_with(|c: char| c.is_ascii_digit())))
        .unwrap_or(s)
        .to_string()
}
/// 0: the same, 1: it begins like that, 2: a later word does.
fn like(name: &str, q: &str) -> Option<u8> {
    let n = plain(name);
    match () {
        _ if n == q => Some(0),
        // `1` is not the beginning of `12`.
        _ if q.ends_with(|c: char| c.is_ascii_digit()) => None,
        _ if n.starts_with(q) => Some(1),
        _ if n.contains(&format!(" {q}")) => Some(2),
        _ => None,
    }
}
fn commune(p: &Province, c: &Commune, q: &str) -> Option<u8> {
    let now = like(c.name, q).map(|x| [2, 7, 10][x as usize]);
    let city = like(c.city, q).filter(|x| *x < 2 && !c.city.is_empty()).map(|x| [1, 5][x as usize]);
    let was = c.old.split(';').filter(|o| !o.is_empty()).filter_map(|o| like(o, q)).min().map(|x| [4, 9, 12][x as usize]);
    let district = c.districts.iter().filter_map(|d| like(p.districts.get(*d)?.0, q)).min().map(|x| [3, 8, 11][x as usize]);
    [now, city, was, district].into_iter().flatten().min()
}
/// Does the commune lie in what this says? A district or province, of today or from before.
fn within(p: &Province, c: &Commune, q: &str) -> bool {
    let near = |n: &str| like(n, q).is_some_and(|x| x < 2);
    near(p.name) || c.districts.iter().filter_map(|d| p.districts.get(*d)).any(|d| near(d.0) || near(d.1))
}

/// The best places for what somebody typed, with or without accents.
pub fn find(text: &str, most: usize) -> Vec<Town> {
    let q = plain(text);
    if q.is_empty() {
        return vec![];
    }
    let all = read();
    let mut hits: Vec<(u8, usize, Town)> = vec![];
    for p in &all {
        if let Some(x) = like(p.name, &q).filter(|x| *x < 2) {
            hits.push(([0, 6][x as usize], 0, town(p.name, None, p.at)));
        }
        for c in &p.communes {
            if let Some(x) = commune(p, c, &q) {
                hits.push((x, c.name.len(), town(c.name, Some(p.name), c.at)));
            }
        }
    }
    // `Phú Mỹ Hưng, Quận 7`: the place, and where it lies.
    if !hits.iter().any(|h| h.0 < 5) {
        let words: Vec<&str> = q.split(' ').collect();
        for (p, c) in all.iter().flat_map(|p| p.communes.iter().map(move |c| (p, c))) {
            let best = (1..words.len()).filter_map(|i| commune(p, c, &plain(&words[..i].join(" "))).filter(|x| *x < 10 && within(p, c, &plain(&words[i..].join(" "))))).min();
            if let Some(x) = best {
                hits.push((x, c.name.len(), town(c.name, Some(p.name), c.at)));
            }
        }
    }
    // Somebody who types the accents means them.
    let exact = text.trim().to_lowercase();
    hits.sort_by_key(|h| (h.0, h.2.name.to_lowercase() != exact, h.1));
    let mut out: Vec<Town> = vec![];
    for (_, _, t) in hits {
        if !out.iter().any(|o| o.name == t.name && o.region == t.region) {
            out.push(t);
        }
    }
    out.truncate(most);
    out
}

/// Kilometres, good enough within a country.
fn far(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (y, x) = ((a.0 - b.0) * 111.2, (a.1 - b.1) * 111.2 * a.0.to_radians().cos());
    y.hypot(x)
}
pub fn in_vietnam(region: &str) -> bool {
    let r = folded(region);
    r.ends_with("viet nam") || r.ends_with("vietnam")
}
/// A place chosen earlier under the name of today, or `None` if there is nothing to change. It stays where it is, so the
/// forecast does too. When the name says nothing to us only the province is put right.
pub fn renew(t: &Town) -> Option<Town> {
    if !in_vietnam(&t.region) {
        return None;
    }
    let at = (t.lat, t.lon);
    let all = read();
    let (d, near) = all.iter().flat_map(|p| p.communes.iter().map(move |c| (far(at, c.at), p))).min_by(|a, b| a.0.total_cmp(&b.0))?;
    if d > 40.0 {
        return None;
    }
    let same = find(&t.name, 40).into_iter().filter(|x| far(at, (x.lat, x.lon)) < 40.0).find(|x| plain(&x.name) == plain(&t.name));
    let hit = same.or_else(|| {
        // It has another name now: of the communes made from it the closest one.
        let q = plain(&t.name);
        let made = |p: &Province, c: &Commune| commune(p, c, &q).is_some_and(|x| x < 5);
        let c = all.iter().flat_map(|p| p.communes.iter().map(move |c| (p, c))).filter(|(p, c)| made(p, c)).map(|(p, c)| (far(at, c.at), p, c)).min_by(|a, b| a.0.total_cmp(&b.0));
        c.filter(|x| x.0 < 40.0).map(|(_, p, c)| town(c.name, Some(p.name), c.at))
    });
    let new = match hit {
        Some(h) => Town { lat: t.lat, lon: t.lon, ..h },
        None => Town { lat: t.lat, lon: t.lon, ..town(&t.name, Some(near.name), at) },
    };
    (new != *t).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(q: &str) -> Vec<String> {
        find(q, 6).into_iter().map(|t| format!("{} ({})", t.name, t.region.split(',').next().unwrap())).collect()
    }
    #[test]
    fn the_list_is_whole() {
        let all = read();
        assert_eq!((all.len(), all.iter().map(|p| p.communes.len()).sum::<usize>()), (34, 3321));
        for p in &all {
            assert!((8.0..23.5).contains(&p.at.0) && (102.0..110.0).contains(&p.at.1), "{}", p.name);
            assert!(p.communes.iter().all(|c| c.districts.iter().all(|d| *d < p.districts.len())), "{}", p.name);
        }
        assert_eq!(all.iter().flat_map(|p| &p.communes).filter(|c| !c.city.is_empty()).count(), 29);
    }
    #[test]
    fn todays_names() {
        assert_eq!(names("ha noi")[0], "Hà Nội (Vietnam)");
        assert_eq!(names("Hà Nội")[0], names("hanoi")[0]);
        assert_eq!(names("Ba Đình")[0], "Ba Đình (Hà Nội)");
        assert_eq!(names("tp hcm")[0], "Hồ Chí Minh (Vietnam)");
        assert!(names("zzzz").is_empty() && names("  ").is_empty() && names("xa").len() <= 6);
    }
    #[test]
    fn names_from_before_lead_to_todays() {
        assert_eq!(names("bình dương")[0], "Thủ Dầu Một (Hồ Chí Minh)");
        assert_eq!(names("Tỉnh Kiên Giang")[0], "Rạch Giá (An Giang)");
        assert!(names("gò vấp").iter().all(|n| n.ends_with("(Hồ Chí Minh)")));
        assert!(names("phuong 12, quan go vap").contains(&"An Hội Tây (Hồ Chí Minh)".into()));
        assert!(names("quan 1").iter().all(|n| n.ends_with("(Hồ Chí Minh)")) && !names("quan 1").is_empty());
        assert_eq!(names("hang bac")[0], "Hoàn Kiếm (Hà Nội)");
        assert_eq!(names("da lat")[0].split(" (").nth(1), Some("Lâm Đồng)"));
    }
    #[test]
    fn a_kept_place_gets_its_new_name_and_stays_where_it_is() {
        let kept = |name: &str, region: &str, lat, lon| Town { name: name.into(), region: region.into(), lat, lon };
        let t = renew(&kept("Thủ Dầu Một", "Bình Dương, Việt Nam", 10.98, 106.65)).unwrap();
        assert_eq!((t.name.as_str(), t.region.as_str(), t.lat, t.lon), ("Thủ Dầu Một", "Hồ Chí Minh, Vietnam", 10.98, 106.65));
        assert_eq!(renew(&t), None);
        let t = renew(&kept("Hanoi", "Hanoi, Vietnam", 21.0245, 105.8412)).unwrap();
        assert_eq!((t.name.as_str(), t.region.as_str()), ("Hà Nội", "Vietnam"));
        assert_eq!(renew(&t), None);
        // Nobody knows this name, but the province is sure.
        let t = renew(&kept("Xóm Lạ", "Kon Tum, Vietnam", 14.35, 108.0)).unwrap();
        assert_eq!((t.name.as_str(), t.region.as_str()), ("Xóm Lạ", "Quảng Ngãi, Vietnam"));
        assert_eq!(renew(&kept("Kraków", "Polska", 50.0, 20.0)), None);
    }
}
