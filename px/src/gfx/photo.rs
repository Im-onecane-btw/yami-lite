// Dedicated, bounded photo sampling. The rest of the canvas stays pixel-native.
use super::{over, Img, R};

pub(super) struct Sampler<'a> {
    img: &'a Img,
    source: R,
    dst: R,
}

#[derive(Clone, Copy)]
pub(super) struct Coord(usize, usize, u32);

impl<'a> Sampler<'a> {
    pub(super) fn new(img: &'a Img, source: R, dst: R) -> Self { Self { img, source, dst } }

    fn coord(value: f64, a: i32, span: i32, o: i32, len: i32) -> Coord {
        let pos = (f64::from(a) + (value - f64::from(o)) * f64::from(span) / f64::from(len) - 0.5)
            .clamp(f64::from(a), f64::from(a + span - 1));
        let lo = pos.floor() as usize;
        Coord(lo, (lo + 1).min((a + span - 1) as usize), ((pos - lo as f64) * 256.0).round() as u32)
    }

    pub(super) fn x(&self, x: f64) -> Coord {
        Self::coord(x, self.source.x, self.source.w, self.dst.x, self.dst.w)
    }

    pub(super) fn y(&self, y: f64) -> Coord {
        Self::coord(y, self.source.y, self.source.h, self.dst.y, self.dst.h)
    }

    pub(super) fn pixel(&self, x: Coord, y: Coord) -> u32 {
        let stride = self.img.w as usize;
        let a = self.img.px[y.0 * stride + x.0];
        let b = self.img.px[y.0 * stride + x.1];
        let c = self.img.px[y.1 * stride + x.0];
        let d = self.img.px[y.1 * stride + x.1];
        if a == b && a == c && a == d { return a; }
        let w = [(256 - x.2) * (256 - y.2), x.2 * (256 - y.2), (256 - x.2) * y.2, x.2 * y.2];
        let ch = |shift: u32| {
            let values = [a, b, c, d].map(|p| (p >> shift) & 255);
            (values.into_iter().zip(w).map(|(p,k)| p*k).sum::<u32>() + 32768) >> 16
        };
        (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
    }
}

pub(super) struct Replay {
    pub source: R,
    pub dst: R,
    pub bounds: R,
    pub image: std::rc::Rc<Img>,
    pub before: Vec<u32>,
    pub after: Vec<u32>,
}

impl Replay {
    pub(super) fn render(&self, src: &[u32], (w,h): (i32,i32), dst: &mut [u32], (pw,ph): (i32,i32)) {
        let r = self.bounds;
        let ceil = |a, b| (a+b-1)/b;
        let x0 = ceil(r.x * pw, w);
        let x1 = ceil(r.right() * pw, w);
        let y0 = ceil(r.y * ph, h);
        let y1 = ceil(r.bottom() * ph, h);
        let sampler = Sampler::new(&self.image, self.source, self.dst);
        let cols: Vec<_> = (x0..x1).map(|x| sampler.x((f64::from(x)+0.5) * f64::from(w)/f64::from(pw))).collect();
        for y in y0..y1 {
            let ly = y*h/ph;
            let sy = sampler.y((f64::from(y)+0.5) * f64::from(h)/f64::from(ph));
            for (i,sx) in cols.iter().enumerate() {
                let x = x0 + i as i32;
                let lx = x*w/pw;
                let at = ((ly-r.y)*r.w + lx-r.x) as usize;
                // Respect any opaque overlay/pixel UI painted above this photo.
                if src[(ly*w+lx) as usize] == self.after[at] {
                    dst[(y*pw+x) as usize] = over(self.before[at], sampler.pixel(*sx, sy));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_photo_filters_crop_but_does_not_resample_ui_overlay() {
        let art = std::rc::Rc::new(Img { w: 3, h: 1, px: vec![0xffff0000, 0xff000000, 0xffffffff] });
        let mut pixels = vec![0; 4];
        let mut c = super::super::Canvas::new(&mut pixels, 4, 1);
        c.text_layer.enabled = true;
        c.image_photo(&art, R::new(1,0,2,1), R::new(0,0,4,1));
        c.fill(R::new(3,0,1,1), super::super::C::hex(0x00ff00));
        let txt = std::mem::take(&mut c.text_layer);
        assert_eq!(c.buf[0], 0xff000000);
        assert_eq!(c.buf[1], 0xff404040);
        let mut dst = vec![0; 12];
        txt.render(&mut super::super::Fonts::new(), c.buf, (4,1), &mut dst, (6,2));
        assert_eq!(dst[0], 0xff000000);
        assert_ne!(dst[1], dst[2]);
        assert_eq!(dst[5], 0xff00ff00);
        assert!(dst.iter().all(|p| ((p >> 16) & 255) <= ((p >> 8) & 255)));
    }
}
