use crate::portable::{App, Tick};
use anyhow::{anyhow, bail, Context, Result};
use gtk::{cairo, gdk, glib, prelude::*};
use gtk_layer_shell::{Edge, Layer, LayerShell};
use std::{cell::RefCell, rc::Rc, time::Duration};

pub fn run() -> Result<()> {
    gtk::init().map_err(|e| anyhow!("Cannot initialize the graphical desktop: {e}"))?;
    let display = gdk::Display::default().context("No graphical display")?;
    let layer_shell = gtk_layer_shell::is_supported();
    if !layer_shell && display.type_().name().contains("Wayland") {
        bail!("This Wayland compositor does not support layer shell. Use an X11 session or a compositor with layer-shell support.");
    }
    let screen = display.default_screen();
    let visual = screen
        .rgba_visual()
        .context("The desktop does not support transparent windows")?;
    let app = Rc::new(RefCell::new(App::new()?));
    let mut windows = Vec::new();
    for index in 0..display.n_monitors() {
        let Some(monitor) = display.monitor(index) else {
            continue;
        };
        let geometry = monitor.geometry();
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        window.set_title("Matr");
        window.set_decorated(false);
        window.set_app_paintable(true);
        window.set_visual(Some(&visual));
        window.set_accept_focus(false);
        window.set_focus_on_map(false);
        window.set_skip_taskbar_hint(true);
        window.set_skip_pager_hint(true);
        if layer_shell {
            window.init_layer_shell();
            window.set_layer(Layer::Bottom);
            window.set_monitor(&monitor);
            for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
                window.set_anchor(edge, true);
            }
            window.set_exclusive_zone(-1);
        } else {
            window.set_type_hint(gdk::WindowTypeHint::Desktop);
            window.set_keep_below(true);
            window.stick();
            window.move_(geometry.x(), geometry.y());
            window.resize(geometry.width(), geometry.height());
        }
        window.connect_realize(|window| {
            if let Some(gdk_window) = window.window() {
                gdk_window.input_shape_combine_region(&cairo::Region::create(), 0, 0);
            }
        });
        let state = app.clone();
        window.connect_draw(move |window, context| {
            context.set_operator(cairo::Operator::Clear);
            let _ = context.paint();
            context.set_operator(cairo::Operator::Over);
            let state = state.borrow();
            if state.shown() {
                let (width, height, pixels) = state.image();
                if let Ok(surface) = cairo::ImageSurface::create_for_data(
                    pixels.to_vec(),
                    cairo::Format::ARgb32,
                    width as i32,
                    height as i32,
                    (width * 4) as i32,
                ) {
                    let _ = context.save();
                    context.scale(
                        window.allocated_width() as f64 / width as f64,
                        window.allocated_height() as f64 / height as f64,
                    );
                    if context.set_source_surface(&surface, 0.0, 0.0).is_ok() {
                        let _ = context.paint();
                    }
                    let _ = context.restore();
                }
            }
            glib::Propagation::Proceed
        });
        window.show_all();
        windows.push(window);
    }
    if windows.is_empty() {
        bail!("No monitors were found");
    }
    glib::timeout_add_local(Duration::from_millis(16), move || {
        match app.borrow_mut().tick() {
            Ok(Tick::Idle) => {}
            Ok(Tick::Redraw) => {
                for window in &windows {
                    window.queue_draw();
                }
            }
            Ok(Tick::Quit) => {
                gtk::main_quit();
                return glib::ControlFlow::Break;
            }
            Err(error) => {
                eprintln!("Matr: {error:#}");
                gtk::main_quit();
                return glib::ControlFlow::Break;
            }
        }
        glib::ControlFlow::Continue
    });
    gtk::main();
    Ok(())
}
