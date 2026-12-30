//! Answering a message without opening the program that brought it. Windows does the same with what is typed into one of
//! its own notifications: it calls the class the program has named for that, and leaves the rest to the program.
use crate::util::reg_text;
use smooth_core::toast::Reply;
use windows::core::*;
use windows::ApplicationModel::AppInfo;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Notifications::*;
use windows::Win32::UI::Shell::*;

/// PKEY_AppUserModel_ToastActivatorCLSID, which the shortcut of a program carries.
const ACTIVATOR: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 26 };

fn class(s: &str) -> Option<GUID> {
    let s = s.trim().trim_matches(['{', '}']);
    unsafe { CLSIDFromString(&HSTRING::from(format!("{{{s}}}"))) }.ok().filter(|g| *g != GUID::zeroed())
}

/// The class that hears about the notifications of a program. Without one there is nobody to give an answer to.
/// Slow, so not for the interface.
pub fn activator(aumid: &str) -> Option<GUID> {
    if aumid.is_empty() {
        return None;
    }
    let key = format!(r"Software\Classes\AppUserModelId\{aumid}");
    let named = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "CustomActivator")).and_then(|s| class(&s));
    let of_link = || unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{aumid}")), None).ok()?;
        i.GetCLSID(&ACTIVATOR).ok().filter(|g| *g != GUID::zeroed())
    };
    let of_package = || {
        let (_, app) = aumid.split_once('!')?;
        let dir = AppInfo::GetFromAppUserModelId(&HSTRING::from(aumid)).ok()?.Package().ok()?.InstalledLocation().ok()?.Path().ok()?;
        let text = std::fs::read_to_string(std::path::Path::new(&dir.to_string()).join("AppxManifest.xml")).ok()?;
        class(&smooth_core::toast::activator(&text, app)?)
    };
    named.or_else(of_link).or_else(of_package)
}

/// Tell the program that its notification was clicked. `args` is what the notification has for that.
pub fn click(aumid: &str, args: &str) -> Result<()> {
    tell(aumid, args, &[])
}
/// Give the words to the program. Waits for it, and may have to start it, so not for the interface.
pub fn send(aumid: &str, to: &Reply, words: &str) -> Result<()> {
    let all: Vec<(&str, &str)> = [(to.field.as_str(), words)].into_iter().chain(to.rest.iter().map(|(k, v)| (k.as_str(), v.as_str()))).collect();
    tell(aumid, &to.args, &all)
}
fn tell(aumid: &str, args: &str, fields: &[(&str, &str)]) -> Result<()> {
    let id = activator(aumid).ok_or_else(|| Error::from(windows::Win32::Foundation::REGDB_E_CLASSNOTREG))?;
    let pairs: Vec<(HSTRING, HSTRING)> = fields.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect();
    let data: Vec<NOTIFICATION_USER_INPUT_DATA> = pairs.iter().map(|(k, v)| NOTIFICATION_USER_INPUT_DATA { Key: PCWSTR(k.as_ptr()), Value: PCWSTR(v.as_ptr()) }).collect();
    unsafe {
        let who: INotificationActivationCallback = CoCreateInstance(&id, None, CLSCTX_LOCAL_SERVER)?;
        who.Activate(&HSTRING::from(aumid), &HSTRING::from(args), &data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::{reg_delete_tree, reg_set_text};
    use std::sync::Mutex;

    static HEARD: Mutex<Vec<String>> = Mutex::new(vec![]);

    #[implement(INotificationActivationCallback)]
    struct Program;
    impl INotificationActivationCallback_Impl for Program_Impl {
        fn Activate(&self, id: &PCWSTR, args: &PCWSTR, data: *const NOTIFICATION_USER_INPUT_DATA, n: u32) -> Result<()> {
            unsafe {
                let mut all = HEARD.lock().unwrap();
                all.push(id.to_string().unwrap());
                all.push(args.to_string().unwrap());
                for d in if n == 0 { &[] } else { std::slice::from_raw_parts(data, n as usize) } {
                    all.push(format!("{}={}", d.Key.to_string().unwrap(), d.Value.to_string().unwrap()));
                }
            }
            Ok(())
        }
    }
    #[implement(IClassFactory)]
    struct Factory;
    impl IClassFactory_Impl for Factory_Impl {
        fn CreateInstance(&self, _: Ref<IUnknown>, iid: *const GUID, out: *mut *mut core::ffi::c_void) -> Result<()> {
            let p: IUnknown = Program.into();
            unsafe { p.query(iid, out).ok() }
        }
        fn LockServer(&self, _: BOOL) -> Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_program_hears_what_was_typed() {
        const ID: GUID = GUID::from_u128(0x6b1de0b2_3a53_4c0f_9d52_0a4f8d0c7a11);
        const NAME: &str = "Smooth.Test.Reply";
        let key = format!(r"Software\Classes\AppUserModelId\{NAME}");
        let to = Reply { field: "fastReply".into(), args: "action=reply&peer=5".into(), hint: String::new(), rest: vec![("l".into(), "2".into())] };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            // Of a run that was cut short.
            reg_delete_tree(HKEY_CURRENT_USER, &key);
            assert_eq!(activator(NAME), None);
            assert!(send(NAME, &to, "x").is_err());
            reg_set_text(HKEY_CURRENT_USER, &key, "CustomActivator", "{6B1DE0B2-3A53-4C0F-9D52-0A4F8D0C7A11}").unwrap();
            assert_eq!(activator(NAME), Some(ID));
            let f: IClassFactory = Factory.into();
            let on = CoRegisterClassObject(&ID, &f, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE).unwrap();
            let sent = send(NAME, &to, "Chào Hà 😀 & <b>").and_then(|()| click(NAME, "tag=7"));
            let _ = CoRevokeClassObject(on);
            reg_delete_tree(HKEY_CURRENT_USER, &key);
            sent.unwrap();
        }
        assert_eq!(*HEARD.lock().unwrap(), [NAME, "action=reply&peer=5", "fastReply=Chào Hà 😀 & <b>", "l=2", NAME, "tag=7"]);
    }
}
