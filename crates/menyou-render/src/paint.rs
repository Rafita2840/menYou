//! Icons and text on the bars, drawn with Direct2D and DirectWrite into a
//! Composition surface, only when what the bar shows changes (T09).

use std::cell::RefCell;
use std::collections::HashMap;

use menyou_core::apps::Pixels;
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::UI::Composition::{CompositionDrawingSurface, CompositionGraphicsDevice, Compositor};
use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device,
    ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorInterop,
};
use windows::core::{HSTRING, Interface, Result, w};
use windows_numerics::Matrix3x2;

/// A colour as `0xRRGGBB` and an opacity from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub rgb: u32,
    pub alpha: f32,
}

impl Color {
    pub const fn new(rgb: u32, alpha: f32) -> Self {
        Self { rgb, alpha }
    }

    fn d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: ((self.rgb >> 16) & 0xFF) as f32 / 255.0,
            g: ((self.rgb >> 8) & 0xFF) as f32 / 255.0,
            b: (self.rgb & 0xFF) as f32 / 255.0,
            a: self.alpha,
        }
    }
}

/// How text sits in its box, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// One thing to draw, in physical pixels from the bar's top left corner.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape<'a> {
    /// A filled rounded rectangle.
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: Color,
    },
    /// A bitmap added with [`Painter::add_bitmap`], scaled into the box.
    Bitmap {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        key: &'a str,
    },
    /// One line of text, centred vertically in the box.
    Text {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        text: &'a str,
        /// Font size in pixels.
        size: f32,
        weight: u16,
        align: Align,
        color: Color,
    },
}

/// Direct2D and DirectWrite for every bar: one device, the icons as bitmaps on
/// it, and text formats.
pub struct Painter {
    _d3d: ID3D11Device,
    _d2d: ID2D1Device,
    /// For making bitmaps outside a draw.
    resources: ID2D1DeviceContext,
    device: CompositionGraphicsDevice,
    dwrite: IDWriteFactory,
    family: HSTRING,
    formats: RefCell<HashMap<(u32, u16, Align), IDWriteTextFormat>>,
    bitmaps: RefCell<HashMap<String, ID2D1Bitmap1>>,
}

impl Painter {
    pub fn new(compositor: &Compositor) -> Result<Self> {
        // The software rasterizer draws a few small surfaces just as well, and keeps
        // the graphics driver out of the process (as nutch does).
        let d3d =
            create_d3d(D3D_DRIVER_TYPE_WARP).or_else(|_| create_d3d(D3D_DRIVER_TYPE_HARDWARE))?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        // SAFETY: plain factory and device creation on valid objects.
        let (d2d, resources, device, dwrite) = unsafe {
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&dxgi)?;
            let resources = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let interop: ICompositorInterop = compositor.cast()?;
            let device = interop.CreateGraphicsDevice(&d2d)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            (d2d, resources, device, dwrite)
        };
        let family = HSTRING::from(if font_exists(&dwrite, "Segoe UI Variable Text") {
            "Segoe UI Variable Text"
        } else {
            "Segoe UI"
        });
        Ok(Self {
            _d3d: d3d,
            _d2d: d2d,
            resources,
            device,
            dwrite,
            family,
            formats: RefCell::new(HashMap::new()),
            bitmaps: RefCell::new(HashMap::new()),
        })
    }

    /// A transparent surface `width` by `height` pixels.
    pub(crate) fn surface(&self, width: u32, height: u32) -> Result<CompositionDrawingSurface> {
        self.device.CreateDrawingSurface(
            Size {
                Width: width as f32,
                Height: height as f32,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
    }

    pub fn has_bitmap(&self, key: &str) -> bool {
        self.bitmaps.borrow().contains_key(key)
    }

    /// Keeps premultiplied BGRA pixels as a bitmap that [`Shape::Bitmap`] can draw.
    pub fn add_bitmap(&self, key: &str, pixels: &Pixels) -> Result<()> {
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            ..Default::default()
        };
        if pixels.data.len() < (pixels.width * pixels.height * 4) as usize {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        // SAFETY: the data holds `height` rows of `width * 4` bytes; D2D copies it.
        let bitmap = unsafe {
            self.resources.CreateBitmap(
                D2D_SIZE_U {
                    width: pixels.width,
                    height: pixels.height,
                },
                Some(pixels.data.as_ptr().cast()),
                pixels.width * 4,
                &properties,
            )?
        };
        self.bitmaps.borrow_mut().insert(key.to_owned(), bitmap);
        Ok(())
    }

    /// Lets go of the bitmaps whose keys `keep` says no to.
    pub fn retain_bitmaps(&self, mut keep: impl FnMut(&str) -> bool) {
        self.bitmaps.borrow_mut().retain(|key, _| keep(key));
    }

    /// How wide one line of text is, in pixels.
    pub fn text_width(&self, text: &str, size: f32, weight: u16) -> f32 {
        let measure = || -> Result<f32> {
            let format = self.format(size, weight, Align::Left)?;
            let text: Vec<u16> = text.encode_utf16().collect();
            // SAFETY: the text outlives the call.
            unsafe {
                let layout = self
                    .dwrite
                    .CreateTextLayout(&text, &format, 10_000.0, 1_000.0)?;
                let mut metrics = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut metrics)?;
                Ok(metrics.widthIncludingTrailingWhitespace)
            }
        };
        measure().unwrap_or(size * text.chars().count() as f32 * 0.6)
    }

    fn format(&self, size: f32, weight: u16, align: Align) -> Result<IDWriteTextFormat> {
        let key = ((size * 10.0).round() as u32, weight, align);
        if let Some(format) = self.formats.borrow().get(&key) {
            return Ok(format.clone());
        }
        // SAFETY: the strings outlive the call; DirectWrite copies them.
        let format = unsafe {
            let format = self.dwrite.CreateTextFormat(
                &self.family,
                None,
                DWRITE_FONT_WEIGHT(i32::from(weight)),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            let alignment: DWRITE_TEXT_ALIGNMENT = match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            };
            format.SetTextAlignment(alignment)?;
            format
        };
        self.formats.borrow_mut().insert(key, format.clone());
        Ok(format)
    }

    /// Clears `surface` and draws `shapes` on it.
    pub(crate) fn draw(&self, surface: &CompositionDrawingSurface, shapes: &[Shape]) -> Result<()> {
        let interop: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut offset = POINT::default();
        // SAFETY: every successful BeginDraw is paired with EndDraw.
        unsafe {
            let context: ID2D1DeviceContext = interop.BeginDraw(None, &mut offset)?;
            let drawn = self.draw_on(&context, offset, shapes);
            let ended = interop.EndDraw();
            drawn.and(ended)
        }
    }

    fn draw_on(&self, ctx: &ID2D1DeviceContext, offset: POINT, shapes: &[Shape]) -> Result<()> {
        let bitmaps = self.bitmaps.borrow();
        // SAFETY: drawing calls on a context between BeginDraw and EndDraw.
        unsafe {
            // The surface may sit anywhere in a shared atlas.
            ctx.SetTransform(&Matrix3x2::translation(offset.x as f32, offset.y as f32));
            ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            ctx.Clear(Some(&D2D1_COLOR_F::default()));
            for shape in shapes {
                match *shape {
                    Shape::Rect {
                        x,
                        y,
                        w,
                        h,
                        radius,
                        color,
                    } => {
                        let brush = ctx.CreateSolidColorBrush(&color.d2d(), None)?;
                        let rect = D2D1_ROUNDED_RECT {
                            rect: rect(x, y, w, h),
                            radiusX: radius,
                            radiusY: radius,
                        };
                        ctx.FillRoundedRectangle(&rect, &brush);
                    }
                    Shape::Bitmap { x, y, w, h, key } => {
                        if let Some(bitmap) = bitmaps.get(key) {
                            ctx.DrawBitmap(
                                bitmap,
                                Some(&rect(x, y, w, h)),
                                1.0,
                                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                                None,
                                None,
                            );
                        }
                    }
                    Shape::Text {
                        x,
                        y,
                        w,
                        h,
                        text,
                        size,
                        weight,
                        align,
                        color,
                    } => {
                        let format = self.format(size, weight, align)?;
                        let brush = ctx.CreateSolidColorBrush(&color.d2d(), None)?;
                        let text: Vec<u16> = text.encode_utf16().collect();
                        ctx.DrawText(
                            &text,
                            &format,
                            &rect(x, y, w, h),
                            &brush,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            DWRITE_MEASURING_MODE_NATURAL,
                        );
                    }
                }
            }
        }
        Ok(())
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

fn font_exists(dwrite: &IDWriteFactory, name: &str) -> bool {
    let name = HSTRING::from(name);
    // SAFETY: plain queries with valid out pointers.
    unsafe {
        let mut fonts = None;
        if dwrite.GetSystemFontCollection(&mut fonts, false).is_err() {
            return false;
        }
        let Some(fonts) = fonts else { return false };
        let mut index = 0;
        let mut exists = windows::core::BOOL::default();
        fonts.FindFamilyName(&name, &mut index, &mut exists).is_ok() && exists.as_bool()
    }
}

fn create_d3d(driver: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
    let mut device = None;
    // SAFETY: the only out pointer is valid for the call.
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
    }
    device.ok_or_else(|| windows::Win32::Foundation::E_FAIL.into())
}
