//! A single lexer for the editors and the clickable source listing.
use egui::{Color32, FontId, TextFormat, text::LayoutJob};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Token {
    Word,
    Number,
    Comment,
    Text,
    Other,
}

fn ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '@')
}
pub(crate) fn tokens(mut s: &str) -> impl Iterator<Item = (Token, &str)> {
    std::iter::from_fn(move || {
        let c = s.chars().next()?;
        let (kind, n) = if s.starts_with("//") || c == '#' {
            (Token::Comment, s.find('\n').unwrap_or(s.len()))
        } else if c == '"' || c == '\'' {
            let mut escaped = false;
            let mut end = s.len();
            for (i, d) in s.char_indices().skip(1) {
                if d == '\n' {
                    end = i;
                    break;
                }
                if !escaped && c == d {
                    end = i + d.len_utf8();
                    break;
                }
                escaped = !escaped && d == '\\';
            }
            (Token::Text, end)
        } else if ident(c) {
            (
                if c.is_ascii_digit() {
                    Token::Number
                } else {
                    Token::Word
                },
                s.find(|x| !ident(x)).unwrap_or(s.len()),
            )
        } else {
            (Token::Other, c.len_utf8())
        };
        let (head, rest) = s.split_at(n);
        s = rest;
        Some((kind, head))
    })
}

// Resolve GitHub line anchors when building, so edits above a definition do
// not silently send users to stale line numbers.
include!(concat!(env!("OUT_DIR"), "/builtin_lines.rs"));
pub(crate) fn builtin(name: &str) -> Option<(&'static str, usize)> {
    BUILTINS
        .iter()
        .find(|(n, _, _)| *n == name)
        .map(|(_, file, line)| (*file, *line))
}

pub(crate) fn layout(text: &str, size: f32, dark: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut start = 0;
    let mut previous = None;
    let mut offset = 0;
    for (kind, s) in tokens(text) {
        let key = match kind {
            Token::Comment => 1,
            Token::Number => 2,
            Token::Text => 3,
            Token::Word => match s {
                "fn" | "function" | "var" | "let" | "const" | "override" | "for" | "while"
                | "if" | "else" | "break" | "continue" | "return" | "true" | "false" | "end"
                | "f32" | "i32" | "bool" | "float" | "once" | "hold" | "smooth" | "linear"
                | "repeat" | "at" | "after" | "wait" | "position" => 4,
                _ if s.starts_with('@') => 5,
                _ if builtin(s).is_some() => 6,
                _ if text[offset + s.len()..].starts_with('(') => 5,
                _ => 0,
            },
            _ => 0,
        };
        if let Some(before) = previous
            && before != key
        {
            append(&mut job, &text[start..offset], size, dark, before);
            start = offset;
        }
        offset += s.len();
        previous = Some(key);
    }
    if let Some(key) = previous {
        append(&mut job, &text[start..], size, dark, key)
    }
    job
}
fn append(job: &mut LayoutJob, text: &str, size: f32, dark: bool, key: usize) {
    let palette = if dark {
        [
            0xf2f4ff, 0xaab7d4, 0xffd184, 0xadeda9, 0xc9acf8, 0x88caff, 0x74e5d4,
        ]
    } else {
        [
            0x202237, 0x566173, 0x874400, 0x1d6b30, 0x6533aa, 0x125bac, 0x056658,
        ]
    };
    let [_, r, g, b] = u32::to_be_bytes(palette[key]);
    job.append(
        text,
        0.,
        TextFormat::simple(FontId::monospace(size), Color32::from_rgb(r, g, b)),
    );
}

pub(crate) fn editor(
    ui: &egui::Ui,
    buf: &dyn egui::TextBuffer,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = layout(buf.as_str(), 14., ui.visuals().dark_mode);
    job.wrap.max_width = width;
    ui.painter().layout_job(job)
}
