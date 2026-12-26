//! Builds the native menu bar from `ui::menu` and reports chosen commands
//! back through `ui::menu::PENDING`.

use std::sync::{Mutex, OnceLock};

use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, Sel};
use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability, sel};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags, NSMenu, NSMenuDelegate, NSMenuItem,
};
use objc2_foundation::{MainThreadMarker, NSString};
use winit::event_loop::EventLoopProxy;

use crate::ui::menu::{Item, Menu, Native, PENDING, Role, menu_bar};

/// Wakes the event loop after a menu command is queued.
static WAKE: OnceLock<Mutex<EventLoopProxy<()>>> = OnceLock::new();

declare_class!(
    /// Target of every mmterm menu item, and delegate of the menus whose
    /// shortcuts are labels only.
    struct MenuTarget;

    // SAFETY: NSObject has no subclassing requirements; the class has no
    // ivars, does not implement `Drop`, and is only used on the main thread.
    unsafe impl ClassType for MenuTarget {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "MmtermMenuTarget";
    }

    impl DeclaredClass for MenuTarget {}

    unsafe impl NSObjectProtocol for MenuTarget {}

    unsafe impl NSMenuDelegate for MenuTarget {}

    unsafe impl MenuTarget {
        #[method(mmtermMenuCommand:)]
        fn menu_command(&self, sender: &NSMenuItem) {
            // SAFETY: plain property read on the item that sent the action.
            let tag = unsafe { sender.tag() };
            if let Ok(tag) = usize::try_from(tag) {
                PENDING.push(tag);
                if let Some(proxy) = WAKE.get().and_then(|p| p.lock().ok()) {
                    let _ = proxy.send_event(());
                }
            }
        }

        /// "No item of this menu matches this key": AppKit then delivers the
        /// key press to the window, so the keyboard handler stays the single
        /// place that decides what a shortcut does. The two out-parameters
        /// (`id *target`, `SEL *action`) are never written, so they are
        /// taken as opaque pointers.
        #[method(menuHasKeyEquivalent:forEvent:target:action:)]
        fn menu_has_key_equivalent(
            &self,
            _menu: &NSMenu,
            _event: &NSEvent,
            _target: *mut std::ffi::c_void,
            _action: *mut std::ffi::c_void,
        ) -> bool {
            false
        }
    }
);

fn native_selector(native: Native) -> Sel {
    match native {
        Native::About => sel!(orderFrontStandardAboutPanel:),
        Native::Hide => sel!(hide:),
        Native::HideOthers => sel!(hideOtherApplications:),
        Native::ShowAll => sel!(unhideAllApplications:),
        Native::Minimize => sel!(performMiniaturize:),
        Native::Zoom => sel!(performZoom:),
    }
}

fn new_item(
    mtm: MainThreadMarker,
    title: &str,
    action: Option<Sel>,
    key: &str,
    modifiers: NSEventModifierFlags,
) -> Retained<NSMenuItem> {
    // SAFETY: designated initialiser with valid strings and selector.
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &NSString::from_str(title),
            action,
            &NSString::from_str(key),
        )
    };
    if !key.is_empty() {
        item.setKeyEquivalentModifierMask(modifiers);
    }
    item
}

fn build_menu(
    mtm: MainThreadMarker,
    app: &NSApplication,
    target: &MenuTarget,
    spec: &Menu,
    next_tag: &mut isize,
) -> Retained<NSMenu> {
    // SAFETY: designated initialiser with a valid title.
    let menu = unsafe { NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(spec.title)) };
    if spec.keys_are_labels {
        // SAFETY: `target` lives for the whole process (see `install`).
        unsafe { menu.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(target))) };
    }
    let cmd = NSEventModifierFlags::NSEventModifierFlagCommand;
    for item in &spec.items {
        match item {
            Item::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
            Item::Services => {
                let services = NSMenu::new(mtm);
                let entry = new_item(mtm, "Services", None, "", cmd);
                entry.setSubmenu(Some(&services));
                // SAFETY: registers a menu we own as the Services menu.
                unsafe { app.setServicesMenu(Some(&services)) };
                menu.addItem(&entry);
            }
            Item::Native {
                title,
                key,
                option,
                native,
            } => {
                let mut mods = cmd;
                if *option {
                    mods |= NSEventModifierFlags::NSEventModifierFlagOption;
                }
                // No target: the action travels the responder chain to the
                // window or the application, which implement these.
                menu.addItem(&new_item(
                    mtm,
                    title,
                    Some(native_selector(*native)),
                    key,
                    mods,
                ));
            }
            Item::Command {
                title, key, shift, ..
            } => {
                let mut mods = cmd;
                if *shift {
                    mods |= NSEventModifierFlags::NSEventModifierFlagShift;
                }
                let entry = new_item(mtm, title, Some(sel!(mmtermMenuCommand:)), key, mods);
                // SAFETY: `target` lives for the whole process and responds
                // to the selector; the tag is a plain integer.
                unsafe {
                    entry.setTarget(Some(target));
                    entry.setTag(*next_tag);
                }
                *next_tag += 1;
                menu.addItem(&entry);
            }
        }
    }
    menu
}

/// Replace the application's menu bar with mmterm's. Call once, on the main
/// thread, after the application has finished launching.
pub(crate) fn install(proxy: EventLoopProxy<()>) {
    let Some(mtm) = MainThreadMarker::new() else {
        log::warn!("menu bar not installed: not on the main thread");
        return;
    };
    if WAKE.set(Mutex::new(proxy)).is_err() {
        return; // already installed
    }
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: plain NSObject `init` on a freshly allocated instance.
    let target: Retained<MenuTarget> =
        unsafe { msg_send_id![super(mtm.alloc::<MenuTarget>().set_ivars(())), init] };

    let bar = NSMenu::new(mtm);
    let mut next_tag: isize = 0;
    for spec in menu_bar() {
        let menu = build_menu(mtm, &app, &target, &spec, &mut next_tag);
        let holder = NSMenuItem::new(mtm);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
        if spec.role == Role::Window {
            // SAFETY: registers a menu we own as the Window menu.
            unsafe { app.setWindowsMenu(Some(&menu)) };
        }
    }
    app.setMainMenu(Some(&bar));
    // SAFETY: plain property read on the menu just installed.
    let installed = unsafe { app.mainMenu() }.map_or(0, |m| unsafe { m.numberOfItems() });
    log::info!("menu bar installed: {installed} menus, {next_tag} commands");
    // Menu items hold their target weakly; keep it for the process lifetime.
    std::mem::forget(target);
}
