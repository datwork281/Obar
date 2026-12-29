//! The night light. Windows has no way to switch it for other programs, only the entry it keeps the state in. What is
//! known about that entry is little, so anything that does not look exactly as expected is left alone.

const HEAD: [u8; 10] = [0x43, 0x42, 0x01, 0x00, 0x0a, 0x02, 0x01, 0x00, 0x2a, 0x06];
const INNER: [u8; 4] = [0x43, 0x42, 0x01, 0x00];
const ON: [u8; 2] = [0x10, 0x00];

/// Where the time ends and where the length of the inner part stands.
fn places(data: &[u8]) -> Option<(usize, usize)> {
    let end = HEAD.len() + data.strip_prefix(&HEAD)?.iter().take(10).position(|b| b & 0x80 == 0)? + 1;
    let rest = data.get(end..)?.strip_prefix(&[0x2a, 0x2b, 0x0e])?;
    let (len, inner) = rest.split_first()?;
    (inner.starts_with(&INNER) && inner.len() >= *len as usize).then_some((end, end + 3))
}
pub fn is_on(data: &[u8]) -> Option<bool> {
    let (_, len) = places(data)?;
    match data.get(len + 1 + INNER.len()..)? {
        [0x10, 0x00, 0xd0, ..] => Some(true),
        [0xd0, ..] => Some(false),
        _ => None,
    }
}
/// The entry that says so, written at `utc` seconds. Windows only believes one that is newer than the last.
pub fn switch(data: &[u8], on: bool, utc: i64) -> Option<Vec<u8>> {
    let was = is_on(data)?;
    let (end, len) = places(data)?;
    let mut out = HEAD.to_vec();
    let mut t = u64::try_from(utc).ok()?.max(read(&data[HEAD.len()..end]) + 1);
    while t >= 0x80 {
        out.push(t as u8 | 0x80);
        t >>= 7;
    }
    out.push(t as u8);
    out.extend(&data[end..len]);
    let state = len + 1 + INNER.len();
    out.push(match (was, on) {
        (false, true) => data[len].checked_add(2)?,
        (true, false) => data[len].checked_sub(2)?,
        _ => data[len],
    });
    out.extend(INNER);
    if on {
        out.extend(ON);
    }
    out.extend(&data[state + if was { ON.len() } else { 0 }..]);
    Some(out)
}
fn read(v: &[u8]) -> u64 {
    v.iter().rev().fold(0, |n, b| n << 7 | (b & 0x7f) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(s: &str) -> Vec<u8> {
        s.split(' ').map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }
    #[test]
    fn switches_and_leaves_the_rest_as_it_was() {
        let on = bytes("43 42 01 00 0A 02 01 00 2A 06 A3 DC 95 D9 06 2A 2B 0E 15 43 42 01 00 10 00 D0 0A 02 C6 14 D3 95 BF DE DB E2 E3 EE 01 00 00 00 00");
        assert_eq!(is_on(&on), Some(true));
        let off = switch(&on, false, 1_800_000_000).unwrap();
        assert_eq!((is_on(&off), off.len(), off[18]), (Some(false), on.len() - 2, 0x13));
        assert_eq!(off[23..], on[25..]);
        assert_eq!(read(&off[10..15]), 1_800_000_000);
        let again = switch(&off, true, 1_800_000_000).unwrap();
        // Never at the same second as before.
        assert_eq!(read(&again[10..15]), 1_800_000_001);
        assert_eq!(again[15..], on[15..]);
    }
    #[test]
    fn what_looks_different_is_left_alone() {
        for b in ["43", "43 42 01 00 0A 02 01 00 2A 06 A3 DC", "43 42 01 00 0A 02 01 00 2A 06 A3 DC 95 D9 06 2A 2B 0E 15 43 42 01 00 77 00 D0"] {
            assert_eq!((is_on(&bytes(b)), switch(&bytes(b), true, 1)), (None, None), "{b}");
        }
    }
}
