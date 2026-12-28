//! The virtual desktops, as Windows notes them.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desktops {
    /// The names their owner gave them; empty for the others.
    pub names: Vec<String>,
    /// The one that is seen.
    pub at: usize,
}
impl Desktops {
    /// How often to go to the next one, or back, to get to `to`.
    pub fn way(&self, to: usize) -> i32 {
        to.min(self.names.len().saturating_sub(1)) as i32 - self.at as i32
    }
}

/// `{8-4-4-4-12}`, as keys in the registry are called.
fn name(id: &[u8]) -> String {
    let h = |i: &[usize]| i.iter().map(|i| format!("{:02X}", id[*i])).collect::<String>();
    format!("{{{}-{}-{}-{}-{}}}", h(&[3, 2, 1, 0]), h(&[5, 4]), h(&[7, 6]), h(&[8, 9]), h(&[10, 11, 12, 13, 14, 15]))
}
/// `ids` are all of them, 16 bytes each, and `now` is one of them. `called` looks up a name.
pub fn read(ids: &[u8], now: &[u8], called: impl Fn(&str) -> Option<String>) -> Desktops {
    let all: Vec<&[u8]> = ids.as_chunks::<16>().0.iter().map(|i| &i[..]).collect();
    if all.is_empty() {
        // There never was more than one.
        return Desktops { names: vec![String::new()], at: 0 };
    }
    Desktops { names: all.iter().map(|i| called(&name(i)).unwrap_or_default()).collect(), at: all.iter().position(|i| *i == now).unwrap_or(0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktops_are_found_with_their_names() {
        let a: Vec<u8> = (0..16).collect();
        let b: Vec<u8> = (16..32).collect();
        let ids = [a.clone(), b.clone()].concat();
        let d = read(&ids, &b, |k| (k == "{03020100-0504-0706-0809-0A0B0C0D0E0F}").then(|| "Học".into()));
        assert_eq!(d, Desktops { names: vec!["Học".into(), String::new()], at: 1 });
        assert_eq!((d.way(0), d.way(1), d.way(9)), (-1, 0, 0));
        // Never used, or something odd.
        assert_eq!(read(&[], &[], |_| None).names.len(), 1);
        assert_eq!(read(&ids[..20], &b, |_| None), Desktops { names: vec![String::new()], at: 0 });
    }
}
