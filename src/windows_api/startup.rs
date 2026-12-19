use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};

use super::common::{xml_escape, CREATE_NO_WINDOW};

pub fn is_windows_startup_task_present() -> bool {
    Command::new("schtasks")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/Query", "/TN", "TopDeck"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn delete_run_startup_keys() {
    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Run"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let value_name: Vec<u16> = "TopDeck".encode_utf16().chain(Some(0)).collect();
    let legacy_name: Vec<u16> = "AuraBar".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .0 == 0
        {
            let _ = RegDeleteValueW(hkey, PCWSTR(legacy_name.as_ptr()));
            let _ = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
}

fn set_run_startup_key(exe_path: &Path) {
    let subkey: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Run"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let value_name: Vec<u16> = "TopDeck".encode_utf16().chain(Some(0)).collect();
    let legacy_name: Vec<u16> = "AuraBar".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .0 != 0
        {
            return;
        }
        let _ = RegDeleteValueW(hkey, PCWSTR(legacy_name.as_ptr()));
        let quoted = format!("\"{}\"", exe_path.to_string_lossy());
        let wide: Vec<u16> = quoted.encode_utf16().chain(Some(0)).collect();
        let bytes = std::slice::from_raw_parts(
            wide.as_ptr() as *const u8,
            wide.len() * std::mem::size_of::<u16>(),
        );
        let _ = RegSetValueExW(hkey, PCWSTR(value_name.as_ptr()), 0, REG_SZ, Some(bytes));
        let _ = RegCloseKey(hkey);
    }
}

fn register_startup_task_xml(exe_path: &Path) -> bool {
    let exe_str = exe_path.to_string_lossy();
    let work_dir = exe_path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let user = std::env::var("USERNAME").unwrap_or_default();
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let user_id = if !domain.is_empty() && !user.is_empty() {
        format!("{domain}\\{user}")
    } else {
        user
    };

    let user_xml = if user_id.is_empty() {
        String::new()
    } else {
        format!("<UserId>{}</UserId>", xml_escape(&user_id))
    };
    let principal_xml = if user_id.is_empty() {
        String::new()
    } else {
        format!(
            "<Principals><Principal id=\"Author\">\
             <UserId>{}</UserId>\
             <LogonType>InteractiveToken</LogonType>\
             <RunLevel>LeastPrivilege</RunLevel>\
             </Principal></Principals>",
            xml_escape(&user_id)
        )
    };
    let workdir_xml = if work_dir.is_empty() {
        String::new()
    } else {
        format!("<WorkingDirectory>{}</WorkingDirectory>", xml_escape(&work_dir))
    };

    // Priority 4 = Above Normal (Task Scheduler defaults to 7 = Below Normal).
    // ExecutionTimeLimit PT0S prevents Task Scheduler from terminating TopDeck after 72 hours.
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
         <Task version=\"1.3\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
           <Triggers>\r\n\
             <LogonTrigger>\r\n\
               <Enabled>true</Enabled>\r\n\
               {user_xml}\r\n\
             </LogonTrigger>\r\n\
           </Triggers>\r\n\
           {principal_xml}\r\n\
           <Settings>\r\n\
             <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n\
             <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n\
             <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n\
             <AllowHardTerminate>false</AllowHardTerminate>\
             <StartWhenAvailable>true</StartWhenAvailable>\r\n\
             <AllowStartOnDemand>true</AllowStartOnDemand>\r\n\
             <Enabled>true</Enabled>\r\n\
             <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\r\n\
             <Priority>4</Priority>\r\n\
           </Settings>\r\n\
           <Actions Context=\"Author\">\r\n\
             <Exec>\r\n\
               <Command>{}</Command>\r\n\
               {workdir_xml}\r\n\
             </Exec>\r\n\
           </Actions>\r\n\
         </Task>\r\n",
        xml_escape(&format!("\"{exe_str}\""))
    );

    let tmp_path = std::env::temp_dir().join(format!("topdeck_startup_task_{}.xml", std::process::id()));
    let utf16: Vec<u16> = std::iter::once(0xFEFF)
        .chain(xml.encode_utf16())
        .collect();
    let bytes: Vec<u8> = utf16.iter().flat_map(|u| u.to_le_bytes()).collect();
    if std::fs::write(&tmp_path, &bytes).is_err() {
        return false;
    }

    let ok = Command::new("schtasks")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/Create", "/TN", "TopDeck", "/XML"])
        .arg(&tmp_path)
        .arg("/F")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&tmp_path);
    if ok {
        return true;
    }

    // Fallback to simple schtasks ONLOGON creation if XML import fails
    let quoted = format!("\"{exe_str}\"");
    Command::new("schtasks")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/Create", "/TN", "TopDeck", "/TR", &quoted, "/SC", "ONLOGON", "/RL", "LIMITED", "/F"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_windows_startup(enabled: bool) {
    // Always clear legacy HKCU\...\Run entries so Windows doesn't apply the ~10s Run delay or launch twice
    delete_run_startup_keys();
    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            if !register_startup_task_xml(&exe) {
                set_run_startup_key(&exe);
            }
        }
    } else {
        let _ = Command::new("schtasks")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/Delete", "/TN", "TopDeck", "/F"])
            .output();
    }
}
