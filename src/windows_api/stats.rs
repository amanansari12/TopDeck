use std::ffi::c_void;
use std::time::Instant;

use windows::Win32::Foundation::FILETIME;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::System::SystemInformation::{
    GetSystemInfo, GlobalMemoryStatusEx, MEMORYSTATUSEX, SYSTEM_INFO,
};
use windows::Win32::System::Threading::GetSystemTimes;

use super::common::filetime_to_u64;
use crate::state::SystemStatsInfo;

fn read_net_totals() -> Option<(u64, u64)> {
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).0 != 0 || table.is_null() {
            return None;
        }
        let num = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), num);
        let mut in_total = 0u64;
        let mut out_total = 0u64;
        for row in rows {
            // IfOperStatusUp = 1, non-loopback (24), hardware interface (bit 0) and not filter (bit 1)
            let is_hw = (row.InterfaceAndOperStatusFlags._bitfield & 0x03) == 0x01;
            if row.OperStatus.0 == 1 && row.Type != 24 && is_hw {
                in_total = in_total.saturating_add(row.InOctets);
                out_total = out_total.saturating_add(row.OutOctets);
            }
        }
        FreeMibTable(table as *const c_void);
        Some((in_total, out_total))
    }
}

pub struct SystemStatsSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    prev_in: u64,
    prev_out: u64,
    prev_at: Instant,
    cores: u32,
}

impl SystemStatsSampler {
    pub fn new() -> Self {
        let (idle, kernel, user) = Self::read_cpu_times();
        let (net_in, net_out) = read_net_totals().unwrap_or((0, 0));
        let mut si = SYSTEM_INFO::default();
        unsafe { GetSystemInfo(&mut si) };
        Self {
            prev_idle: idle,
            prev_kernel: kernel,
            prev_user: user,
            prev_in: net_in,
            prev_out: net_out,
            prev_at: Instant::now(),
            cores: si.dwNumberOfProcessors.max(1),
        }
    }

    fn read_cpu_times() -> (u64, u64, u64) {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                return (
                    filetime_to_u64(idle),
                    filetime_to_u64(kernel),
                    filetime_to_u64(user),
                );
            }
        }
        (0, 0, 0)
    }

    pub fn sample(&mut self) -> SystemStatsInfo {
        let (idle, kernel, user) = Self::read_cpu_times();
        let d_idle = idle.saturating_sub(self.prev_idle);
        let d_kernel = kernel.saturating_sub(self.prev_kernel);
        let d_user = user.saturating_sub(self.prev_user);
        let d_total = d_kernel.saturating_add(d_user);
        let cpu_pct = if d_total > 0 {
            let busy = d_total.saturating_sub(d_idle);
            ((busy as f64 / d_total as f64) * 100.0).round().clamp(0.0, 100.0) as u32
        } else {
            0
        };
        self.prev_idle = idle;
        self.prev_kernel = kernel;
        self.prev_user = user;

        let mut ram_pct = 0u32;
        let mut ram_used_gb = 0.0f32;
        let mut ram_total_gb = 0.0f32;
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe {
            if GlobalMemoryStatusEx(&mut ms).is_ok() && ms.ullTotalPhys > 0 {
                ram_pct = ms.dwMemoryLoad.min(100);
                let gb = 1024.0 * 1024.0 * 1024.0;
                ram_total_gb = (ms.ullTotalPhys as f64 / gb) as f32;
                let used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
                ram_used_gb = (used as f64 / gb) as f32;
            }
        }

        let elapsed = self.prev_at.elapsed().as_secs_f64();
        let mut net_down_bps = 0u64;
        let mut net_up_bps = 0u64;
        if let Some((cur_in, cur_out)) = read_net_totals() {
            if elapsed >= 0.25 {
                net_down_bps = (cur_in.saturating_sub(self.prev_in) as f64 / elapsed) as u64;
                net_up_bps = (cur_out.saturating_sub(self.prev_out) as f64 / elapsed) as u64;
            }
            self.prev_in = cur_in;
            self.prev_out = cur_out;
        }
        self.prev_at = Instant::now();

        SystemStatsInfo {
            cpu_pct,
            cpu_cores: self.cores,
            ram_pct,
            ram_used_gb,
            ram_total_gb,
            net_down_bps,
            net_up_bps,
        }
    }
}
