//! macOS only: where the pointer is right now, inside the window.
//!
//! winit reports no cursor movement while something is being dragged over the
//! window, so a file drop has to ask AppKit for the position.

use objc2_app_kit::NSView;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

/// Pointer position in physical pixels relative to the top-left corner of the
/// window content, the same space as `WindowEvent::CursorMoved`. `None` when
/// the window has no AppKit view. The result may lie outside the window.
pub(crate) fn pointer_in_window(window: &Window) -> Option<(f64, f64)> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return None;
    };
    // SAFETY: winit hands out a valid `NSView` pointer that lives as long as
    // the window, which is borrowed for the whole call; winit only gives the
    // handle on the main thread, where AppKit views may be used.
    let view: &NSView = unsafe { appkit.ns_view.cast::<NSView>().as_ref() };
    let ns_window = view.window()?;
    // SAFETY: plain getter on a live window, on the main thread.
    let in_window = unsafe { ns_window.mouseLocationOutsideOfEventStream() };
    // winit's view is flipped (origin at the top-left), so the converted
    // point is already in the orientation `CursorMoved` uses.
    let in_view = view.convertPoint_fromView(in_window, None);
    let scale = window.scale_factor();
    Some((in_view.x * scale, in_view.y * scale))
}
