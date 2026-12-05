//! The bar's background: DWM's blurred host backdrop under a tint, or the tint alone when
//! Windows' transparency effects are off (T04); or a solid colour, a gradient, or
//! nothing (T23).

use std::cell::RefCell;
use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

use windows::UI::Composition::{
    CompositionBrush, CompositionDrawingSurface, CompositionStretch, Compositor, ContainerVisual,
    SpriteVisual,
};
use windows::Win32::Foundation::{HWND, TRUE};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{Interface, Result, w};
use windows_numerics::Vector2;

use crate::paint::{Painter, Shape};

/// The colour laid over the glass, as `0xRRGGBB` plus an opacity for when the glass is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    pub rgb: u32,
    /// 0 to 1. Used only over glass; without transparency the tint is opaque.
    pub opacity: f32,
}

impl Tint {
    fn color(self, glass: bool) -> Color {
        let alpha = if glass {
            (self.opacity.clamp(0.0, 1.0) * 255.0).round() as u8
        } else {
            255
        };
        Color {
            A: alpha,
            R: (self.rgb >> 16) as u8,
            G: (self.rgb >> 8) as u8,
            B: self.rgb as u8,
        }
    }
}

/// What is drawn behind a window's content.
#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    /// Blurred desktop under a tint; the tint alone, opaque, without transparency effects.
    Glass(Tint),
    /// One colour, at the tint's opacity.
    Solid(Tint),
    /// From one colour to another, left to right or top to bottom.
    Gradient { stops: Vec<Tint>, vertical: bool },
    /// Nothing at all.
    Clear,
}

/// The compositor for the UI thread. Create one, on the thread that pumps messages.
pub struct Renderer {
    // Keeps the thread's dispatcher queue, which the compositor needs, alive.
    _queue: DispatcherQueueController,
    compositor: Compositor,
    /// Icons and text; `None` if Direct2D could not start, and the bars stay empty.
    painter: Option<Painter>,
}

impl Renderer {
    pub fn new() -> Result<Self> {
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        };
        let queue = unsafe { CreateDispatcherQueueController(options)? };
        let compositor = Compositor::new()?;
        let painter = Painter::new(&compositor)
            .inspect_err(|e| log::error!("no Direct2D, the bars will be empty: {e}"))
            .ok();
        Ok(Self {
            _queue: queue,
            compositor,
            painter,
        })
    }

    pub fn painter(&self) -> Option<&Painter> {
        self.painter.as_ref()
    }

    /// Gives `hwnd` a background. The window must have been created with
    /// `WS_EX_NOREDIRECTIONBITMAP`, so DWM draws only the visuals. `glass` is whether
    /// Windows' transparency effects are on.
    pub fn attach(&self, hwnd: HWND, fill: &Fill, glass: bool) -> Result<Surface> {
        // Lets the host backdrop brush see what is behind this window.
        let on = TRUE;
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_HOSTBACKDROPBRUSH,
                (&on as *const windows::core::BOOL).cast(),
                size_of_val(&on) as u32,
            )?;
        }
        let interop: ICompositorDesktopInterop = self.compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        let full = Vector2 { X: 1.0, Y: 1.0 };

        let root = self.compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(full)?;
        let backdrop = self.compositor.CreateSpriteVisual()?;
        backdrop.SetRelativeSizeAdjustment(full)?;
        backdrop.SetBrush(&self.compositor.CreateHostBackdropBrush()?)?;
        let tint_visual = self.compositor.CreateSpriteVisual()?;
        tint_visual.SetRelativeSizeAdjustment(full)?;
        let content = self.compositor.CreateSpriteVisual()?;
        root.Children()?.InsertAtBottom(&backdrop)?;
        root.Children()?.InsertAtTop(&tint_visual)?;
        root.Children()?.InsertAtTop(&content)?;
        target.SetRoot(&root)?;

        let surface = Surface {
            compositor: self.compositor.clone(),
            _target: target,
            _root: root,
            backdrop,
            tint_visual,
            content,
            drawing: RefCell::new(None),
            shown: RefCell::new(None),
        };
        surface.set(fill, glass)?;
        Ok(surface)
    }
}

/// One window's visuals. Dropping it detaches them.
pub struct Surface {
    compositor: Compositor,
    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    backdrop: SpriteVisual,
    /// The colour or gradient over the backdrop.
    tint_visual: SpriteVisual,
    /// What `set` last showed, so an unchanged background makes no new brush.
    shown: RefCell<Option<(Fill, bool)>>,
    /// Icons and text, over the tint.
    content: SpriteVisual,
    drawing: RefCell<Option<Drawing>>,
}

/// The surface the content is drawn on, and its size in pixels.
struct Drawing {
    surface: CompositionDrawingSurface,
    width: u32,
    height: u32,
}

impl Surface {
    /// Changes the background, or follows Windows' transparency effects (`glass`).
    /// Applies at the next DWM frame.
    pub fn set(&self, fill: &Fill, glass: bool) -> Result<()> {
        let mut shown = self.shown.borrow_mut();
        if shown
            .as_ref()
            .is_some_and(|(f, g)| f == fill && *g == glass)
        {
            return Ok(());
        }
        let c = &self.compositor;
        let brush: Option<CompositionBrush> = match fill {
            Fill::Glass(tint) => Some(c.CreateColorBrushWithColor(tint.color(glass))?.cast()?),
            Fill::Solid(tint) => Some(c.CreateColorBrushWithColor(tint.color(true))?.cast()?),
            Fill::Gradient {
                stops: colors,
                vertical,
            } => {
                let brush = c.CreateLinearGradientBrush()?;
                // Relative to the visual: (0, 0) is its top left and (1, 1) its bottom right.
                brush.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
                brush.SetEndPoint(if *vertical {
                    Vector2 { X: 0.0, Y: 1.0 }
                } else {
                    Vector2 { X: 1.0, Y: 0.0 }
                })?;
                let stops = brush.ColorStops()?;
                let last = colors.len().saturating_sub(1).max(1) as f32;
                for (i, tint) in colors.iter().enumerate() {
                    let offset = i as f32 / last;
                    stops.Append(
                        &c.CreateColorGradientStopWithOffsetAndColor(offset, tint.color(true))?,
                    )?;
                }
                Some(brush.cast()?)
            }
            Fill::Clear => None,
        };
        self.backdrop
            .SetIsVisible(glass && matches!(fill, Fill::Glass(_)))?;
        self.tint_visual.SetBrush(brush.as_ref())?;
        *shown = Some((fill.clone(), glass));
        Ok(())
    }

    /// Draws the bar's icons and text, `width` by `height` pixels. Call only when
    /// something changed: DWM keeps showing the last drawing.
    pub fn paint(
        &self,
        renderer: &Renderer,
        width: u32,
        height: u32,
        shapes: &[Shape],
    ) -> Result<()> {
        let Some(painter) = renderer.painter() else {
            return Ok(());
        };
        let (width, height) = (width.max(1), height.max(1));
        let mut drawing = self.drawing.borrow_mut();
        if drawing
            .as_ref()
            .is_none_or(|d| d.width != width || d.height != height)
        {
            let surface = painter.surface(width, height)?;
            let brush = renderer
                .compositor
                .CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(CompositionStretch::None)?;
            self.content.SetBrush(&brush)?;
            self.content.SetSize(Vector2 {
                X: width as f32,
                Y: height as f32,
            })?;
            *drawing = Some(Drawing {
                surface,
                width,
                height,
            });
        }
        let drawing = drawing.as_ref().expect("made above");
        painter.draw(&drawing.surface, shapes)
    }
}

/// Whether "Transparency effects" is on in Windows' settings (Personalization > Colors).
/// Read again on `WM_SETTINGCHANGE`.
pub fn transparency_enabled() -> bool {
    let mut value = 1u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    // Missing value: Windows' default, which is on.
    status.is_err() || value != 0
}

/// Windows' accent colour as `0xRRGGBB` (Personalization > Colors), or Windows'
/// default blue. Read again on `WM_SETTINGCHANGE`.
pub fn accent_color() -> u32 {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return 0x0078D4;
    }
    // Stored as 0xAABBGGRR.
    let (r, g, b) = (value & 0xFF, (value >> 8) & 0xFF, (value >> 16) & 0xFF);
    (r << 16) | (g << 8) | b
}
