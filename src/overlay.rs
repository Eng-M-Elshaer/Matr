use anyhow::{bail, Context, Result};
use flate2::read::ZlibDecoder;
use std::{ffi::c_void, fs, io::Read, path::Path, ptr, slice};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM},
        Graphics::Gdi::{
            CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
            BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HDC, HGDIOBJ,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    DefWindowProcW(hwnd, msg, w, l)
}

pub struct Overlay {
    hwnd: HWND,
    dc: HDC,
    bitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    old_bitmap: HGDIOBJ,
    pixels: *mut u32,
    width: usize,
    height: usize,
    origin: POINT,
    source_width: usize,
    primary_width: usize,
    primary_height: usize,
    x_map: Vec<usize>,
    y_map: Vec<usize>,
    frames: Vec<Vec<u8>>,
    mask: Vec<u8>,
    colors: [u32; 256],
    frame: usize,
    pub fps: u64,
}

fn load_animation(path: &Path) -> Result<(usize, usize, u64, Vec<Vec<u8>>)> {
    let bytes = fs::read(path).context("Couldn't read the rain animation")?;
    if bytes.len() < 20 || &bytes[..4] != b"MATR" {
        bail!("Invalid rain animation");
    }
    let number =
        |offset: usize| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
    let (sw, sh, count, fps) = (number(4), number(8), number(12), number(16));
    if sw == 0
        || sh == 0
        || sw > 4096
        || sh > 4096
        || count == 0
        || count > 1000
        || fps == 0
        || fps > 60
    {
        bail!("Invalid rain animation dimensions");
    }
    let mut offset = 20;
    let mut frames = Vec::with_capacity(count);
    for _ in 0..count {
        if offset + 4 > bytes.len() {
            bail!("Incomplete rain animation");
        }
        let size = number(offset);
        offset += 4;
        if size > bytes.len() - offset {
            bail!("Incomplete rain frame");
        }
        frames.push(bytes[offset..offset + size].to_vec());
        offset += size;
    }
    Ok((sw, sh, fps as u64, frames))
}

impl Overlay {
    pub fn new(path: &Path) -> Result<Self> {
        let (sw, sh, fps, frames) = load_animation(path)?;
        unsafe {
            let _ = SetProcessDPIAware();
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            let primary_w = GetSystemMetrics(SM_CXSCREEN).max(1) as usize;
            let primary_h = GetSystemMetrics(SM_CYSCREEN).max(1) as usize;
            if width <= 0 || height <= 0 || (width as i64 * height as i64) > 100_000_000 {
                bail!("Unsupported desktop dimensions");
            }
            let progman = FindWindowW(windows::core::w!("Progman"), PCWSTR::null())
                .context("Couldn't locate the Windows desktop")?;
            let previous = GetWindow(progman, GW_HWNDPREV).unwrap_or(HWND::default());
            let instance = GetModuleHandleW(PCWSTR::null())?;
            let class_name = wide("MatrRainOverlay");
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: HINSTANCE(instance.0),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                bail!("Couldn't register the rain window");
            }
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                PCWSTR(class_name.as_ptr()),
                windows::core::w!("Matr"),
                WS_POPUP,
                x,
                y,
                width,
                height,
                progman,
                HMENU::default(),
                HINSTANCE(instance.0),
                None,
            )
            .context("Couldn't create the rain window")?;
            let dc = CreateCompatibleDC(HDC::default());
            if dc.0.is_null() {
                let _ = DestroyWindow(hwnd);
                bail!("Couldn't create a drawing surface");
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)
                .context("Couldn't create the rain bitmap")?;
            let old_bitmap = SelectObject(dc, HGDIOBJ(bitmap.0));
            let mut colors = [0u32; 256];
            for (alpha, color) in colors.iter_mut().enumerate() {
                let a = alpha as u32;
                *color = u32::from_le_bytes([
                    (245 * a / 255) as u8,
                    (232 * a / 255) as u8,
                    (215 * a / 255) as u8,
                    a as u8,
                ]);
            }
            let x_map = (0..width as usize)
                .map(|i| (i % primary_w) * sw / primary_w)
                .collect();
            let y_map = (0..height as usize)
                .map(|i| ((i % primary_h) * sh / primary_h) * sw)
                .collect();
            let mut overlay = Self {
                hwnd,
                dc,
                bitmap,
                old_bitmap,
                pixels: bits.cast(),
                width: width as usize,
                height: height as usize,
                origin: POINT { x, y },
                source_width: sw,
                primary_width: primary_w,
                primary_height: primary_h,
                x_map,
                y_map,
                frames,
                mask: vec![0; sw * sh],
                colors,
                frame: 0,
                fps: fps as u64,
            };
            overlay.draw()?;
            let after = if previous.0.is_null() {
                HWND_TOP
            } else {
                previous
            };
            SetWindowPos(
                hwnd,
                after,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
            .context("Couldn't position the rain window")?;
            Ok(overlay)
        }
    }

    pub fn change_animation(&mut self, path: &Path) -> Result<()> {
        let (sw, sh, fps, frames) = load_animation(path)?;
        self.x_map = (0..self.width)
            .map(|i| (i % self.primary_width) * sw / self.primary_width)
            .collect();
        self.y_map = (0..self.height)
            .map(|i| ((i % self.primary_height) * sh / self.primary_height) * sw)
            .collect();
        self.source_width = sw;
        self.mask = vec![0; sw * sh];
        self.frames = frames;
        self.frame = 0;
        self.fps = fps;
        self.draw()
    }

    pub fn draw(&mut self) -> Result<()> {
        ZlibDecoder::new(self.frames[self.frame].as_slice())
            .read_exact(&mut self.mask)
            .context("Couldn't decode the rain frame")?;
        self.frame = (self.frame + 1) % self.frames.len();
        unsafe {
            let pixels = slice::from_raw_parts_mut(self.pixels, self.width * self.height);
            for (row, &source) in pixels.chunks_exact_mut(self.width).zip(&self.y_map) {
                let mask_row = &self.mask[source..source + self.source_width];
                for (pixel, &x) in row.iter_mut().zip(&self.x_map) {
                    *pixel = self.colors[mask_row[x] as usize];
                }
            }
            let size = SIZE {
                cx: self.width as i32,
                cy: self.height as i32,
            };
            let zero = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: 0,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: 1,
            };
            UpdateLayeredWindow(
                self.hwnd,
                HDC::default(),
                Some(&self.origin),
                Some(&size),
                self.dc,
                Some(&zero),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .context("Couldn't display the rain layer")?;
        }
        Ok(())
    }

    pub fn show(&self, visible: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if visible { SW_SHOWNA } else { SW_HIDE });
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            SelectObject(self.dc, self.old_bitmap);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.dc);
        }
    }
}
