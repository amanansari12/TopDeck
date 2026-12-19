pub fn format_net_short(bps: u64) -> String {
    if bps >= 1_048_576 {
        format!("{:.1}M", bps as f64 / 1_048_576.0)
    } else if bps >= 1_024 {
        format!("{}K", bps / 1_024)
    } else {
        format!("{}B", bps)
    }
}

pub fn format_speed(bps: u64) -> String {
    if bps >= 1_048_576 {
        format!("{:.2} MB/s", bps as f64 / 1_048_576.0)
    } else if bps >= 1_024 {
        format!("{:.1} KB/s", bps as f64 / 1_024.0)
    } else {
        format!("{} B/s", bps)
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_073_741_824 {
        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
    } else if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1_024 {
        format!("{:.0} KB", bytes as f64 / 1_024.0)
    } else {
        format!("{} B", bytes)
    }
}

pub fn fmt_mm_ss(sec: u64) -> String {
    format!("{}:{:02}", sec / 60, sec % 60)
}

pub fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{}…", head)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_str_handles_ascii_and_unicode() {
        assert_eq!(truncate_str("TopDeck", 10), "TopDeck");
        assert_eq!(truncate_str("TopDeck", 7), "TopDeck");
        assert_eq!(truncate_str("TopDeck Taskbar", 8), "TopDeck…");
        assert_eq!(truncate_str("café latte", 5), "café…");
        assert_eq!(truncate_str("abc", 0), "…");
    }

    #[test]
    fn format_net_short_scales_units() {
        assert_eq!(format_net_short(0), "0B");
        assert_eq!(format_net_short(999), "999B");
        assert_eq!(format_net_short(1024), "1K");
        assert_eq!(format_net_short(1_572_864), "1.5M");
    }

    #[test]
    fn formatting_helpers() {
        assert_eq!(fmt_mm_ss(0), "0:00");
        assert_eq!(fmt_mm_ss(65), "1:05");
        assert_eq!(fmt_mm_ss(3601), "60:01");

        assert_eq!(format_speed(512), "512 B/s");
        assert_eq!(format_speed(2048), "2.0 KB/s");
        assert_eq!(format_speed(1_572_864), "1.50 MB/s");

        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(1_572_864), "1.5 MB");
        assert_eq!(format_bytes(2_147_483_648), "2.00 GB");
    }
}
