//! Desktop notifications (OSC 777). Each backend returns immediately: the
//! event loop must never block on a notifier.

/// Show a desktop notification with the given title and body.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn send(title: String, body: String) {
    #[cfg(target_os = "linux")]
    std::thread::spawn(move || {
        let _ = std::process::Command::new("notify-send")
            .arg(&title)
            .arg(&body)
            .status();
    });
    #[cfg(target_os = "macos")]
    macos::send(title, body);
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let _ = (title, body);
}

/// AppleScript arguments for `osascript`: the texts travel as `argv`, never
/// spliced into the script, so quotes and backslashes in them cannot break
/// (or inject into) the script.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn osascript_args(title: &str, body: &str) -> Vec<String> {
    vec![
        "-e".into(),
        "on run argv".into(),
        "-e".into(),
        "display notification (item 2 of argv) with title (item 1 of argv)".into(),
        "-e".into(),
        "end run".into(),
        "--".into(),
        title.into(),
        body.into(),
    ]
}

/// What to do once macOS has answered the authorization request.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Delivery {
    /// Allowed: post through the notification centre.
    Native,
    /// The system refused the app itself (it reports an error rather than a
    /// user decision — e.g. an ad-hoc-signed build): use `osascript`.
    Fallback,
    /// The user turned mmterm's notifications off: stay silent.
    Suppressed,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn after_authorization(granted: bool, has_error: bool) -> Delivery {
    match (granted, has_error) {
        (true, _) => Delivery::Native,
        (false, true) => Delivery::Fallback,
        (false, false) => Delivery::Suppressed,
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::Once;

    use block2::{Block, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObject, NSObjectProtocol};
    use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability};
    use objc2_foundation::{NSBundle, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
        UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationSound,
        UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };

    pub(super) fn send(title: String, body: String) {
        // UNUserNotificationCenter needs an app bundle: it raises an exception
        // in a bare binary (`cargo run`), so those keep the osascript path.
        if in_app_bundle() {
            send_native(title, body);
        } else {
            send_osascript(title, body);
        }
    }

    fn in_app_bundle() -> bool {
        // SAFETY: plain property reads on the process's main bundle.
        unsafe { NSBundle::mainBundle().bundleIdentifier() }.is_some()
    }

    /// Fallback when the native centre is unavailable. The banner is
    /// attributed to Script Editor, which is why the native path is preferred.
    fn send_osascript(title: String, body: String) {
        std::thread::spawn(move || {
            let _ = std::process::Command::new("osascript")
                .args(super::osascript_args(&title, &body))
                .status();
        });
    }

    declare_class!(
        /// Asks the system to show banners even while mmterm is frontmost;
        /// by default macOS drops notifications for the active app.
        struct PresentDelegate;

        // SAFETY: NSObject has no subclassing requirements, the class has no
        // ivars and does not implement `Drop`.
        unsafe impl ClassType for PresentDelegate {
            type Super = NSObject;
            type Mutability = mutability::InteriorMutable;
            const NAME: &'static str = "MmtermNotificationPresentDelegate";
        }

        impl DeclaredClass for PresentDelegate {}

        unsafe impl NSObjectProtocol for PresentDelegate {}

        unsafe impl UNUserNotificationCenterDelegate for PresentDelegate {
            #[method(userNotificationCenter:willPresentNotification:withCompletionHandler:)]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                completion_handler: &Block<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                completion_handler.call((
                    UNNotificationPresentationOptions::UNNotificationPresentationOptionBanner
                        | UNNotificationPresentationOptions::UNNotificationPresentationOptionList
                        | UNNotificationPresentationOptions::UNNotificationPresentationOptionSound,
                ));
            }
        }
    );

    fn install_delegate(center: &UNUserNotificationCenter) {
        static INSTALL: Once = Once::new();
        INSTALL.call_once(|| {
            let this = PresentDelegate::alloc().set_ivars(());
            // SAFETY: plain NSObject `init` on a freshly allocated instance.
            let delegate: Retained<PresentDelegate> = unsafe { msg_send_id![super(this), init] };
            // SAFETY: the delegate implements the protocol it is installed as.
            unsafe {
                center.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*delegate)))
            };
            // The centre holds its delegate weakly; keep it for the process lifetime.
            std::mem::forget(delegate);
        });
    }

    fn send_native(title: String, body: String) {
        // SAFETY: we are inside an app bundle (checked by the caller), which
        // is the one precondition of `currentNotificationCenter`.
        let center = unsafe { UNUserNotificationCenter::currentNotificationCenter() };
        install_delegate(&center);

        // Asking again after the first answer does not prompt: the system
        // replies with the stored decision, so this doubles as the check.
        let deliver = RcBlock::new(move |granted: Bool, error: *mut NSError| {
            match super::after_authorization(granted.as_bool(), !error.is_null()) {
                super::Delivery::Native => deliver_native(&title, &body),
                super::Delivery::Fallback => {
                    // SAFETY: non-null was just checked; the system passes a valid NSError.
                    let reason = unsafe { error.as_ref() }
                        .map(|e| e.localizedDescription().to_string())
                        .unwrap_or_default();
                    log::info!("native notifications unavailable ({reason}); using osascript");
                    send_osascript(title.clone(), body.clone());
                }
                super::Delivery::Suppressed => {
                    log::info!("notification not shown: turned off for mmterm in System Settings");
                }
            }
        });
        let options = UNAuthorizationOptions::UNAuthorizationOptionAlert
            | UNAuthorizationOptions::UNAuthorizationOptionSound;
        // SAFETY: `deliver` is a valid block; the centre copies it.
        unsafe { center.requestAuthorizationWithOptions_completionHandler(options, &deliver) };
    }

    fn deliver_native(title: &str, body: &str) {
        // SAFETY: standard UserNotifications calls with valid, owned
        // arguments; every object is created and used on this thread.
        unsafe {
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(title));
            content.setBody(&NSString::from_str(body));
            content.setSound(Some(&UNNotificationSound::defaultSound()));
            let id = NSString::from_str(&next_request_id());
            let request =
                UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
            UNUserNotificationCenter::currentNotificationCenter()
                .addNotificationRequest_withCompletionHandler(&request, None);
        }
    }

    /// A distinct identifier per request: reusing one replaces the banner
    /// already on screen instead of adding a new one.
    fn next_request_id() -> String {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        format!("mmterm-{}", NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

#[cfg(test)]
#[path = "notify_test.rs"]
mod tests;
