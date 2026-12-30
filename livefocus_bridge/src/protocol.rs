//! LF1 coexistence wire protocol parser (`no_std`, zero heap allocation).
//!
//! Header (notification title):
//!   Update:  `LF1|U|<uid_hex>|<seq>|<style>|<prog>|<color_hex>|<src_pkg>`
//!   Dismiss: `LF1|D|<uid_hex>|<src_pkg>`
//!
//! Body (notification text, UTF-8, up to 3 `\n`-separated lines):
//!   `<focus_title>\n<focus_content>\n<focus_desc>`

pub const DEFAULT_BRIDGE_PKG: &[u8] = b"com.livefocus.bridge";

#[derive(Clone, Copy)]
pub struct CStringBuf<const N: usize> {
    pub bytes: [u8; N],
    pub len: usize,
}

impl<const N: usize> CStringBuf<N> {
    pub const fn empty() -> Self {
        Self {
            bytes: [0u8; N],
            len: 0,
        }
    }

    /// Copies UTF-8 bytes without splitting multi-byte UTF-8 characters, always NUL-terminated.
    pub fn from_bytes_utf8(src: &[u8]) -> Self {
        let mut out = Self::empty();
        if N <= 1 || src.is_empty() {
            return out;
        }
        let max = N - 1;
        let mut copy_len = if src.len() > max { max } else { src.len() };
        // Back off if we cut in the middle of a multi-byte UTF-8 codepoint.
        if copy_len < src.len() {
            while copy_len > 0 && (src[copy_len] & 0xC0) == 0x80 {
                copy_len -= 1;
            }
        }
        let mut i = 0;
        while i < copy_len {
            let b = src[i];
            // Strip embedded NUL bytes to keep C-string termination intact.
            out.bytes[i] = if b == 0 { b' ' } else { b };
            i += 1;
        }
        out.bytes[copy_len] = 0;
        out.len = copy_len;
        out
    }

    pub fn as_ptr(&self) -> *const core::ffi::c_char {
        self.bytes.as_ptr() as *const core::ffi::c_char
    }

    #[cfg(test)]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

pub struct FocusUpdateCmd {
    pub uid: u32,
    pub sequence: u32,
    /// Focus V1 style: 3 (ride/nav + capsule) or 4 (delivery/general + capsule).
    pub style: u8,
    /// None = hide progress bar, Some(0..=100) = show native Focus progress bar.
    pub progress: Option<u8>,
    /// Optional RGB color (`[0xFF, R, G, B]`), e.g. `0x1677FF` for blue bar.
    pub progress_color: Option<[u8; 4]>,
    pub src_pkg: CStringBuf<64>,
    pub title: CStringBuf<96>,
    pub content: CStringBuf<160>,
    pub desc: CStringBuf<128>,
}

pub struct FocusDismissCmd {
    pub uid: u32,
    pub src_pkg: CStringBuf<64>,
}

pub enum Lf1Command {
    Update(FocusUpdateCmd),
    Dismiss(FocusDismissCmd),
}

pub fn is_lf1_header(title: &[u8]) -> bool {
    title.len() >= 5 && &title[..4] == b"LF1|"
}

fn parse_u32_hex(s: &[u8]) -> Option<u32> {
    if s.is_empty() || s.len() > 8 {
        return None;
    }
    let mut v: u32 = 0;
    for &b in s {
        let d = match b {
            b'0'..=b'9' => (b - b'0') as u32,
            b'a'..=b'f' => (b - b'a' + 10) as u32,
            b'A'..=b'F' => (b - b'A' + 10) as u32,
            _ => return None,
        };
        v = (v << 4) | d;
    }
    Some(v)
}

fn parse_u32_dec(s: &[u8]) -> Option<u32> {
    if s.is_empty() || s.len() > 10 {
        return None;
    }
    let mut v: u32 = 0;
    for &b in s {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add((b - b'0') as u32)?;
    }
    Some(v)
}

fn parse_progress(s: &[u8]) -> Option<Option<u8>> {
    if s == b"-1" {
        return Some(None);
    }
    let val = parse_u32_dec(s)?;
    let clamped = if val > 100 { 100 } else { val as u8 };
    Some(Some(clamped))
}

fn parse_color_argb(s: &[u8]) -> Option<Option<[u8; 4]>> {
    if s.is_empty() || s == b"0" {
        return Some(None);
    }
    let rgb = parse_u32_hex(s)?;
    if rgb == 0 {
        return Some(None);
    }
    Some(Some([
        0xFF,
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
    ]))
}

fn sanitize_pkg(raw: &[u8]) -> CStringBuf<64> {
    if raw.is_empty() {
        return CStringBuf::from_bytes_utf8(DEFAULT_BRIDGE_PKG);
    }
    // Trim trailing whitespace/CR/LF and keep only valid package characters.
    let mut end = raw.len();
    while end > 0 && (raw[end - 1] == b'\r' || raw[end - 1] == b'\n' || raw[end - 1] == b' ') {
        end -= 1;
    }
    let trimmed = &raw[..end];
    if trimmed.is_empty()
        || !trimmed
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
    {
        return CStringBuf::from_bytes_utf8(DEFAULT_BRIDGE_PKG);
    }
    CStringBuf::from_bytes_utf8(trimmed)
}

fn next_field<'a>(rest: &mut &'a [u8]) -> Option<&'a [u8]> {
    if rest.is_empty() {
        return None;
    }
    let mut i = 0;
    while i < rest.len() {
        if rest[i] == b'|' {
            let field = &rest[..i];
            *rest = &rest[i + 1..];
            return Some(field);
        }
        i += 1;
    }
    let field = *rest;
    *rest = &[];
    Some(field)
}

fn split_three_lines(body: &[u8]) -> (&[u8], &[u8], &[u8]) {
    let mut lines: [&[u8]; 3] = [&[], &[], &[]];
    let mut line_idx = 0;
    let mut start = 0;
    let mut i = 0;
    while i < body.len() && line_idx < 2 {
        if body[i] == b'\n' {
            let mut end = i;
            if end > start && body[end - 1] == b'\r' {
                end -= 1;
            }
            lines[line_idx] = &body[start..end];
            line_idx += 1;
            start = i + 1;
        }
        i += 1;
    }
    if start <= body.len() {
        let mut end = body.len();
        while end > start && (body[end - 1] == b'\r' || body[end - 1] == b'\n') {
            end -= 1;
        }
        lines[line_idx] = &body[start..end];
    }
    (lines[0], lines[1], lines[2])
}

/// Parses an LF1 header (`title`) and UTF-8 body (`text`) into a structured command.
pub fn parse_lf1(header: &[u8], body: &[u8]) -> Option<Lf1Command> {
    if !is_lf1_header(header) {
        return None;
    }
    let mut rest = &header[4..];
    let op = next_field(&mut rest)?;
    match op {
        b"U" => {
            let uid = parse_u32_hex(next_field(&mut rest)?)?;
            let seq = parse_u32_dec(next_field(&mut rest)?)?;
            let style_raw = parse_u32_dec(next_field(&mut rest)?)?;
            // Only styles 3 and 4 trigger the watchface systray focus capsule on Band 10 Pro.
            let style = match style_raw {
                3 => 3,
                4 => 4,
                _ => 4,
            };
            let progress = parse_progress(next_field(&mut rest)?)?;
            let progress_color = parse_color_argb(next_field(&mut rest)?)?;
            let pkg_raw = next_field(&mut rest).unwrap_or(DEFAULT_BRIDGE_PKG);
            let src_pkg = sanitize_pkg(pkg_raw);

            let (l1, l2, l3) = split_three_lines(body);
            let title_slice = if l1.is_empty() { b"Live" as &[u8] } else { l1 };
            let content_slice = if l2.is_empty() { title_slice } else { l2 };

            Some(Lf1Command::Update(FocusUpdateCmd {
                uid,
                sequence: if seq == 0 { 1 } else { seq },
                style,
                progress,
                progress_color,
                src_pkg,
                title: CStringBuf::from_bytes_utf8(title_slice),
                content: CStringBuf::from_bytes_utf8(content_slice),
                // Firmware draw_focusv1_message_page unconditionally reads desc->chars[0],
                // so empty CStringBuf ("") is always valid and non-NULL.
                desc: CStringBuf::from_bytes_utf8(l3),
            }))
        }
        b"D" => {
            let uid = parse_u32_hex(next_field(&mut rest)?)?;
            let pkg_raw = next_field(&mut rest).unwrap_or(DEFAULT_BRIDGE_PKG);
            let src_pkg = sanitize_pkg(pkg_raw);
            Some(Lf1Command::Dismiss(FocusDismissCmd { uid, src_pkg }))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_update_with_chinese_utf8_and_progress() {
        let hdr = b"LF1|U|1a2b3c4d|7|4|65|1677ff|com.sankuai.meituan";
        let body = "预计5分钟送达\n美团外卖 · 麦当劳\n骑手距您300米".as_bytes();
        let cmd = parse_lf1(hdr, body).expect("valid LF1 update");
        match cmd {
            Lf1Command::Update(u) => {
                assert_eq!(u.uid, 0x1a2b_3c4d);
                assert_eq!(u.sequence, 7);
                assert_eq!(u.style, 4);
                assert_eq!(u.progress, Some(65));
                assert_eq!(u.progress_color, Some([0xFF, 0x16, 0x77, 0xFF]));
                assert_eq!(u.src_pkg.as_bytes(), b"com.sankuai.meituan");
                assert_eq!(u.title.as_bytes(), "预计5分钟送达".as_bytes());
                assert_eq!(u.content.as_bytes(), "美团外卖 · 麦当劳".as_bytes());
                assert_eq!(u.desc.as_bytes(), "骑手距您300米".as_bytes());
            }
            _ => panic!("expected update"),
        }
    }

    #[test]
    fn parses_update_without_progress_and_missing_desc() {
        let hdr = b"LF1|U|ff|2|3|-1|0|com.autonavi.minimap";
        let body = "前方300米右转\n高德地图导航中".as_bytes();
        let cmd = parse_lf1(hdr, body).expect("valid LF1 update");
        match cmd {
            Lf1Command::Update(u) => {
                assert_eq!(u.uid, 0xFF);
                assert_eq!(u.sequence, 2);
                assert_eq!(u.style, 3);
                assert_eq!(u.progress, None);
                assert_eq!(u.progress_color, None);
                assert_eq!(u.src_pkg.as_bytes(), b"com.autonavi.minimap");
                assert_eq!(u.desc.as_bytes(), b"");
                assert_eq!(u.desc.bytes[0], 0);
            }
            _ => panic!("expected update"),
        }
    }

    #[test]
    fn parses_dismiss_command() {
        let hdr = b"LF1|D|1a2b3c4d|com.sankuai.meituan";
        let cmd = parse_lf1(hdr, b"dismiss").expect("valid LF1 dismiss");
        match cmd {
            Lf1Command::Dismiss(d) => {
                assert_eq!(d.uid, 0x1a2b_3c4d);
                assert_eq!(d.src_pkg.as_bytes(), b"com.sankuai.meituan");
            }
            _ => panic!("expected dismiss"),
        }
    }

    #[test]
    fn utf8_truncation_never_splits_multibyte_chars() {
        // Each Chinese character is 3 bytes. Buffer size 10 holds max 9 bytes = 3 chars.
        let s = "一二三四五".as_bytes();
        let buf = CStringBuf::<10>::from_bytes_utf8(s);
        assert_eq!(buf.len, 9);
        assert_eq!(buf.as_bytes(), "一二三".as_bytes());
        assert_eq!(buf.bytes[9], 0);

        // Buffer size 9 holds max 8 bytes -> backs off to 6 bytes = 2 chars.
        let buf2 = CStringBuf::<9>::from_bytes_utf8(s);
        assert_eq!(buf2.len, 6);
        assert_eq!(buf2.as_bytes(), "一二".as_bytes());
        assert_eq!(buf2.bytes[6], 0);
    }

    #[test]
    fn rejects_normal_notifications() {
        assert!(parse_lf1(b"WeChat", b"Hello").is_none());
        assert!(parse_lf1(b"LF1|X|123", b"").is_none());
    }
}
