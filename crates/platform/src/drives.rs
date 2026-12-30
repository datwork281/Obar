//! Drives that come and go: which are there, and how to let one go without losing anything.
use crate::stats::{ask, drive};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS};
use windows::Win32::System::Ioctl::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Drive {
    pub letter: char,
    pub label: String,
    pub free: u64,
    /// Behind a USB cable or in a USB port, so it can be let go of.
    pub ejects: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gone {
    Safe,
    /// Something still has a file open on it.
    Busy,
    Failed,
}

/// Those that can be read right now. An empty card reader is not one. It may wait for a disk, so not for the
/// thread of the interface.
pub fn list() -> Vec<Drive> {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    unsafe {
        // Without this an empty reader may ask the user for a disk.
        let _ = SetThreadErrorMode(SEM_FAILCRITICALERRORS, None);
        let mask = GetLogicalDrives();
        let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
        letters
            .filter_map(|letter| {
                let root = HSTRING::from(format!("{letter}:\\"));
                let kind = GetDriveTypeW(&root);
                let usb = matches!(kind, REMOVABLE | FIXED) && crate::names::unplugs(letter);
                if kind != REMOVABLE && !usb {
                    return None;
                }
                let mut b = [0u16; 64];
                GetVolumeInformationW(&root, Some(&mut b), None, None, None, None).ok()?;
                let mut free = 0u64;
                let _ = GetDiskFreeSpaceExW(&root, Some(&mut free), None, None);
                Some(Drive { letter, label: crate::util::text(&b), free, ejects: usb })
            })
            .collect()
    }
}

/// The USB device a letter is on. Nothing for a disk on any other wire: above it would be what holds the others too.
fn behind(letter: char) -> Option<u32> {
    unsafe {
        let number = drive(letter)?;
        let mut n = 0u32;
        if CM_Get_Device_Interface_List_SizeW(&mut n, &GUID_DEVINTERFACE_DISK, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return None;
        }
        let mut b = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(&GUID_DEVINTERFACE_DISK, None, &mut b, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return None;
        }
        let path = b
            .split(|c| *c == 0)
            .filter(|p| !p.is_empty())
            .map(String::from_utf16_lossy)
            .find(|p| ask::<STORAGE_DEVICE_NUMBER>(p, IOCTL_STORAGE_GET_DEVICE_NUMBER).is_some_and(|d| d.DeviceNumber == number))?;
        let (mut id, mut kind) = ([0u16; 260], DEVPROPTYPE::default());
        let mut size = size_of_val(&id) as u32;
        if CM_Get_Device_Interface_PropertyW(&HSTRING::from(path), &DEVPKEY_Device_InstanceId, &mut kind, Some(id.as_mut_ptr() as _), &mut size, 0) != CR_SUCCESS {
            return None;
        }
        let (mut disk, mut above) = (0u32, 0u32);
        if CM_Locate_DevNodeW(&mut disk, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS || CM_Get_Parent(&mut above, disk, 0) != CR_SUCCESS {
            return None;
        }
        let mut name = [0u16; 260];
        if CM_Get_Device_IDW(above, &mut name, 0) != CR_SUCCESS {
            return None;
        }
        of_usb(&crate::util::text(&name)).then_some(above)
    }
}
/// A device in a port, not the port, the hub or the controller.
fn of_usb(id: &str) -> bool {
    let id = id.to_uppercase();
    id.starts_with("USB\\VID_")
}

/// Write what is left and let go of the whole device, with every letter on it. Takes a moment.
pub fn eject(letter: char) -> Gone {
    let Some(d) = behind(letter) else { return Gone::Failed };
    for i in 0..3 {
        if i > 0 {
            // Whatever only looked at it for a moment is done by then.
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let (mut why, mut who) = (PNP_VETO_TYPE::default(), [0u16; 260]);
        // Asking for the reason keeps Windows from showing its own message.
        if unsafe { CM_Request_Device_EjectW(d, Some(&mut why), Some(&mut who), 0) } == CR_SUCCESS && why == PNP_VetoTypeUnknown {
            return Gone::Safe;
        }
    }
    Gone::Busy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_device_in_a_port_is_let_go() {
        assert!(of_usb(r"USB\VID_0781&PID_5581\4C530001"));
        assert!(!of_usb(r"USB\ROOT_HUB30\4&1234"));
        assert!(!of_usb(r"PCI\VEN_8086&DEV_A0ED\3&11"));
        assert!(!of_usb(r"SCSI\DISK&VEN_NVME\5&1"));
    }
    #[test]
    fn the_system_disk_cannot_be_let_go() {
        let c = std::env::var("SystemDrive").ok().and_then(|s| s.chars().next()).unwrap_or('C');
        if !crate::names::unplugs(c) {
            assert_eq!(behind(c), None);
        }
    }
    /// Only looks.
    #[test]
    #[ignore = "shows what is plugged in"]
    fn shows_the_drives() {
        for d in list() {
            println!("{d:?} device {:?}", behind(d.letter));
        }
    }
}
