//! The bar's glass: DWM's blurred host backdrop under a tint, or the tint alone when
//! Windows' transparency effects are off (T04).

use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionColorBrush, Compositor, ContainerVisual, SpriteVisual};
use windows::Win32::Foundation::{HWND, TRUE};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{Interface, Result, w};
use windows_numerics::Vector2;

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

/// The compositor for the UI thread. Create one, on the thread that pumps messages.
pub struct Renderer {
    // Keeps the thread's dispatcher queue, which the compositor needs, alive.
    _queue: DispatcherQueueController,
    compositor: Compositor,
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
        Ok(Self {
            _queue: queue,
            compositor,
        })
    }

    /// Gives `hwnd` a glass background. The window must have been created with
    /// `WS_EX_NOREDIRECTIONBITMAP`, so DWM draws only the visuals.
    pub fn attach(&self, hwnd: HWND, tint: Tint, glass: bool) -> Result<Surface> {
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
        let tint_brush = self
            .compositor
            .CreateColorBrushWithColor(tint.color(glass))?;
        let tint_visual = self.compositor.CreateSpriteVisual()?;
        tint_visual.SetRelativeSizeAdjustment(full)?;
        tint_visual.SetBrush(&tint_brush)?;
        root.Children()?.InsertAtBottom(&backdrop)?;
        root.Children()?.InsertAtTop(&tint_visual)?;
        target.SetRoot(&root)?;

        let surface = Surface {
            _target: target,
            _root: root,
            backdrop,
            _tint_visual: tint_visual,
            tint_brush,
        };
        surface.set(tint, glass)?;
        Ok(surface)
    }
}

/// One window's visuals. Dropping it detaches them.
pub struct Surface {
    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    backdrop: SpriteVisual,
    _tint_visual: SpriteVisual,
    tint_brush: CompositionColorBrush,
}

impl Surface {
    /// Switches between glass and solid, or changes the tint. Applies at the next DWM frame.
    pub fn set(&self, tint: Tint, glass: bool) -> Result<()> {
        self.backdrop.SetIsVisible(glass)?;
        self.tint_brush.SetColor(tint.color(glass))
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
