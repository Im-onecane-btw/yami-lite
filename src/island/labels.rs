// Music-only fitting. Keep Hikari's pixel rasterizer, but fit painted glyph
// bounds and never cut a Unicode grapheme to make it fit.
use super::*;
use crate::font::{self, Face, Fonts};
use crate::gfx::C;
use std::{borrow::Cow, ops::Range};
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn clean(s: &str) -> Cow<'_, str> {
    if s.chars().any(char::is_control) {
        Cow::Owned(
            s.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect(),
        )
    } else {
        Cow::Borrowed(s)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Ink {
    advance: i32,
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

fn ink(f: &mut Fonts, face: Face, s: &str) -> Ink {
    let mut out = Ink::default();
    for ch in s.chars() {
        if ch == '\n' {
            continue;
        }
        if let Some(g) = f.glyph(face, ch) {
            if g.w > 0 && g.h > 0 {
                out.left = out.left.min(out.advance + g.left);
                out.right = out.right.max(out.advance + g.left + g.w);
                out.top = out.top.min(g.top);
                out.bottom = out.bottom.max(g.top + g.h);
            }
            out.advance = out.advance.saturating_add(g.adv);
        }
    }
    out
}

pub(super) fn width(f: &mut Fonts, face: Face, s: &str) -> i32 {
    let m = ink(f, face, s);
    m.advance.max(m.right) - m.left
}

pub(super) fn small_face(f: &Fonts, height: i32) -> Face {
    if f.line(PX) <= height {
        return PX;
    }
    (8..=15)
        .rev()
        .map(font::px)
        .find(|&face| f.line(face) <= height)
        .unwrap_or(font::px(8))
}

/// Return the next preferred word break or last complete cluster that fits.
/// The remainder stays intact for the final row's travel.
pub(super) fn wrap_next<'a>(f: &mut Fonts, face: Face, s: &'a str, w: i32) -> (&'a str, &'a str) {
    let s = s.trim_start();
    let mut total = Ink::default();
    let (mut last, mut word) = (0, 0);
    for (i, g) in s.grapheme_indices(true) {
        let m = ink(f, face, g);
        let r = total.right.max(total.advance + m.right);
        let l = total.left.min(total.advance + m.left);
        if r.max(total.advance + m.advance) - l > w {
            break;
        }
        total.right = r;
        total.left = l;
        total.advance += m.advance;
        if g.chars().all(char::is_whitespace) && i > 0 {
            word = i;
        }
        last = i + g.len();
    }
    if last >= s.len() {
        return (s.trim_end(), "");
    }
    let at = if word > 0 { word } else { last };
    if at == 0 {
        return ("", s);
    }
    (s[..at].trim_end(), s[at..].trim_start())
}

#[derive(Clone, Copy)]
pub(super) enum Align {
    Left,
    Center,
    Right,
}

/// Render a window of the exact painted run. While moving near an edge a
/// whole grapheme fades in/out, rather than showing slices of letters.
pub(super) fn draw(
    ui: &mut Ui,
    face: Face,
    r: R,
    s: &str,
    color: C,
    align: Align,
    offset: i32,
    active: Option<(Range<usize>, C)>,
) {
    if r.empty() || s.is_empty() {
        return;
    }
    let offset = offset.max(0);
    let m = ink(ui.f, face, s);
    let full = m.right.max(m.advance) - m.left;
    let height = m.bottom - m.top;
    if height <= 0 || height > r.h {
        return;
    }
    let spare = (r.w - full).max(0);
    let origin = r.x - m.left - offset
        + match align {
            Align::Center => spare / 2,
            Align::Right => spare,
            Align::Left => 0,
        };
    let y = r.y + (r.h - height) / 2 - m.top - ui.f.ascent(face);
    ui.cv.push_clip(r);
    if full <= r.w && offset == 0 && active.is_none() {
        ui.cv.text(ui.f, face, origin, y, s, color);
    } else {
        let stopped = offset == 0 || offset >= (full - r.w).max(0);
        let mut pen = origin;
        for (i, g) in s.grapheme_indices(true) {
            let part = ink(ui.f, face, g);
            let end = i + g.len();
            let (left, right) = (pen + part.left, pen + part.right);
            if left >= r.x && right <= r.right() && right > left {
                let c = active
                    .as_ref()
                    .filter(|(word, _)| word.start < end && word.end > i)
                    .map_or(color, |(_, ink)| *ink);
                let edge = (left - r.x).min(r.right() - right);
                let old = ui.cv.opacity;
                if !stopped {
                    ui.cv.opacity *= ((edge + 2) as f32 / 7.0).clamp(0.28, 1.0);
                }
                ui.cv.text(ui.f, face, pen, y, g, c);
                ui.cv.opacity = old;
            }
            pen += part.advance;
            if pen > r.right() + 16 {
                break;
            }
        }
    }
    ui.cv.pop_clip();
}

pub(super) fn plain(ui: &mut Ui, r: R, s: &str, color: C, align: Align) {
    let s = clean(s);
    let face = small_face(ui.f, r.h);
    draw(ui, face, r, &s, color, align, 0, None);
}

/// One pass, never an idle looping animation. Start with a readable hold; no
/// ticks are needed before the first moving frame or after the end.
pub(super) fn title_motion(start: Instant, now: Instant, overflow: i32) -> (i32, Option<Instant>) {
    if overflow <= 0 {
        return (0, None);
    }
    let lead = Duration::from_millis(620);
    let run = Duration::from_millis((u64::from(overflow as u32) * 29).clamp(1200, 18500));
    let age = now.saturating_duration_since(start);
    if age < lead {
        return (0, Some(start + lead));
    }
    let phase = age - lead;
    if phase >= run {
        return (overflow, None);
    }
    let u = phase.as_secs_f64() / run.as_secs_f64();
    let eased = if u < 0.12 {
        u * u / 0.24
    } else if u > 0.88 {
        0.88 - (1.0 - u) * (1.0 - u) / 0.24
    } else {
        u - 0.06
    };
    let dx = ((eased / 0.88) * f64::from(overflow)).round() as i32;
    (dx.clamp(0, overflow), Some(now + Duration::from_millis(33)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn island_title_travel_waits_moves_once_and_stops() {
        let now = Instant::now();
        assert_eq!(title_motion(now, now, 0), (0, None));
        assert_eq!(
            title_motion(now, now, 200),
            (0, Some(now + Duration::from_millis(620)))
        );
        let a = title_motion(now, now + Duration::from_millis(2000), 200).0;
        let b = title_motion(now, now + Duration::from_millis(4000), 200).0;
        assert!(a > 0 && a < b && b < 200);
        assert_eq!(
            title_motion(now, now + Duration::from_secs(30), 200),
            (200, None)
        );
    }

    #[test]
    fn island_title_word_wrap_leaves_the_remainder_and_whole_clusters() {
        let mut f = Fonts::new();
        let first = "Си\u{0301}ний";
        let joined = format!("{first} test 👩\u{200d}🔬 track");
        let w = width(&mut f, PX, first);
        assert_eq!(
            wrap_next(&mut f, PX, &joined, w),
            (first, "test 👩\u{200d}🔬 track")
        );
        let x = "е\u{0301}ё";
        let one = width(&mut f, PX, "е\u{0301}");
        assert_eq!(wrap_next(&mut f, PX, x, one), ("е\u{0301}", "ё"));
    }
}
