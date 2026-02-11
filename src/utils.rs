use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

fn take_last_width(s: &str, max_width: usize) -> String {
    let mut width = 0;
    let mut result = Vec::new();

    for ch in s.chars().rev() {
        let w = UnicodeWidthChar::width(ch).unwrap_or(0);

        if width + w > max_width {
            break;
        }
        width += w;
        result.push(ch);
    }

    result.into_iter().rev().collect()
}

pub enum EllipsisPosition {
    Start,
    End,
}

pub fn truncate(s: &str, max_width: usize, pos: EllipsisPosition) -> String {
    let total_width = UnicodeWidthStr::width(s);

    if total_width <= max_width {
        return s.to_string();
    }

    let target_width = max_width - 3;

    match pos {
        EllipsisPosition::Start => {
            format!("...{}", take_last_width(s, target_width))
        }
        EllipsisPosition::End => {
            format!("{}...", take_last_width(s, target_width))
        }
    }
}
