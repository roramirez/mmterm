use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use crate::input::keybindings::Action;
use crate::startup::FatalError;
use crate::ui::statusbar;
use crate::{StartupWindowMode, TabState, session};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{CursorIcon, Fullscreen, Icon, Window, WindowId};

use super::App;

pub(crate) fn next_bell_wakeup(tabs: &[TabState], default: Instant) -> Instant {
    let now = Instant::now();
    let mut next = default;
    for tab in tabs {
        if let Some(expiry) = tab.bell_flash_until
            && expiry > now
            && expiry < next
        {
            next = expiry;
        }
    }
    next
}

/// The sooner of a scheduled wakeup and an optional second one.
pub(crate) fn earliest(next: Instant, other: Option<Instant>) -> Instant {
    other.map_or(next, |t| t.min(next))
}

impl App {
    /// Startup cannot continue: remember why and leave the event loop. `run()`
    /// in `main.rs` reports the error and exits with a non-zero status. `tabs`
    /// stays empty, which every event handler treats as "exit pending".
    fn fail_startup(&mut self, err: FatalError, event_loop: &ActiveEventLoop) {
        self.fatal_error = Some(err);
        event_loop.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
        let icon = image::load_from_memory(ICON_PNG)
            .map(|img| {
                let rgba = img.into_rgba8();
                let (w, h) = rgba.dimensions();
                Icon::from_rgba(rgba.into_raw(), w, h).ok()
            })
            .ok()
            .flatten();

        let session_path = self.session_path();
        // Load the session once up front so the saved window geometry can be
        // applied to the attributes before the window is mapped (avoids a
        // visible post-map resize); the same value seeds tab restore below.
        let saved = if self.state.config.general.restore_session {
            session::load_from(&session_path)
        } else {
            None
        };

        let mut attrs = Window::default_attributes()
            .with_title(self.state.config.window.title.clone())
            .with_window_icon(icon);
        // Request a transparent window when a sub-1.0 background opacity is set.
        // Whether it takes effect depends on the platform compositor.
        if self.state.config.window.opacity < 1.0 {
            attrs = attrs.with_transparent(true);
        }
        // A `--maximized` / `--fullscreen` flag takes precedence over the saved
        // session geometry, which in turn overrides the config window size.
        match self.startup_window {
            Some(StartupWindowMode::Fullscreen) => {
                attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
            }
            Some(StartupWindowMode::Maximized) => {
                attrs = attrs.with_maximized(true);
            }
            None => match saved.as_ref().and_then(|s| s.window_state) {
                Some(ws) if ws.fullscreen => {
                    attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
                }
                Some(ws) if ws.maximized => {
                    attrs = attrs.with_maximized(true);
                }
                Some(ws) => {
                    attrs =
                        attrs.with_inner_size(winit::dpi::LogicalSize::new(ws.width, ws.height));
                }
                None => {
                    attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(
                        self.state.config.window.width,
                        self.state.config.window.height,
                    ));
                }
            },
        }

        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(e) => return self.fail_startup(FatalError::window(e), event_loop),
        };
        window.set_cursor(CursorIcon::Text);
        let surface = match softbuffer::Context::new(window.clone())
            .and_then(|ctx| softbuffer::Surface::new(&ctx, window.clone()))
        {
            Ok(surface) => surface,
            Err(e) => return self.fail_startup(FatalError::surface(e), event_loop),
        };

        // Scale must be known before the first metrics build so the first frame renders at
        // the correct physical size (spec §5.1). App.scale is the single source; mirror into
        // the renderer for chrome math.
        self.scale = crate::dpi::Scale::new(window.scale_factor());
        self.renderer.scale = self.scale;

        let size = window.inner_size();
        let did_restore = saved
            .map(|s| self.restore_session(s, size.width, size.height))
            .unwrap_or(false);
        if !did_restore {
            self.new_tab(size.width, size.height);
        }

        // If no pane could be spawned (e.g. an invalid shell), the app has no
        // terminal to show and every per-frame handler would index an empty
        // `tabs`. Exit cleanly with a clear error instead of running broken.
        if self.state.tabs.is_empty() {
            return self.fail_startup(FatalError::NoShell, event_loop);
        }

        self.surface = Some(surface);
        self.window = Some(window.clone());
        #[cfg(target_os = "macos")]
        crate::macos_menu::install(self.proxy.clone());
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // When `tabs` is empty an exit is already pending (startup spawn failure
        // or the last pane was closed); winit may still deliver queued events.
        // Ignore them rather than indexing the empty state.
        if self.state.tabs.is_empty() {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.execute_action(Action::Quit, event_loop);
            }
            WindowEvent::Resized(size) => {
                self.handle_resize(size.width, size.height);
            }
            WindowEvent::Focused(gained) => {
                self.handle_focus_changed(gained);
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = mods;
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !self.should_swallow_key(&event) =>
            {
                self.handle_keyboard_input(event, event_loop);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.handle_cursor_moved(position.x, position.y);
            }
            WindowEvent::CursorLeft { .. } => {
                self.handle_cursor_left();
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.handle_mouse_input(state, button, event_loop);
            }
            WindowEvent::DroppedFile(path) => {
                self.handle_dropped_file(&path);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.handle_mouse_wheel(delta, event_loop);
            }
            WindowEvent::RedrawRequested => {
                self.handle_redraw_requested(event_loop);
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                // inner_size_writer intentionally ignored (`..`): winit emits a Resized
                // right after with the adjusted physical size, which drives handle_resize +
                // layout + redraw. Requesting an inner size here would double-resize (spec §5.5).
                self.handle_scale_changed(scale_factor);
            }
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _event: ()) {
        // A termination signal (SIGTERM/SIGHUP/SIGINT) was caught by the watcher
        // thread. Save the session (scope-aware, gated on restore_session) and
        // exit without prompting — an unattended shutdown must not block.
        if self.shutdown_requested.load(Ordering::Acquire) {
            self.save_session_on_shutdown();
            event_loop.exit();
            return;
        }
        self.wakeup_pending.store(false, Ordering::Release);
        self.run_menu_commands(event_loop);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.reload_theme_if_changed();
        // Rendering while PTY output is flowing is driven by wakeup() calls from
        // parser threads. Here we only need to schedule the cursor-blink tick
        // and any pending bell-flash expiry wakeup.
        let blink_dur = Duration::from_millis(self.state.config.window.cursor_blink_ms as u64);
        let elapsed = self.state.blink_last.elapsed();
        // A status bar that shows the clock is redrawn when the minute changes,
        // however long the blink interval is.
        let (minute_changed, clock_next) = self.state.clock_tick.poll(
            statusbar::uses_clock(&self.state.config.status_bar.right),
            Instant::now(),
            || statusbar::until_next_minute(&chrono::Local::now()),
        );
        let next = if elapsed >= blink_dur {
            self.request_redraw();
            Instant::now() + blink_dur
        } else {
            if minute_changed {
                self.request_redraw();
            }
            next_bell_wakeup(&self.state.tabs, Instant::now() + (blink_dur - elapsed))
        };
        event_loop.set_control_flow(ControlFlow::WaitUntil(earliest(next, clock_next)));
    }
}
