use windows::Win32::System::SystemInformation::GetLocalTime;

pub fn format_clock_time(hour: u16, minute: u16, clock_24h: bool) -> String {
    if clock_24h {
        format!("{:02}:{:02}", hour, minute)
    } else {
        let (h12, suffix) = match hour {
            0 => (12, "AM"),
            1..=11 => (hour, "AM"),
            12 => (12, "PM"),
            _ => (hour - 12, "PM"),
        };
        format!("{}:{:02} {}", h12, minute, suffix)
    }
}

pub fn read_local_datetime(clock_24h: bool) -> (String, String, i32, u32, u32) {
    unsafe {
        let st = GetLocalTime();
        let time_str = format_clock_time(st.wHour, st.wMinute, clock_24h);
        let dow = match st.wDayOfWeek {
            0 => "Sun",
            1 => "Mon",
            2 => "Tue",
            3 => "Wed",
            4 => "Thu",
            5 => "Fri",
            _ => "Sat",
        };
        let mon = match st.wMonth {
            1 => "Jan",
            2 => "Feb",
            3 => "Mar",
            4 => "Apr",
            5 => "May",
            6 => "Jun",
            7 => "Jul",
            8 => "Aug",
            9 => "Sep",
            10 => "Oct",
            11 => "Nov",
            _ => "Dec",
        };
        let date_str = format!("{}, {} {}", dow, mon, st.wDay);
        (
            time_str,
            date_str,
            st.wYear as i32,
            st.wMonth as u32,
            st.wDay as u32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_clock_time_supports_12h_and_24h() {
        assert_eq!(format_clock_time(0, 5, true), "00:05");
        assert_eq!(format_clock_time(9, 30, true), "09:30");
        assert_eq!(format_clock_time(12, 0, true), "12:00");
        assert_eq!(format_clock_time(15, 56, true), "15:56");
        assert_eq!(format_clock_time(23, 59, true), "23:59");

        assert_eq!(format_clock_time(0, 5, false), "12:05 AM");
        assert_eq!(format_clock_time(9, 30, false), "9:30 AM");
        assert_eq!(format_clock_time(12, 0, false), "12:00 PM");
        assert_eq!(format_clock_time(15, 56, false), "3:56 PM");
        assert_eq!(format_clock_time(23, 59, false), "11:59 PM");
    }
}
