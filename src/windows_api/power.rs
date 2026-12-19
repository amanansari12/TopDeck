use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use super::common::CREATE_NO_WINDOW;
use crate::state::{BatteryInfo, PowerMode};

pub fn read_battery(current_mode: PowerMode) -> BatteryInfo {
    let mut sps = SYSTEM_POWER_STATUS::default();
    let mut info = BatteryInfo {
        power_mode: current_mode,
        ..BatteryInfo::default()
    };
    unsafe {
        if GetSystemPowerStatus(&mut sps).is_ok() {
            // 128 = No system battery
            info.has_battery = (sps.BatteryFlag & 128) == 0;
            info.percent = if sps.BatteryLifePercent <= 100 {
                sps.BatteryLifePercent
            } else {
                100
            };
            info.charging = sps.ACLineStatus == 1;
            info.remaining_secs = if sps.BatteryLifeTime != u32::MAX {
                Some(sps.BatteryLifeTime)
            } else {
                None
            };
        }
    }
    info
}

pub fn set_power_mode(mode: PowerMode) {
    let guid = match mode {
        PowerMode::Saver => "a1841308-3541-4fab-bc81-f71556f20b4a",
        PowerMode::Balanced => "381b4222-f694-41f0-9685-ff5bb260df2e",
        PowerMode::Turbo => "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c",
    };
    let _ = Command::new("powercfg")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/setactive", guid])
        .spawn();
}
