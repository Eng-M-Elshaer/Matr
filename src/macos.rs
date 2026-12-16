#![allow(deprecated, unexpected_cfgs)]

use crate::portable::{App, Tick};
use anyhow::{Context, Result};
use cocoa::{
    base::{id, nil, NO, YES},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Class, Object, Sel},
    sel, sel_impl,
};
use std::{cell::RefCell, ffi::c_void, ptr};

#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowLevelForKey(key: i32) -> i32;
    fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const c_void,
        size: usize,
        release: Option<unsafe extern "C" fn(*mut c_void, *const c_void, usize)>,
    ) -> *mut c_void;
    fn CGDataProviderRelease(provider: *mut c_void);
    fn CGImageCreate(
        width: usize,
        height: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
        provider: *mut c_void,
        decode: *const f64,
        interpolate: bool,
        intent: u32,
    ) -> *mut c_void;
    fn CGImageRelease(image: *mut c_void);
    fn CGContextClearRect(context: *mut c_void, rect: NSRect);
    fn CGContextDrawImage(context: *mut c_void, rect: NSRect, image: *mut c_void);
}

struct MacState {
    app: App,
    views: Vec<id>,
    _windows: Vec<id>,
}

thread_local! {
    static STATE: RefCell<Option<MacState>> = const { RefCell::new(None) };
}

unsafe extern "C" fn release_pixels(_: *mut c_void, data: *const c_void, len: usize) {
    let slice = ptr::slice_from_raw_parts_mut(data as *mut u8, len);
    drop(Box::from_raw(slice));
}

extern "C" fn draw_view(view: &Object, _: Sel, _: NSRect) {
    STATE.with(|cell| {
        let state = cell.borrow();
        let Some(state) = state.as_ref() else { return };
        unsafe {
            let graphics: id = msg_send![class!(NSGraphicsContext), currentContext];
            let context: *mut c_void = msg_send![graphics, CGContext];
            if context.is_null() {
                return;
            }
            let bounds: NSRect = msg_send![view, bounds];
            CGContextClearRect(context, bounds);
            if !state.app.shown() {
                return;
            }
            let (width, height, pixels) = state.app.image();
            let space = CGColorSpaceCreateDeviceRGB();
            let owned = pixels.to_vec().into_boxed_slice();
            let len = owned.len();
            let data = Box::into_raw(owned) as *mut u8;
            let provider = CGDataProviderCreateWithData(
                ptr::null_mut(),
                data.cast(),
                len,
                Some(release_pixels),
            );
            if space.is_null() || provider.is_null() {
                if !space.is_null() {
                    CGColorSpaceRelease(space);
                }
                if !provider.is_null() {
                    CGDataProviderRelease(provider);
                } else {
                    release_pixels(ptr::null_mut(), data.cast(), len);
                }
                return;
            }
            let image = CGImageCreate(
                width,
                height,
                8,
                32,
                width * 4,
                space,
                2 | 0x2000,
                provider,
                ptr::null(),
                true,
                0,
            );
            if !image.is_null() {
                CGContextDrawImage(context, bounds, image);
                CGImageRelease(image);
            }
            CGDataProviderRelease(provider);
            CGColorSpaceRelease(space);
        }
    });
}

extern "C" fn timer_tick(_: &Object, _: Sel, _: id) {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let Some(state) = state.as_mut() else { return };
        match state.app.tick() {
            Ok(Tick::Idle) => {}
            Ok(Tick::Redraw) => unsafe {
                for &view in &state.views {
                    let _: () = msg_send![view, setNeedsDisplay: YES];
                }
            },
            Ok(Tick::Quit) => unsafe {
                let app: id = msg_send![class!(NSApplication), sharedApplication];
                let _: () = msg_send![app, terminate: nil];
            },
            Err(error) => unsafe {
                eprintln!("Matr: {error:#}");
                let app: id = msg_send![class!(NSApplication), sharedApplication];
                let _: () = msg_send![app, terminate: nil];
            },
        }
    });
}

unsafe fn register_classes() -> Result<(&'static Class, &'static Class)> {
    let mut view =
        ClassDecl::new("MatrRainView", class!(NSView)).context("Cannot register rain view")?;
    view.add_method(
        sel!(drawRect:),
        draw_view as extern "C" fn(&Object, Sel, NSRect),
    );
    let view = view.register();
    let mut timer =
        ClassDecl::new("MatrTimerTarget", class!(NSObject)).context("Cannot register timer")?;
    timer.add_method(sel!(tick:), timer_tick as extern "C" fn(&Object, Sel, id));
    Ok((view, timer.register()))
}

pub fn run() -> Result<()> {
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let _: bool = msg_send![app, setActivationPolicy: 1isize];
        let _: () = msg_send![app, finishLaunching];
        let (view_class, timer_class) = register_classes()?;
        let portable = App::new()?;
        let screens: id = msg_send![class!(NSScreen), screens];
        let count: usize = msg_send![screens, count];
        let mut windows = Vec::new();
        let mut views = Vec::new();
        for index in 0..count {
            let screen: id = msg_send![screens, objectAtIndex: index];
            let frame: NSRect = msg_send![screen, frame];
            let window: id = msg_send![class!(NSWindow), alloc];
            let window: id = msg_send![window, initWithContentRect: frame styleMask: 0usize backing: 2usize defer: NO];
            if window == nil {
                continue;
            }
            let _: () = msg_send![window, setReleasedWhenClosed: NO];
            let _: () = msg_send![window, setOpaque: NO];
            let clear: id = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![window, setBackgroundColor: clear];
            let _: () = msg_send![window, setIgnoresMouseEvents: YES];
            // Place the overlay above the desktop background and below desktop icons.
            let _: () = msg_send![window, setLevel: (CGWindowLevelForKey(2) + 1) as isize];
            let _: () = msg_send![window, setCollectionBehavior: ((1usize << 0) | (1usize << 4) | (1usize << 6) | (1usize << 8))];
            let bounds = NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(frame.size.width, frame.size.height),
            );
            let view: id = msg_send![view_class, alloc];
            let view: id = msg_send![view, initWithFrame: bounds];
            let _: () = msg_send![window, setContentView: view];
            let _: () = msg_send![window, orderFrontRegardless];
            let _: () = msg_send![view, release];
            windows.push(window);
            views.push(view);
        }
        if windows.is_empty() {
            anyhow::bail!("No displays were found");
        }
        STATE.with(|cell| {
            *cell.borrow_mut() = Some(MacState {
                app: portable,
                views,
                _windows: windows,
            })
        });
        let target: id = msg_send![timer_class, new];
        let _: id = msg_send![class!(NSTimer), scheduledTimerWithTimeInterval: 0.016f64 target: target
            selector: sel!(tick:) userInfo: nil repeats: YES];
        let _: () = msg_send![target, release];
        let _: () = msg_send![app, run];
    }
    Ok(())
}
