use super::*;
use windows::core::{IUnknown, Interface};
use windows_sys::Win32::Graphics::GdiPlus::*;
pub struct Picture(*mut GpImage, Option<IUnknown>);
impl Picture {
    pub unsafe fn load(data: &[u8]) -> Self {
        let stream = SHCreateMemStream(data.as_ptr(), data.len() as u32);
        let mut img = null_mut();
        if stream.is_null() {
            return Self(img, None);
        }
        GdipLoadImageFromStream(stream, &mut img);
        Self(img, Some(IUnknown::from_raw(stream)))
    }
}
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                GdipDisposeImage(self.0);
            }
            self.1.take();
        }
    }
}
pub type Area = [i32; 4];
pub fn inside([x, y, w, h]: Area, p: (i32, i32)) -> bool {
    p.0 >= x && p.0 < x + w && p.1 >= y && p.1 < y + h
}
pub fn inset([x, y, w, h]: Area, n: i32) -> Area {
    [x + n, y + n, w - 2 * n, h - 2 * n]
}
pub fn rgb(n: u32) -> u32 {
    n.swap_bytes() >> 8
}
pub fn px(n: i32, s: f32) -> i32 {
    (n as f32 * s).round() as i32
}
pub unsafe fn font(size: i32, bold: bool) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    )
}
pub struct Canvas {
    pub dc: HDC,
    g: *mut GpGraphics,
    bmp: HBITMAP,
    prev: HGDIOBJ,
    pub scale: f32,
    fonts: Vec<(i32, bool, HFONT)>,
    pub dark: bool,
}
impl Canvas {
    pub unsafe fn new(target: HDC, w: i32, h: i32, scale: f32, dark: bool) -> Self {
        let dc = CreateCompatibleDC(target);
        let bmp = CreateCompatibleBitmap(target, w, h);
        let prev = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as _);
        let mut g = null_mut();
        GdipCreateFromHDC(dc, &mut g);
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
        Self {
            dc,
            g,
            bmp,
            prev,
            scale,
            fonts: vec![],
            dark,
        }
    }
    pub fn rect(&self, a: Area) -> RECT {
        let [x, y, w, h] = a;
        let [left, top, right, bottom] = [x, y, x + w, y + h].map(|n| px(n, self.scale));
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }
    unsafe fn path(&self, a: Area, r: i32) -> *mut GpPath {
        let mut path = null_mut();
        GdipCreatePath(0, &mut path);
        let RECT {
            left: x,
            top: y,
            right,
            bottom,
        } = self.rect(a);
        let d = px(r * 2, self.scale).min(right - x).min(bottom - y).max(1);
        for (u, v, angle) in [
            (x, y, 180.),
            (right - d, y, 270.),
            (right - d, bottom - d, 0.),
            (x, bottom - d, 90.),
        ] {
            GdipAddPathArcI(path, u, v, d, d, angle, 90.);
        }
        GdipClosePathFigure(path);
        path
    }
    pub unsafe fn fill(&self, a: Area, r: i32, color: u32) {
        if a[2] <= 0 || a[3] <= 0 {
            return;
        }
        if r == 0 {
            SetDCBrushColor(self.dc, rgb(color));
            FillRect(self.dc, &self.rect(a), GetStockObject(DC_BRUSH) as _);
            return;
        }
        let path = self.path(a, r);
        let mut b = null_mut();
        GdipCreateSolidFill(0xff000000 | color, &mut b);
        GdipFillPath(self.g, b as _, path);
        GdipDeleteBrush(b as _);
        GdipDeletePath(path);
    }
    pub unsafe fn discord(&self, a: Area, hover: bool) {
        let rect = self.rect(a);
        let mut gradient = null_mut();
        let start = PointF {
            X: rect.left as f32,
            Y: rect.top as f32,
        };
        let end = PointF {
            X: rect.right as f32,
            Y: rect.bottom as f32,
        };
        let color = if hover { 0xff444de0 } else { 0xff5865f2 };
        GdipCreateLineBrush(
            &start,
            &end,
            color,
            if hover { 0xff3926c7 } else { 0xff4934e8 },
            WrapModeTile,
            &mut gradient,
        );
        let button = self.path(a, 11);
        GdipFillPath(self.g, gradient as _, button);
        GdipDeletePath(button);
        GdipDeleteBrush(gradient as _);
        let x = (a[0] + 13) as f32;
        let y = (a[1] + 7) as f32;
        let points = [
            (1., 17.),
            (1.5, 11.),
            (4., 5.),
            (9., 3.),
            (10., 5.),
            (14., 5.),
            (15., 3.),
            (20., 5.),
            (22.5, 11.),
            (23., 17.),
            (18., 20.),
            (16., 17.),
            (19., 15.5),
            (14., 17.),
            (10., 17.),
            (5., 15.5),
            (8., 17.),
            (6., 20.),
        ]
        .map(|(i, j)| PointF {
            X: (x + i) * self.scale,
            Y: (y + j) * self.scale,
        });
        let mut brush = null_mut();
        GdipCreateSolidFill(0xffffffff, &mut brush);
        GdipFillPolygon(self.g, brush as _, points.as_ptr(), points.len() as i32, 0);
        GdipDeleteBrush(brush as _);
        GdipCreateSolidFill(color, &mut brush);
        for i in [6.5, 13.5] {
            GdipFillEllipse(
                self.g,
                brush as _,
                (x + i) * self.scale,
                (y + 9.) * self.scale,
                4. * self.scale,
                5. * self.scale,
            );
        }
        GdipDeleteBrush(brush as _);
    }
    unsafe fn cached_font(&mut self, size: i32, bold: bool) -> HFONT {
        let n = px(size, self.scale);
        let f = if let Some(row) = self.fonts.iter().find(|r| r.0 == n && r.1 == bold) {
            row.2
        } else {
            let f = font(n, bold);
            self.fonts.push((n, bold, f));
            f
        };
        f
    }
    pub unsafe fn measure(&mut self, s: &str, size: i32) -> i32 {
        let f = self.cached_font(size, true);
        let old = SelectObject(self.dc, f);
        let mut extent = std::mem::zeroed();
        let buf = wide(s);
        GetTextExtentPoint32W(self.dc, buf.as_ptr(), buf.len() as i32 - 1, &mut extent);
        SelectObject(self.dc, old);
        px(extent.cx, 1. / self.scale)
    }
    pub unsafe fn backdrop(&self, w: i32, h: i32, blur: bool) {
        let (w, h) = (px(w, self.scale), px(h, self.scale));
        if blur {
            let small = CreateCompatibleDC(self.dc);
            let bmp = CreateCompatibleBitmap(self.dc, w / 6, h / 6);
            let old = SelectObject(small, bmp);
            SetStretchBltMode(small, HALFTONE);
            StretchBlt(small, 0, 0, w / 6, h / 6, self.dc, 0, 0, w, h, SRCCOPY);
            SetStretchBltMode(self.dc, HALFTONE);
            StretchBlt(self.dc, 0, 0, w, h, small, 0, 0, w / 6, h / 6, SRCCOPY);
            SelectObject(small, old);
            DeleteObject(bmp);
            DeleteDC(small);
        }
        let mut brush = null_mut();
        GdipCreateSolidFill(if self.dark { 0x88060b14 } else { 0x45142c53 }, &mut brush);
        GdipFillRectangleI(self.g, brush as _, 0, 0, w, h);
        GdipDeleteBrush(brush as _);
    }
    pub unsafe fn text(&mut self, a: Area, s: &str, size: i32, bold: bool, color: u32, align: u32) {
        let f = self.cached_font(size, bold);
        let old = SelectObject(self.dc, f);
        SetTextColor(self.dc, rgb(color));
        DrawTextW(
            self.dc,
            wide(s).as_ptr(),
            -1,
            &mut self.rect(a),
            DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | align,
        );
        SelectObject(self.dc, old);
    }
    pub unsafe fn picture(&self, p: &Picture, a: Area, icon: Option<(i32, i32)>, cover: bool) {
        if p.0.is_null() {
            return;
        }
        let dest = self.rect(a);
        let (mut x, mut y, mut w, mut h) = (
            dest.left,
            dest.top,
            dest.right - dest.left,
            dest.bottom - dest.top,
        );
        let (sx, sy, sw, sh) = if let Some((i, row)) = icon {
            (48 * i, 48 * row, 48, 48)
        } else {
            let (mut iw, mut ih) = (0, 0);
            GdipGetImageWidth(p.0, &mut iw);
            GdipGetImageHeight(p.0, &mut ih);
            if iw == 0 || ih == 0 {
                return;
            }
            let (rw, rh) = (w as f32 / iw as f32, h as f32 / ih as f32);
            let ratio = if cover { rw.max(rh) } else { rw.min(rh) };
            let (nw, nh) = (px(iw as i32, ratio), px(ih as i32, ratio));
            x += (w - nw) / 2;
            y += (h - nh) / 2;
            w = nw;
            h = nh;
            let path = self.path(a, if a[2] > 100 { 16 } else { 8 });
            GdipSetClipPath(self.g, path, 0);
            GdipDeletePath(path);
            (0, 0, iw as i32, ih as i32)
        };
        let badge = icon.is_none() && a[2] <= 64;
        if badge {
            GdipSetInterpolationMode(self.g, InterpolationModeHighQualityBicubic);
            GdipSetPixelOffsetMode(self.g, PixelOffsetModeHalf);
        }
        GdipDrawImageRectRectI(
            self.g,
            p.0,
            x,
            y,
            w,
            h,
            sx,
            sy,
            sw,
            sh,
            2,
            null(),
            0,
            null_mut(),
        );
        if badge {
            GdipSetInterpolationMode(self.g, InterpolationModeBilinear);
            GdipSetPixelOffsetMode(self.g, PixelOffsetModeDefault);
        }
        if icon.is_none() {
            GdipResetClip(self.g);
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
            SelectObject(self.dc, self.prev);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
            for f in &self.fonts {
                DeleteObject(f.2);
            }
        }
    }
}
impl Picture {
    pub fn valid(&self) -> bool {
        !self.0.is_null()
    }
}
