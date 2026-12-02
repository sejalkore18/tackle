//! Position AppKit's own window buttons; their actions and fullscreen behavior remain native.
use eframe::egui;
use objc2_app_kit::{NSView, NSWindowButton, NSWindowStyleMask};
use objc2_foundation::NSPoint;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

pub fn layout(frame: &eframe::Frame, ctx: &egui::Context) {
    let Ok(handle) = frame.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return;
    };
    // SAFETY: eframe owns this live NSView for the duration of this call, on the main thread.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let Some(window) = view.window() else { return };
    if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return;
    }
    let Some(content) = window.contentView() else {
        return;
    };
    let kinds = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ];
    let buttons: Vec<_> = kinds
        .into_iter()
        .filter_map(|kind| window.standardWindowButton(kind))
        .collect();
    if buttons.len() != 3 {
        return;
    }
    let spacing = (buttons[1].frame().origin.x - buttons[0].frame().origin.x).abs();
    let spacing = if (18.0..=30.0).contains(&spacing) {
        spacing
    } else {
        23.0
    };
    // Extend only the small native titlebar containers, so the moved controls retain
    // their native hit regions. Never resize the full window/content view.
    // SAFETY: the window retains these parents; no view is removed from its hierarchy.
    let Some(parent) = (unsafe { buttons[0].superview() }) else {
        return;
    };
    let mut containers = vec![parent.clone()];
    if let Some(outer) = unsafe { parent.superview() }
        && outer.frame().size.height < 80.0
    {
        containers.push(outer);
    }
    let height = f64::from(super::HEADER_HEIGHT * ctx.zoom_factor());
    for container in containers.iter().rev() {
        let mut rect = container.frame();
        if rect.size.height >= 80.0 || (rect.size.height - height).abs() < 0.25 {
            continue;
        }
        if let Some(outer) = unsafe { container.superview() } {
            rect.origin.y = if outer.isFlipped() {
                outer.bounds().origin.y
            } else {
                outer.bounds().origin.y + outer.bounds().size.height - height
            };
            rect.size.height = height;
            container.setFrame(rect);
        }
    }
    for (index, button) in buttons.iter().enumerate() {
        let rect = button.frame();
        let center_x = 16.0 + rect.size.width / 2.0 + index as f64 * spacing;
        let top = f64::from(super::NATIVE_CONTROL_CENTER_Y);
        let center_y = if content.isFlipped() {
            top
        } else {
            content.bounds().size.height - top
        };
        let Some(parent) = (unsafe { button.superview() }) else {
            continue;
        };
        let center = content.convertPoint_toView(NSPoint::new(center_x, center_y), Some(&parent));
        let origin = NSPoint::new(
            center.x - rect.size.width / 2.0,
            center.y - rect.size.height / 2.0,
        );
        if (rect.origin.x - origin.x).abs() > 0.25 || (rect.origin.y - origin.y).abs() > 0.25 {
            button.setFrameOrigin(origin);
        }
    }
    #[cfg(feature = "snapshots")]
    if std::env::var_os("TACKLE_NATIVE_CONTROLS_VERIFY").is_some()
        && !ctx.data_mut(|data| {
            data.get_temp::<bool>(egui::Id::new("native_controls_verified"))
                .unwrap_or(false)
        })
        && let Some(root) = unsafe { content.superview() }
    {
        for (index, button) in buttons.iter().enumerate() {
            let button_view: &NSView = button;
            let r = button.frame();
            let center = button.convertPoint_toView(
                NSPoint::new(r.size.width / 2.0, r.size.height / 2.0),
                Some(&content),
            );
            let top = if content.isFlipped() {
                center.y
            } else {
                content.bounds().size.height - center.y
            };
            let root_point = content.convertPoint_toView(center, Some(&root));
            let hit = root.hitTest(root_point);
            let native_hit = hit
                .as_deref()
                .is_some_and(|view| std::ptr::eq(view, button_view));
            println!(
                "native control {index}: center=({:.1}, {:.1} from top), native hit={native_hit}, hit={hit:?}",
                center.x, top
            );
            assert!((top - f64::from(super::NATIVE_CONTROL_CENTER_Y)).abs() < 0.5);
            assert!(native_hit, "native control lost its click area");
        }
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("native_controls_verified"), true));
    }
    #[cfg(feature = "snapshots")]
    if std::env::var_os("TACKLE_NATIVE_CONTROLS_VERIFY").is_some()
        && !ctx.data_mut(|data| {
            data.get_temp::<bool>(egui::Id::new("native_header_hit_verified"))
                .unwrap_or(false)
        })
        && ctx.cumulative_frame_nr() >= 6
        && let Some(action) = ctx.read_response(egui::Id::new("header_action"))
        && let Some(root) = unsafe { content.superview() }
    {
        let center = action.rect.center() * ctx.zoom_factor();
        let y = if content.isFlipped() {
            f64::from(center.y)
        } else {
            content.bounds().size.height - f64::from(center.y)
        };
        let root_point =
            content.convertPoint_toView(NSPoint::new(f64::from(center.x), y), Some(&root));
        let hit = root.hitTest(root_point);
        let app_hit = hit.as_deref().is_some_and(|hit| std::ptr::eq(hit, view));
        println!("header action still receives application input={app_hit}, hit={hit:?}");
        assert!(
            app_hit,
            "native titlebar intercepted the application header"
        );
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("native_header_hit_verified"), true));
    }
}

/// Whether macOS's Accessibility > Display > Reduce motion setting is on.
pub fn reduce_motion() -> bool {
    // NSWorkspace's shared instance is process-wide and safe to query from the
    // UI thread, which is where egui calls this.
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
