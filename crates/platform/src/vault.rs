//! What was copied is kept so that only this account of Windows can read it. The key is that of the account and never in our
//! hands. Other programs cannot read such a file either, so they are lent a copy.
use smooth_core::store::{read_bytes, write_atomic};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

/// Files from before 0.2 do not begin like this, and are read as they are.
const MARK: &[u8; 8] = b"OBAR\0v1\0";
/// The folder of the copies that are lent, next to the pictures.
const LENT: &str = "lent";

fn crypt(bytes: &[u8], open: bool) -> Option<Vec<u8>> {
    unsafe {
        let from = CRYPT_INTEGER_BLOB { cbData: bytes.len().try_into().ok()?, pbData: bytes.as_ptr() as _ };
        let mut to = CRYPT_INTEGER_BLOB::default();
        if open {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        } else {
            CryptProtectData(&from, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}
pub fn sealed(bytes: &[u8]) -> bool {
    bytes.starts_with(MARK)
}
pub fn seal(bytes: &[u8]) -> Option<Vec<u8>> {
    Some([MARK.as_slice(), &crypt(bytes, false)?].concat())
}
/// What is in it, also when it was never sealed. `None`: it belongs to another account, or is damaged.
pub fn open(bytes: Vec<u8>) -> Option<Vec<u8>> {
    match bytes.strip_prefix(MARK) {
        Some(b) => crypt(b, true),
        None => Some(bytes),
    }
}
pub fn read(path: &Path) -> Option<Vec<u8>> {
    open(std::fs::read(path).ok()?)
}
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic(path, &seal(bytes).ok_or_else(|| std::io::Error::other("Windows does not encrypt"))?)
}

/// A list of ours, and the default if there is none. One that cannot be read is put aside.
pub fn load<T: serde::de::DeserializeOwned + Default>(path: &Path) -> T {
    let Some(b) = read_bytes(path) else { return T::default() };
    open(b).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
        let _ = std::fs::rename(path, path.with_extension("bad"));
        T::default()
    })
}

/// Whether a file could be one of the pictures in the list, going by where it is.
fn ours(path: &Path) -> bool {
    path.starts_with(crate::util::data_dir().join("stash"))
}
/// The contents of a picture of the list, if it is one and sealed.
pub fn picture(path: &str) -> Option<Vec<u8>> {
    let p = Path::new(path);
    let b = ours(p).then(|| std::fs::read(p).ok()).flatten().filter(|b| sealed(b))?;
    open(b)
}
/// A path under which other programs can read this file: its own, or that of a copy.
pub fn lend(path: &str) -> String {
    let copy = || {
        let bytes = picture(path)?;
        let p = Path::new(path);
        let dir = crate::util::data_dir().join("stash").join(LENT).join(p.parent()?.file_name()?);
        let to: PathBuf = dir.join(p.file_name()?);
        write_atomic(&to, &bytes).ok()?;
        Some(to.to_string_lossy().into_owned())
    };
    copy().unwrap_or_else(|| path.to_string())
}
/// Take back what was lent more than `age` ago.
pub fn take_back(stash: &Path, age: Duration) {
    for d in std::fs::read_dir(stash.join(LENT)).into_iter().flatten().flatten() {
        let files = std::fs::read_dir(d.path()).into_iter().flatten().flatten();
        for f in files {
            if f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e >= age)) {
                let _ = std::fs::remove_file(f.path());
            }
        }
        // Only goes when it is empty.
        let _ = std::fs::remove_dir(d.path());
    }
}
/// Seal the pictures that earlier versions kept as they were.
pub fn seal_old(stash: &Path) {
    let dirs = std::fs::read_dir(stash).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n != LENT));
    let files = dirs.flat_map(|p| if p.is_dir() { std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect() } else { vec![p] });
    for f in files.filter(|f| f.extension().is_some_and(|e| e == "png")) {
        if let Some(b) = std::fs::read(&f).ok().filter(|b| !sealed(b)) {
            let _ = write(&f, &b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seals_and_opens() {
        let secret = b"\x89PNG what was copied".to_vec();
        let s = seal(&secret).unwrap();
        assert!(sealed(&s) && !s.windows(6).any(|w| w == b"copied"));
        assert_eq!(open(s.clone()), Some(secret.clone()));
        assert_eq!(open(secret.clone()), Some(secret));
        assert_eq!(open(s[..s.len() - 3].to_vec()), None);
    }
    #[test]
    fn old_pictures_are_sealed_once_and_loans_end() {
        let dir = std::env::temp_dir().join(format!("obar-vault-{}", std::process::id()));
        let (new, old, lent) = (dir.join("ab").join("Picture 1.png"), dir.join("cd.png"), dir.join(LENT).join("ab").join("Picture 1.png"));
        for f in [&new, &old, &lent] {
            write_atomic(f, b"\x89PNG").unwrap();
        }
        seal_old(&dir);
        let first = std::fs::read(&new).unwrap();
        assert!(sealed(&first) && sealed(&std::fs::read(&old).unwrap()) && !sealed(&std::fs::read(&lent).unwrap()));
        assert_eq!(read(&new).unwrap(), b"\x89PNG");
        seal_old(&dir);
        assert_eq!(std::fs::read(&new).unwrap(), first);
        take_back(&dir, Duration::from_secs(3600));
        assert!(lent.exists());
        take_back(&dir, Duration::ZERO);
        assert!(!lent.exists() && !dir.join(LENT).join("ab").exists() && new.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
