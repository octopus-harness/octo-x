#[cfg(target_os = "macos")]
mod platform {
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};
    use objc2::rc::Retained;

    #[derive(Default)]
    pub struct FocusRestorer {
        previous_app: Option<Retained<NSRunningApplication>>,
    }

    impl FocusRestorer {
        /// Captures the currently frontmost application if it is not this process.
        pub fn capture(&mut self) {
            unsafe {
                let workspace = NSWorkspace::sharedWorkspace();
                if let Some(app) = workspace.frontmostApplication() {
                    if app != NSRunningApplication::currentApplication() {
                        self.previous_app = Some(app);
                    }
                }
            }
        }

        /// Restores focus to the previously captured application, if any.
        pub fn restore(&mut self) {
            if let Some(app) = self.previous_app.take() {
                unsafe {
                    #[allow(deprecated)]
                    app.activateWithOptions(
                        NSApplicationActivationOptions::NSApplicationActivateIgnoringOtherApps,
                    );
                }
            }
        }

        /// Clears any captured application without activating it.
        pub fn clear(&mut self) {
            self.previous_app = None;
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    #[derive(Default)]
    pub struct FocusRestorer;

    impl FocusRestorer {
        pub fn capture(&mut self) {}
        pub fn restore(&mut self) {}
        pub fn clear(&mut self) {}
    }
}

pub use platform::FocusRestorer;
