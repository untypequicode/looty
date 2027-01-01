//! Text in and out: tables, piped files, what other people wrote.

use std::io::{IsTerminal, Read, Write};

use unicode_width::UnicodeWidthStr;

use crate::Res;

/// Prints to the standard output. A reader that stops early (`| head`) ends the command without an error.
pub fn print(text: &str) {
    let mut out = std::io::stdout().lock();
    if let Err(e) = out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        if e.kind() != std::io::ErrorKind::BrokenPipe {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }
}

pub fn line(text: &str) {
    print(&format!("{text}\n"));
}

/// Titles come from other people: without control characters, they cannot drive the terminal.
pub fn clean(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// The same for a whole text, which keeps its lines and tabs.
pub fn clean_lines(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

/// Columns aligned on their widest cell; the last one is free.
pub fn table(rows: &[Vec<String>]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let rows: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| clean(c)).collect()).collect();
    let widths: Vec<usize> = (0..columns)
        .map(|i| rows.iter().filter_map(|r| r.get(i)).map(|c| c.width()).max().unwrap_or(0))
        .collect();
    let mut out = String::new();
    for r in &rows {
        let mut text = String::new();
        for (i, cell) in r.iter().enumerate() {
            text.push_str(cell);
            text.push_str(&" ".repeat(widths[i] - cell.width() + 2));
        }
        out.push_str(text.trim_end());
        out.push('\n');
    }
    out
}

/// Text of a file, or of the standard input without a file (or with `-`).
pub fn input(file: Option<&str>) -> Res<String> {
    let bytes = match file.filter(|f| *f != "-") {
        Some(f) => std::fs::read(f).map_err(|e| format!("cannot read {f}: {e}"))?,
        None => {
            let mut stdin = std::io::stdin().lock();
            if stdin.is_terminal() {
                return Err("nothing to read: give a file, or pipe the text in".into());
            }
            let mut b = Vec::new();
            stdin.read_to_end(&mut b)?;
            b
        }
    };
    decode(&bytes)
}

/// UTF-8, or the UTF-16 that Windows PowerShell writes with `>`; line ends become `\n`.
fn decode(bytes: &[u8]) -> Res<String> {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| unit(*c)).collect();
        String::from_utf16(&units).ok().filter(|_| rest.len().is_multiple_of(2))
    };
    let text = match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    };
    let text = text.ok_or("this text is not in UTF-8")?;
    Ok(text.replace("\r\n", "\n"))
}

/// A task description is HTML; what is typed here is plain text.
pub fn paragraphs(text: &str) -> String {
    let escaped = text
        .trim()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    escaped
        .split("\n\n")
        .filter(|p| !p.trim().is_empty())
        .map(|p| format!("<p>{}</p>", p.trim().replace('\n', "<br>")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piped_text_is_read_whatever_wrote_it() {
        assert_eq!(decode("é\r\nb".as_bytes()).unwrap(), "é\nb");
        assert_eq!(decode(b"\xEF\xBB\xBFok").unwrap(), "ok");
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain("é😀\r\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode(&le).unwrap(), "é😀\n");
        assert!(decode(&[0xFF, 0xFE, 0x41]).is_err());
        assert!(decode(&[0xE9]).is_err(), "Latin-1 is refused rather than garbled");
    }

    #[test]
    fn a_title_cannot_drive_the_terminal() {
        let t = table(&[vec!["\x1b[2Jx\ny".into(), "é".into()], vec!["日本".into(), "z".into()]]);
        assert!(!t.contains('\x1b'));
        assert_eq!(t.lines().count(), 2);
        assert_eq!(clean_lines("a\x1b]0;x\x07\n\tb\u{9b}"), "a]0;x\n\tb");
    }

    #[test]
    fn columns_line_up_with_wide_characters() {
        assert_eq!(table(&[vec!["日本".into(), "a".into()], vec!["x".into(), "b".into()]]), "日本  a\nx     b\n");
    }

    #[test]
    fn a_description_is_escaped() {
        assert_eq!(paragraphs("a <b>\nc\n\n\nd & e\n"), "<p>a &lt;b&gt;<br>c</p><p>d &amp; e</p>");
        assert_eq!(paragraphs("  "), "");
    }
}
