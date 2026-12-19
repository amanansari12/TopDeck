use windows::Win32::Foundation::FILETIME;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub fn wide_z_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_escapes_all_entities() {
        assert_eq!(
            xml_escape(r#"A&B <"tag"> 'val'"#),
            "A&amp;B &lt;&quot;tag&quot;&gt; &apos;val&apos;"
        );
        assert_eq!(xml_escape("MyHomeWiFi-5G"), "MyHomeWiFi-5G");
    }

    #[test]
    fn wide_z_to_string_stops_at_nul() {
        let buf: Vec<u16> = "TopDeck\0Ignored".encode_utf16().collect();
        assert_eq!(wide_z_to_string(&buf), "TopDeck");
        let full: Vec<u16> = "Hi".encode_utf16().collect();
        assert_eq!(wide_z_to_string(&full), "Hi");
    }

    #[test]
    fn filetime_to_u64_combines_halves() {
        let ft = FILETIME {
            dwLowDateTime: 0x1234_5678,
            dwHighDateTime: 0x9ABC_DEF0,
        };
        assert_eq!(filetime_to_u64(ft), 0x9ABC_DEF0_1234_5678);
    }
}
