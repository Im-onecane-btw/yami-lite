// Native R5.1 media tiles, rendered by the same pixel canvas and MPRIS actions as
// the unchanged classic island. No fabricated art, audio or playback state.
use super::*;
use crate::gfx::C;

pub(super) const STYLES: &[(&str, &str)] = &[
    ("classic", "Classic"),
    ("pixel", "Pixel"),
    ("cover", "Cover"),
    ("expressive", "Expressive"),
    ("minimal", "Minimal"),
    ("lyrics", "Lyrics"),
];
const FLAGS: &[(&str, &str, &str)] = &[
    ("without_cover", "Обложка", "Cover art"),
    ("without_artist", "Исполнитель", "Artist"),
    ("without_seek", "Перемотка", "Seek"),
    ("without_viz", "Визуализатор", "Visualizer"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Classic,
    Pixel,
    Cover,
    Expressive,
    Minimal,
    Lyrics,
}

fn style(tile: Option<&ITile>) -> Style {
    if tile.is_some_and(|t| t.kind == "lyrics") {
        return Style::Lyrics;
    }
    match tile
        .and_then(|t| t.opts.iter().find(|x| is_style(x)))
        .map(String::as_str)
    {
        Some("pixel") => Style::Pixel,
        Some("cover") => Style::Cover,
        Some("expressive") => Style::Expressive,
        Some("minimal") => Style::Minimal,
        Some("lyrics") => Style::Lyrics,
        _ => Style::Classic,
    }
}

pub(super) fn is_style(opt: &str) -> bool {
    STYLES.iter().any(|(id, _)| id == &opt)
}

pub(super) fn validate(t: &mut ITile) {
    let mut seen_style = false;
    let mut seen = std::collections::HashSet::new();
    t.opts.retain(|x| {
        let on = if is_style(x) && t.kind == "music" {
            !std::mem::replace(&mut seen_style, true)
        } else {
            FLAGS.iter().any(|(id, _, _)| id == x)
        };
        on && seen.insert(x.clone())
    });
}

fn enabled(t: Option<&ITile>, flag: &str) -> bool {
    t.is_none_or(|t| !t.opts.iter().any(|x| x == flag))
}

pub(super) fn needs_viz(tile: Option<&ITile>) -> bool {
    matches!(style(tile), Style::Pixel | Style::Expressive) && enabled(tile, "without_viz")
}

pub(super) fn wants_lyrics(tile: Option<&ITile>) -> bool {
    style(tile) == Style::Lyrics
}

#[derive(Clone, Copy)]
struct Layout {
    body: R,
    viz: Option<R>,
    time: Option<R>,
    seek: Option<R>,
    buttons: R,
}

fn layout(b: R, seek: bool, viz: bool, v: Style) -> Layout {
    let slim = b.h < 106;
    let inline = v == Style::Minimal && b.w >= 175 && b.h < 120;
    let bh = if slim { 18 } else { 23 };
    let mut end = b.bottom();
    let buttons = if inline {
        R::new(b.right() - 73, b.y + (b.h.min(62) - bh) / 2, 73, bh)
    } else {
        end -= bh;
        R::new(b.x, end, b.w, bh)
    };
    let track = (seek && b.w >= 64 && b.h >= 63).then(|| {
        end -= if inline { 14 } else { 17 };
        R::new(b.x + 1, end, b.w - 2, 13)
    });
    let time = (track.is_some() && b.w >= 109 && b.h >= 112).then(|| {
        end -= 16;
        R::new(b.x, end, b.w, 14)
    });
    let plot = (viz && (end - b.y) >= 57).then(|| {
        let room = end - b.y;
        let ph = if v == Style::Expressive && room >= 86 {
            (room * 2 / 7).clamp(26, 38)
        } else {
            (room / 4).clamp(13, 26)
        };
        end -= ph + 4;
        R::new(b.x, end, b.w, ph)
    });
    let body_w = if inline { buttons.x - b.x - 6 } else { b.w };
    Layout {
        body: R::new(b.x, b.y, body_w, (end - 4 - b.y).max(1)),
        viz: plot, time, seek: track, buttons,
    }
}

/// Compute the crop against the original aspect ratio. Very small sources stay
/// near their original size, centered on the existing neutral tile background.
fn photo_crop(img: &crate::gfx::Img, r: R) -> (R,R) {
    let (sw,sh) = (img.w.max(1), img.h.max(1));
    let max_zoom = if sw.min(sh) < 112 { 1.35 } else { 2.0 };
    let k = (f64::from(r.w)/f64::from(sw)).max(f64::from(r.h)/f64::from(sh));
    if k > max_zoom {
        let k = (f64::from(r.w)/f64::from(sw)).min(f64::from(r.h)/f64::from(sh)).min(max_zoom);
        let (w,h) = (((f64::from(sw)*k).round() as i32).max(1), ((f64::from(sh)*k).round() as i32).max(1));
        return (R::new(0,0,sw,sh), R::new(r.x+(r.w-w)/2,r.y+(r.h-h)/2,w,h));
    }
    let w = ((f64::from(r.w)/k).round() as i32).clamp(1,sw);
    let h = ((f64::from(r.h)/k).round() as i32).clamp(1,sh);
    (R::new((sw-w)/2, (sh-h)/2,w,h), r)
}

fn remap_crop(source: R, full: (i32,i32), level: (i32,i32)) -> R {
    let x = source.x*level.0/full.0;
    let y = source.y*level.1/full.1;
    let right = (source.right()*level.0 + full.0-1)/full.0;
    let bottom = (source.bottom()*level.1 + full.1-1)/full.1;
    R::new(x,y,right-x,bottom-y)
}

fn cover(ui: &mut Ui, st: &State, r: R, pixel: bool) {
    if r.w < 6 || r.h < 6 { return; }
    let t = ui.t;
    ui.cv.fill(r, t.code_bg);
    if pixel {
        if let Some(art) = st.art.get(&st.media.art).and_then(|x| x.as_ref()) {
            let edge = r.w.max(r.h);
            ui.cv.push_clip(r);
            ui.cv.image_scaled(art, R::new(r.x+(r.w-edge)/2,r.cy()-edge/2,edge,edge), 1.0);
            ui.cv.pop_clip();
            return;
        }
    } else if let Some(photo) = st.art_photo.get(&st.media.art) {
        let (source,target) = photo_crop(photo,r);
        // At fractional scale leave room for a higher density pass, rather
        // than picking an undersized logical texture and scaling it again.
        let density = if ui.cv.text_layer.enabled { 2 } else { 1 };
        let (image,crop) = st.art_photo_lods.get(&st.media.art).into_iter().flatten()
            .map(|m| (m,remap_crop(source,(photo.w,photo.h),(m.w,m.h))))
            .filter(|(_,q)| q.w >= target.w*density && q.h >= target.h*density)
            .last().unwrap_or((photo,source));
        ui.cv.image_photo(image,crop,target);
        return;
    }
    ui.cv.icon_in("music", r, (r.w.min(r.h)/22).clamp(1,3), t.text_faint);
}

fn cover_metadata(ui: &mut Ui, st: &State, r: R, artist: bool, animate: bool) {
    if r.h < 17 || r.w < 24 { return; }
    let line = ui.f.line(labels::small_face(ui.f, r.h / 2)).max(14);
    let compact = r.h < 58;
    let text_h = (if compact { 1 + i32::from(artist && r.h >= 37) }
        else { 2 + i32::from(artist) }) * line;
    let text_h = text_h.min(r.h-2);
    let y = r.bottom()-text_h-2;
    let ink = C::hex(0xfff5f5);
    let sub = C::hex(0xe5d3d8);
    let scrim = C::hex(0x100d12);
    let top = (y - 13).max(r.y);
    if y > top {
        for py in top..y {
            let k = (py-top) as f32 / (y-top) as f32;
            ui.cv.fill(R::new(r.x,py,r.w,1), scrim.alpha(0.84*k));
        }
    }
    ui.cv.fill(R::new(r.x,y,r.w,r.bottom()-y),scrim.alpha(0.87));
    metadata(ui,st,R::new(r.x+7,y+1,r.w-14,text_h), Meta {
        artist, rows: 2, prominent: false, animate, colors:(ink,sub), align:labels::Align::Left,
    });
}

fn progress(st: &State) -> f32 {
    st.seek
        .unwrap_or_else(|| (st.media.now_pos() / st.media.length.max(0.001)) as f32)
        .clamp(0.0, 1.0)
}

fn seek_draw(ui: &mut Ui, st: &State, r: R, v: Style) {
    let t = ui.t;
    match v {
        Style::Pixel => {
            ui.cv.gauge(
                R::new(r.x, r.y + 4, r.w, 6),
                (r.w / 8).max(3),
                progress(st),
                t.red,
                t.border,
                2,
            );
            ui.zone(r, Act::MediaSeek, Cur::Pointer);
        }
        Style::Expressive => {
            // A static pixel-shaped seek track, not a fake audio visualizer.
            let k = (r.w as f32 * progress(st)) as i32;
            for x in (0..r.w).step_by(4) {
                let h = [4, 6, 8, 10, 8, 6, 4, 2][((x / 4) % 8) as usize];
                ui.cv.fill(
                    R::new(r.x + x, r.cy() - h / 2, (r.w - x).min(2), h),
                    if x <= k { t.red } else { t.border },
                );
            }
            let x = r.x + k.clamp(0, (r.w - 2).max(0));
            ui.cv.fill(R::new(x, r.y + 1, 2, r.h - 2), t.text_hi);
            ui.zone(r, Act::MediaSeek, Cur::Pointer);
        }
        _ => crate::widgets::seek_bar(ui, st, r, t.red, false),
    }
}

fn playback(ui: &mut Ui, st: &State, r: R, v: Style) {
    let m = &st.media;
    let connected = !m.inst.is_empty();
    let side = if r.w >= 142 {
        30
    } else {
        ((r.w - 8) / 3).clamp(14, 25)
    };
    let equal = side * 3 + 8;
    let x = r.x + (r.w - equal) / 2;
    for (i, (icon, a)) in [
        ("prev", Act::MediaPrev),
        (if m.playing() { "pause" } else { "play" }, Act::MediaPlay),
        ("next", Act::MediaNext),
    ]
    .into_iter()
    .enumerate()
    {
        let r = R::new(x + i as i32 * (side + 4), r.y, side, r.h);
        let tone = if i == 1 && v != Style::Minimal {
            Tone::Primary
        } else {
            Tone::Ghost
        };
        ui.button(r, "", icon, tone, false, connected, a);
    }
}

struct Meta {
    artist: bool,
    rows: i32,
    prominent: bool,
    animate: bool,
    colors: (C,C),
    align: labels::Align,
}

fn metadata(ui: &mut Ui, st: &State, r: R, m: Meta) {
    if r.h < 13 || r.w < 18 { return; }
    let title = labels::clean(if st.media.title.trim().is_empty() { crate::i18n::tr("тишина") }
        else { &st.media.title });
    let artist = labels::clean(if st.media.artist.trim().is_empty() { &st.media.player }
        else { &st.media.artist });
    let sub_face = labels::small_face(ui.f,(r.h/2).min(16).max(12));
    let sub = ui.f.line(sub_face).max(13)+1;
    let title_face = if m.prominent && r.h >= 52 && r.w >= 105
        && labels::width(ui.f,PX24,&title) <= r.w*2 { PX24 }
        else { labels::small_face(ui.f,r.h.min(23)-1) };
    let line = ui.f.line(title_face)+2;
    let has_artist = m.artist && !artist.trim().is_empty() && r.h >= line + sub;
    let cap = ((r.h-if has_artist { sub } else { 0 })/line).clamp(1,m.rows.max(1));
    let mut rest = title.as_ref();
    let mut y = r.y;
    for i in 0..cap {
        let last = i+1 == cap;
        let (part,after) = if last { (rest,"") }
            else { labels::wrap_next(ui.f,title_face,rest,r.w) };
        let part = if part.is_empty() { rest } else { part };
        let dx = if m.animate && (last || part==rest) {
            title_offset(st,labels::width(ui.f,title_face,part)-r.w,false)
        } else { 0 };
        labels::draw(ui,title_face,R::new(r.x,y,r.w,line.min(r.bottom()-y)),part,m.colors.0,m.align,dx,None);
        y += line;
        if after.is_empty() || part==rest { break; }
        rest = after;
    }
    if has_artist && y + sub <= r.bottom() {
        labels::draw(ui,sub_face,R::new(r.x,y,r.w,sub),&artist,m.colors.1,m.align,0,None);
    }
}

fn lyric_widget(ui: &mut Ui, st: &State, r: R, animate: bool) {
    let t = ui.t;
    let hint_h = ui.f.line(labels::small_face(ui.f,16)).max(14)+2;
    let Some(frame) = lyric_frame(st) else {
        let hint = crate::tf!("Нет синхронного текста", "No timed lyrics");
        if r.h >= 43 && !st.media.title.trim().is_empty() {
            let top = (r.h - 2*hint_h).max(hint_h)/2;
            metadata(ui,st,R::new(r.x,r.y+top,r.w,(r.h-top-hint_h).max(hint_h)),Meta {
                artist:true,rows:2,prominent:false,animate,colors:(t.text_hi,t.text_dim),align:labels::Align::Center,
            });
            labels::plain(ui,R::new(r.x,r.bottom()-hint_h,r.w,hint_h),&hint,t.text_faint,labels::Align::Center);
        } else {
            labels::plain(ui,r,&hint,t.text_dim,labels::Align::Center);
        }
        return;
    };
    let quality_h = if r.h >= hint_h*3 { hint_h } else { 0 };
    let main = R::new(r.x,r.y,r.w,r.h-quality_h);
    let face = if main.h >= 44 && r.w >= 174 { PX24 } else { labels::small_face(ui.f,main.h) };
    let moving = paint_lyric(ui,st,face,main,&frame,false);
    if animate && moving { st.island.panel_lyric_scroll.set(true); }
    if quality_h > 0 {
        let text = if frame.exact_words() {
            crate::tf!("Enhanced LRC · метки слов", "Enhanced LRC · word cues")
        } else if lyrics_ink(st) || lyric_mode(st) == LyricMode::Word {
            crate::tf!("LRC · слова оценочные", "LRC · estimated words")
        } else {
            crate::tf!("LRC · метки строк", "LRC · line cues")
        };
        labels::plain(ui,R::new(r.x,r.bottom()-quality_h,r.w,quality_h),&text,t.text_faint,labels::Align::Left);
    }
}

fn thumb_side(style: Style, r: R, large: bool) -> i32 {
    let (share, cap) = match style {
        Style::Minimal => (25, if large { 44 } else { 28 }),
        Style::Classic => (34, if large { 116 } else { 70 }),
        Style::Expressive => (45, if large { 99 } else { 88 }),
        Style::Pixel => (36, 58),
        _ => (36, 68),
    };
    (r.w*share/100).min(r.h).min(cap)
}

pub(super) fn signal_present(st: &State) -> bool {
    st.media.playing() && st.viz.iter().any(|v| v.is_finite() && *v >= 0.018)
}

fn shelf(ui: &mut Ui, st: &State, r: R, style: Style, art: bool, artist: bool, large: bool, animate: bool) {
    let t = ui.t;
    let (hero, rows, align) = match style {
        Style::Classic => (art && r.h >= 110 && r.w >= 85, 2, labels::Align::Left),
        Style::Pixel => (false, 2, labels::Align::Left),
        Style::Expressive => (art && !signal_present(st) && r.h >= 110 && r.w > 105, 2, labels::Align::Left),
        Style::Minimal => (false, 2, if !art { labels::Align::Center } else { labels::Align::Left }),
        _ => (false,2,labels::Align::Left),
    };
    let text = |ui: &mut Ui,r: R, prominent| metadata(ui,st,r,Meta {
        artist,rows,prominent,animate,colors:(t.text_hi,t.text_dim),align,
    });
    if hero {
        let reserve = if artist { 51 } else { 35 };
        let h = (r.h-reserve-7).clamp(25, if style==Style::Classic { (r.w*4/5).max(26) } else { r.h });
        let art_w = if style==Style::Classic { (r.w*3/4).min(h*2).max(25) } else { r.w };
        cover(ui,st,R::new(r.x+(r.w-art_w)/2,r.y,art_w,h),false);
        let label_y = r.y+h+7;
        text(ui,R::new(r.x,label_y,r.w,r.bottom()-label_y),large || style==Style::Expressive);
        return;
    }
    let side = if art { thumb_side(style,r,large) } else { 0 };
    let reserve = if artist { 45 } else { 32 };
    let y = r.y + (r.h-side.max(reserve)).max(0)/2;
    if side >= 8 { cover(ui,st,R::new(r.x,y,side,side),style==Style::Pixel); }
    let pad = if side >= 8 { side+6 } else { 0 };
    let label_x = r.x+pad;
    let label_w = r.w-pad;
    if style == Style::Expressive && label_w >= 55 && r.bottom()-y >= 25 {
        ui.cv.fill(R::new(label_x,y+1,2,12),t.red);
        text(ui,R::new(label_x+6,y,label_w-6,r.bottom()-y),large);
    } else {
        text(ui,R::new(label_x,y,label_w,r.bottom()-y),large);
    }
}

fn expressive_spectrum(ui: &mut Ui, st: &State, plot: R) {
    let t = ui.t;
    let tall = plot.h >= 25;
    let chart = if tall {
        let caption = crate::tf!("Спектр", "Spectrum");
        ui.text_in(PX, R::new(plot.x,plot.y,plot.w,14),&caption,t.text_faint);
        R::new(plot.x,plot.y+15,plot.w,plot.h-15)
    } else { plot };
    // A neutral datum/grid marks the space without fabricating wave motion.
    for y in [chart.bottom()-1, chart.cy()] {
        for x in (0..chart.w).step_by(6) {
            ui.cv.fill(R::new(chart.x+x,y,(chart.w-x).min(3),1),t.border.alpha(0.72));
        }
    }
    if !st.media.playing() || chart.h < 4 { return; }
    let n = (chart.w/7).clamp(5,28);
    let step = chart.w/n;
    for i in 0..n {
        let value = st.viz.get(st.viz.len()*i as usize/n as usize).copied().unwrap_or(0.0);
        let h = ((chart.h as f32 * value.clamp(0.0,1.0)) as i32 / 2)*2;
        if h < 2 { continue; }
        let color = if i%3 == 0 { t.text_faint } else { t.red };
        for dy in (0..h).step_by(4) {
            ui.cv.fill(R::new(chart.x+i*step+1,chart.bottom()-dy-2,(step-3).max(1),1),color);
        }
    }
}

pub(super) fn draw(ui: &mut Ui, st: &State, b: R, tile: Option<&ITile>, large: bool, animate: bool) {
    if b.w < 54 || b.h < 40 { return; }
    let stl = style(tile);
    let t = ui.t;
    let viz = needs_viz(tile) && signal_present(st);
    let seek = enabled(tile,"without_seek") && st.media.length > 0.0;
    // Minimal stays intentionally compact in a tall slot: center one complete
    // listening strip instead of putting its title and controls at opposite ends.
    let area = if stl == Style::Minimal && b.h > 116 {
        let height = (b.w/2+40).clamp(98,132).min(b.h);
        R::new(b.x,b.y+(b.h-height)/2,b.w,height)
    } else { b };
    let layout = layout(area,seek,viz,stl);
    let photo = st.art_photo.get(&st.media.art);
    let art = enabled(tile,"without_cover") && if stl == Style::Pixel {
        st.art.get(&st.media.art).is_some_and(|a| a.is_some())
    } else { photo.is_some() };
    let artist = enabled(tile,"without_artist");
    let r = layout.body;
    ui.cv.push_clip(b);
    if stl == Style::Lyrics {
        lyric_widget(ui,st,r,animate);
    } else if stl == Style::Cover && art && r.h >= 36
        && photo.is_some_and(|p| p.w.min(p.h) >= 88) {
        ui.cv.push_clip(r);
        cover(ui,st,r,false);
        cover_metadata(ui,st,r,artist,animate);
        ui.cv.pop_clip();
    } else {
        shelf(ui,st,r,stl,art,artist,large,animate);
    }
    if let Some(plot) = layout.viz {
        if stl == Style::Pixel {
            let n = (plot.w / 9).clamp(4, 24);
            let step = plot.w / n;
            for i in 0..n {
                let j = st.viz.len() * i as usize / n as usize;
                let value = if st.media.playing() {
                    st.viz.get(j).copied().unwrap_or(0.0)
                } else {
                    0.0
                };
                let height = (plot.h / 4).clamp(2, 5);
                ui.cv.gauge(
                    R::new(plot.x + i * step, plot.bottom() - 4, step - 2, 3),
                    1,
                    value,
                    t.red,
                    t.border,
                    0,
                );
                for y in 1..height {
                    ui.cv.fill(
                        R::new(plot.x + i * step, plot.bottom() - (y + 1) * 4, step - 2, 2),
                        if value >= (y as f32 / height as f32) {
                            t.red
                        } else {
                            t.border
                        },
                    );
                }
            }
        } else if plot.h >= 9 {
            expressive_spectrum(ui, st, plot);
        }
    }
    if let Some(r) = layout.time {
        let position = st
            .seek
            .map(|v| st.media.length * v as f64)
            .unwrap_or_else(|| st.media.now_pos());
        let half = (r.w - 8)/2;
        labels::plain(ui,R::new(r.x,r.y,half,r.h),&hikari_px::clock(position),t.text_dim,labels::Align::Left);
        labels::plain(ui,R::new(r.right()-half,r.y,half,r.h),&hikari_px::clock(st.media.length),t.text_faint,labels::Align::Right);
    }
    if let Some(r) = layout.seek {
        seek_draw(ui, st, r, stl);
    }
    playback(ui, st, layout.buttons, stl);
    ui.cv.pop_clip();
}

pub(super) fn gear(ui: &mut Ui, st: &State, w: R, i: usize, tile: &ITile) {
    let (x, mut y, span) = (w.x + 12, w.y + 43, w.w - 24);
    if tile.kind == "music" {
        let half = (span - 6) / 2;
        let selected = tile
            .opts
            .iter()
            .find(|s| is_style(s))
            .map_or("classic", String::as_str);
        for (at, &(id, label)) in STYLES.iter().enumerate() {
            ui.button(
                R::new(
                    x + (at as i32 % 2) * (half + 6),
                    y + (at as i32 / 2) * 27,
                    half,
                    24,
                ),
                label,
                "",
                Tone::Plain,
                id == selected,
                true,
                Act::IslOpt(i, id),
            );
        }
        y += 87;
    }
    for &(flag, ru, en) in FLAGS {
        ui.toggle(
            R::new(x, y, span, 30),
            crate::i18n::select(ru, en),
            "",
            enabled(Some(tile), flag),
            Act::IslOpt(i, flag),
        );
        y += 33;
    }
    let n0 = ui.zones.len();
    if w.bottom() - y >= 60 {
        draw(
            ui,
            st,
            R::new(x + 2, y + 5, span - 4, w.bottom() - y - 10),
            Some(tile),
            false,
            false,
        );
    }
    ui.zones.truncate(n0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_photo_level_keeps_source_crop_bounds() {
        assert_eq!(remap_crop(R::new(101,22,300,179),(500,500),(125,125)),R::new(25,5,76,46));
        assert_eq!(remap_crop(R::new(0,0,500,500),(500,500),(125,125)),R::new(0,0,125,125));
    }

    #[test]
    fn photo_keeps_aspect_center_crop_and_does_not_blow_up_small_sources() {
        let big = crate::gfx::Img { w: 480, h: 320, px: vec![] };
        let r = R::new(10,20,300,100);
        let (crop, dst) = photo_crop(&big,r);
        assert_eq!(crop, R::new(0,80,480,160));
        assert_eq!(dst,r);
        let sm = crate::gfx::Img { w: 36,h:24,px:vec![] };
        let (src,dst) = photo_crop(&sm,r);
        assert_eq!(src,R::new(0,0,36,24));
        assert_eq!(dst,R::new(135,54,49,32));
        assert!(dst.w < r.w / 4);
    }

    #[test]
    fn expressive_grows_real_spectrum_and_cover_to_fill_the_tall_tile() {
        let tall = layout(R::new(0,0,184,184),true,true,Style::Expressive);
        let graph = tall.viz.unwrap();
        assert!((30..=38).contains(&graph.h));
        assert!((73..=88).contains(&thumb_side(Style::Expressive,tall.body,false)));
        assert!(graph.bottom() <= tall.time.unwrap().y);
        assert!(tall.body.bottom() <= graph.y);
        let small = layout(R::new(0,0,80,80),true,true,Style::Expressive);
        assert!(small.viz.is_none());
        assert!(small.seek.unwrap().bottom() <= small.buttons.y);
    }

    #[test]
    fn tile_playback_and_timecode_bands_are_disjoint() {
        for (w, h) in [
            (78, 78),
            (182, 78),
            (286, 78),
            (390, 78),
            (78, 182),
            (182, 182),
            (390, 182),
            (388, 272),
        ] {
            let r = R::new(0, 0, w, h);
            for viz in [false, true] {
                let l = layout(r, true, viz, Style::Expressive);
                let y = l.viz.or(l.time).or(l.seek).unwrap_or(l.buttons);
                assert!(l.body.bottom() <= y.y);
                if let (Some(v), Some(t)) = (l.viz, l.time) {
                    assert!(v.bottom() <= t.y);
                }
                if let (Some(t), Some(s)) = (l.time, l.seek) {
                    assert!(t.bottom() <= s.y);
                }
                if let Some(s) = l.seek {
                    assert!(s.bottom() <= l.buttons.y);
                }
                assert_eq!(l.buttons.bottom(), h);
            }
        }
    }
}
