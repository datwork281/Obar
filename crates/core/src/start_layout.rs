//! Start menu pinned folders and Windows 11 `Export-StartLayout` JSON import.
use crate::config::StartFolder;
use serde_json::Value;

/// Add a new folder if the name is non-empty and does not already exist (case-insensitive).
/// Returns the index of the existing or newly added folder.
pub fn add_folder(folders: &mut Vec<StartFolder>, name: &str) -> Option<usize> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    if let Some(i) = folders.iter().position(|f| f.name.eq_ignore_ascii_case(name)) {
        return Some(i);
    }
    folders.push(StartFolder { name: name.to_string(), apps: vec![] });
    Some(folders.len() - 1)
}

/// Remove a folder at `idx`, returning its apps so they can be restored or discarded.
pub fn remove_folder(folders: &mut Vec<StartFolder>, idx: usize) -> Vec<String> {
    if idx < folders.len() {
        folders.remove(idx).apps
    } else {
        vec![]
    }
}

/// Take an app out of folder `idx` and pin it on its own again. Returns whether the folder went with it.
pub fn take_out(folders: &mut Vec<StartFolder>, pins: &mut Vec<String>, idx: usize, id: &str) -> bool {
    if !pins.iter().any(|p| p == id) {
        pins.push(id.to_string());
    }
    remove_app_and_prune(folders, idx, id)
}
/// Delete a folder. Its apps stay pinned, each on its own.
pub fn dissolve(folders: &mut Vec<StartFolder>, pins: &mut Vec<String>, idx: usize) {
    for id in remove_folder(folders, idx) {
        if !pins.contains(&id) {
            pins.push(id);
        }
    }
}

/// Add an app id to folder `idx` (deduplicated).
pub fn add_app(folders: &mut [StartFolder], idx: usize, app_id: &str) {
    if let Some(f) = folders.get_mut(idx) {
        if !f.apps.iter().any(|a| a == app_id) {
            f.apps.push(app_id.to_string());
        }
    }
}

/// Remove an app id from folder `idx`.
pub fn remove_app(folders: &mut [StartFolder], idx: usize, app_id: &str) {
    if let Some(f) = folders.get_mut(idx) {
        f.apps.retain(|a| a != app_id);
    }
}

/// Remove an app id from folder `idx`. If the folder becomes empty, automatically removes the folder
/// (Windows 11 Start behavior) and returns `true`.
pub fn remove_app_and_prune(folders: &mut Vec<StartFolder>, idx: usize, app_id: &str) -> bool {
    remove_app(folders, idx, app_id);
    if folders.get(idx).is_some_and(|f| f.apps.is_empty()) {
        folders.remove(idx);
        true
    } else {
        false
    }
}

/// Create a new Start folder by merging two pinned apps (Windows 11 hover-to-create-folder gesture).
/// Removes both apps from `pins` and returns the new folder's index.
pub fn create_folder_from_pair(folders: &mut Vec<StartFolder>, pins: &mut Vec<String>, target: &str, dragged: &str) -> usize {
    let base = crate::i18n::tr("Folder");
    let mut name = base.to_string();
    let mut n = 2usize;
    while folders.iter().any(|f| f.name.eq_ignore_ascii_case(&name)) {
        name = format!("{base} {n}");
        n += 1;
    }
    let mut apps = vec![target.to_string()];
    if dragged != target {
        apps.push(dragged.to_string());
    }
    pins.retain(|p| p != target && p != dragged);
    folders.push(StartFolder { name, apps });
    folders.len() - 1
}

/// Put a pinned app before or after another pinned one. Nothing happens unless both are pinned.
pub fn reorder(pins: &mut Vec<String>, id: &str, target: &str, after: bool) {
    let Some(from) = pins.iter().position(|p| p == id) else { return };
    if id == target || !pins.iter().any(|p| p == target) {
        return;
    }
    let item = pins.remove(from);
    let at = pins.iter().position(|p| p == target).map_or(pins.len(), |i| i + after as usize);
    pins.insert(at, item);
}
/// Pin an app in front of `before`, or at the end if that one is not pinned.
pub fn pin_before(pins: &mut Vec<String>, id: &str, before: &str) {
    if id == before {
        return;
    }
    pins.retain(|p| p != id);
    let at = pins.iter().position(|p| p == before).unwrap_or(pins.len());
    pins.insert(at, id.to_string());
}

/// Rename folder `idx` if `name` is non-empty. Returns `true` if updated.
pub fn rename_folder(folders: &mut [StartFolder], idx: usize, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() {
        return false;
    }
    if let Some(f) = folders.get_mut(idx) {
        f.name = name.to_string();
        return true;
    }
    false
}

/// Move folder at `from` to `to` (clamped to valid range).
pub fn move_folder(folders: &mut Vec<StartFolder>, from: usize, to: usize) {
    if from < folders.len() && !folders.is_empty() {
        let to = to.min(folders.len() - 1);
        if from != to {
            let item = folders.remove(from);
            folders.insert(to, item);
        }
    }
}

/// Imported Start layout: folders plus loose pinned app ids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportedLayout {
    pub folders: Vec<StartFolder>,
    pub pins: Vec<String>,
}

/// Match a Windows `Export-StartLayout` pin reference (package AUMID, `.lnk` path, or display name)
/// against Smooth's installed apps `(id, name, target)`.
fn resolve_app(needle: &str, apps: &[(&str, &str, &str)]) -> Option<String> {
    let raw = needle.trim();
    if raw.is_empty() {
        return None;
    }
    // 1. Exact ID match (UWP / packagedAppId).
    if let Some(a) = apps.iter().find(|(id, _, _)| id.eq_ignore_ascii_case(raw)) {
        return Some(a.0.to_string());
    }
    // 2. Match by stem of a `.lnk` or `.exe` path against app display name or target stem.
    let stem = raw
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(raw)
        .strip_suffix(".lnk")
        .or_else(|| raw.rsplit(['\\', '/']).next().unwrap_or(raw).strip_suffix(".LNK"))
        .or_else(|| raw.rsplit(['\\', '/']).next().unwrap_or(raw).strip_suffix(".exe"))
        .unwrap_or_else(|| raw.rsplit(['\\', '/']).next().unwrap_or(raw));
    if let Some(a) = apps.iter().find(|(_, name, _)| name.eq_ignore_ascii_case(stem)) {
        return Some(a.0.to_string());
    }
    if let Some(a) = apps.iter().find(|(_, _, target)| {
        let ts = target.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe");
        !ts.is_empty() && ts.eq_ignore_ascii_case(stem)
    }) {
        return Some(a.0.to_string());
    }
    None
}

/// Parse either:
/// - Windows 11 `Export-StartLayout` JSON (`{"pinnedList": [...]}`), or
/// - Smooth folder JSON (`{"folders": [{"name": "...", "apps": [...]}], "pins": [...]}`).
pub fn import_json(json: &str, apps: &[(&str, &str, &str)]) -> Option<ImportedLayout> {
    let v: Value = serde_json::from_str(json).ok()?;
    let mut out = ImportedLayout::default();

    // Smooth-native folder JSON format.
    if let Some(folders) = v.get("folders").and_then(Value::as_array) {
        for f in folders {
            let Some(name) = f.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let mut resolved = vec![];
            for item in f.get("apps").and_then(Value::as_array).into_iter().flatten() {
                if let Some(s) = item.as_str() {
                    if let Some(id) = resolve_app(s, apps) {
                        if !resolved.contains(&id) {
                            resolved.push(id);
                        }
                    }
                }
            }
            out.folders.push(StartFolder { name: name.to_string(), apps: resolved });
        }
    }
    if let Some(pins) = v.get("pins").and_then(Value::as_array) {
        for item in pins {
            if let Some(s) = item.as_str() {
                if let Some(id) = resolve_app(s, apps) {
                    if !out.pins.contains(&id) {
                        out.pins.push(id);
                    }
                }
            }
        }
    }

    // Official Windows 11 Export-StartLayout JSON format (`pinnedList`).
    if let Some(list) = v.get("pinnedList").and_then(Value::as_array) {
        for entry in list {
            let cand = entry.get("packagedAppId").or_else(|| entry.get("desktopAppId")).or_else(|| entry.get("desktopAppLink")).and_then(Value::as_str);
            if let Some(s) = cand {
                if let Some(id) = resolve_app(s, apps) {
                    if !out.pins.contains(&id) {
                        out.pins.push(id);
                    }
                }
            }
        }
    }

    (!out.folders.is_empty() || !out.pins.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_crud_works() {
        let mut folders = vec![];
        assert_eq!(add_folder(&mut folders, "  "), None);
        assert_eq!(add_folder(&mut folders, "Office"), Some(0));
        assert_eq!(add_folder(&mut folders, "office"), Some(0));
        add_app(&mut folders, 0, "Word");
        add_app(&mut folders, 0, "Word");
        add_app(&mut folders, 0, "Excel");
        assert_eq!(folders[0].apps, ["Word", "Excel"]);
        assert!(rename_folder(&mut folders, 0, "Work"));
        assert_eq!(folders[0].name, "Work");
        assert!(!rename_folder(&mut folders, 0, "   "));
        assert_eq!(add_folder(&mut folders, "Games"), Some(1));
        move_folder(&mut folders, 1, 0);
        assert_eq!(folders[0].name, "Games");
        assert_eq!(folders[1].name, "Work");
        remove_app(&mut folders, 1, "Word");
        assert_eq!(folders[1].apps, ["Excel"]);
        assert_eq!(remove_folder(&mut folders, 1), ["Excel"]);
        assert_eq!(folders.len(), 1);
        assert_eq!(remove_folder(&mut folders, 0), Vec::<String>::new());
        assert!(folders.is_empty());

        // Hover-merge creation + auto-prune when last app leaves
        let mut pins = vec!["A".into(), "B".into(), "C".into()];
        let fi = create_folder_from_pair(&mut folders, &mut pins, "A", "B");
        assert_eq!(fi, 0);
        assert_eq!(folders[0].name, "Folder");
        assert_eq!(folders[0].apps, ["A", "B"]);
        assert_eq!(pins, ["C"]);
        assert!(!remove_app_and_prune(&mut folders, 0, "A"));
        assert_eq!(folders[0].apps, ["B"]);
        assert!(remove_app_and_prune(&mut folders, 0, "B"));
        assert!(folders.is_empty());
    }

    #[test]
    fn pins_change_places() {
        let list = |s: &str| s.chars().map(|c| c.to_string()).collect::<Vec<_>>();
        for (id, target, after, want) in [
            ("A", "C", false, "BACD"),
            ("A", "C", true, "BCAD"),
            ("D", "B", false, "ADBC"),
            ("D", "B", true, "ABDC"),
            ("A", "D", true, "BCDA"),
            ("A", "x", true, "ABCD"),
            ("x", "A", true, "ABCD"),
            ("A", "A", true, "ABCD"),
        ] {
            let mut v = list("ABCD");
            reorder(&mut v, id, target, after);
            assert_eq!(v, list(want), "{id} {target} {after}");
        }
    }
    #[test]
    fn an_app_out_of_a_folder_is_never_lost() {
        let f = |apps: &[&str]| StartFolder { name: "F".into(), apps: apps.iter().map(|a| a.to_string()).collect() };
        let (mut folders, mut pins) = (vec![f(&["X", "Y"]), f(&["Z", "A"])], vec!["A".to_string()]);
        assert!(!take_out(&mut folders, &mut pins, 0, "X") && take_out(&mut folders, &mut pins, 0, "Y"));
        dissolve(&mut folders, &mut pins, 0);
        assert_eq!((folders.len(), pins), (0, ["A", "X", "Y", "Z"].map(String::from).to_vec()));
        for (before, want) in [("B", ["A", "N", "B"]), ("not pinned", ["A", "B", "N"])] {
            let mut v = vec!["A".to_string(), "B".to_string()];
            pin_before(&mut v, "N", before);
            assert_eq!(v, want);
        }
    }

    #[test]
    fn imports_windows_and_folder_layouts() {
        let apps = [
            ("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
            ("MSEdge", "Microsoft Edge", r"C:\Program Files\Edge\msedge.exe"),
            ("VSCode", "Visual Studio Code", r"C:\Users\me\Code.exe"),
        ];
        let win_json = r#"{
            "pinnedList": [
                {"packagedAppId": "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"},
                {"desktopAppLink": "%ALLUSERSPROFILE%\\Microsoft\\Windows\\Start Menu\\Programs\\Microsoft Edge.lnk"}
            ]
        }"#;
        let imported = import_json(win_json, &apps).unwrap();
        assert_eq!(imported.pins, ["Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "MSEdge"]);

        let folder_json = r#"{
            "folders": [
                {"name": "Develop", "apps": ["Visual Studio Code", "Terminal"]}
            ],
            "pins": ["MSEdge"]
        }"#;
        let imported2 = import_json(folder_json, &apps).unwrap();
        assert_eq!(imported2.folders.len(), 1);
        assert_eq!(imported2.folders[0].name, "Develop");
        assert_eq!(imported2.folders[0].apps, ["VSCode", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"]);
        assert_eq!(imported2.pins, ["MSEdge"]);
    }
}
