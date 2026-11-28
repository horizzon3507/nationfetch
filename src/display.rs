//! Terminal output: neofetch-style flag + info side by side.

use colored::Colorize;

use crate::country::Country;

const GAP: &str = "   ";

/// Print the title (`Name 🇮🇹` + dashes) followed by the info lines —
/// the plain, flagless layout.
pub fn print(country: &Country, all: &[Country]) {
    println!();
    for line in title_lines(country)
        .into_iter()
        .chain(country.info_lines(all))
    {
        println!("{line}");
    }
}

/// Print flag art on the left, the info block on the right, like
/// `neofetch`/`fastfetch`. When the art is shorter than the info it's
/// vertically centered against it.
pub fn print_side_by_side(art: &str, country: &Country, all: &[Country]) {
    let art_lines: Vec<&str> = art.lines().collect();
    // Measure each art line once; the row loop below needs the same
    // lengths again for padding.
    let art_lens: Vec<usize> = art_lines.iter().map(|l| visible_len(l)).collect();
    let art_width = art_lens.iter().copied().max().unwrap_or(0);
    let info = {
        let mut v = title_lines(country);
        v.extend(country.info_lines(all));
        v
    };

    // Center the shorter column vertically against the taller one.
    let offset = info.len().saturating_sub(art_lines.len()) / 2;
    let rows = (art_lines.len() + offset).max(info.len());
    for i in 0..rows {
        let (left, left_len) = i
            .checked_sub(offset)
            .and_then(|j| art_lines.get(j).zip(art_lens.get(j)))
            .map(|(line, len)| (*line, *len))
            .unwrap_or_default();
        let pad = art_width.saturating_sub(left_len);
        let right = info.get(i).map(String::as_str).unwrap_or_default();
        if art_width == 0 {
            println!("{right}");
        } else {
            println!("{left}{:pad$}{GAP}{right}", "", pad = pad);
        }
    }
}

fn title_lines(country: &Country) -> Vec<String> {
    let title = format!("{} {}", country.name.common, country.flag).bold();
    let dashes = "-".repeat(title_text_len(&country.name.common, &country.flag));
    vec![title.to_string(), dashes]
}

/// Title character count without color escapes; emoji count as one
/// (close enough for the dash separator).
fn title_text_len(common: &str, flag: &str) -> usize {
    common.chars().count() + 1 + flag.chars().count()
}

/// Length of a string ignoring ANSI escape sequences (`ESC[…m`).
///
/// Scans raw bytes instead of decoding every char: escape runs are
/// skipped with cheap byte compares and visible text steps over whole
/// UTF-8 characters via their leading byte.
pub fn visible_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut len = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            i += 1;
            while i < bytes.len() {
                let done = bytes[i] == b'm';
                i += 1;
                if done {
                    break;
                }
            }
        } else {
            len += 1;
            i += utf8_char_len(bytes[i]);
        }
    }
    len
}

/// Length of the UTF-8 character starting with `first`.
fn utf8_char_len(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_len_counts_plain_characters() {
        assert_eq!(visible_len(""), 0);
        assert_eq!(visible_len("hello"), 5);
        assert_eq!(visible_len("coração"), 7);
    }

    #[test]
    fn visible_len_skips_ansi_runs() {
        assert_eq!(visible_len("\x1b[1mhi\x1b[0m"), 2);
        assert_eq!(visible_len("\x1b[38;2;1;2;3mx"), 1);
        assert_eq!(visible_len("\x1b[0m\x1b[0m"), 0);
    }

    #[test]
    fn visible_len_tolerates_an_unterminated_escape() {
        assert_eq!(visible_len("ab\x1b[38;2"), 2);
    }
}
