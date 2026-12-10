//! Fenêtre `waysnap keys` : GTK4 + gtk4-layer-shell.
//!
//! - Surface layer-shell plein écran, transparente, au-dessus des fenêtres :
//!   la carte des raccourcis est centrée, un clic à côté ferme.
//! - Clavier exclusif : Échap (ou Super+F1) ferme.
//! - Une seule instance (GApplication sur le bus de session) : relancer
//!   `waysnap keys`, par exemple avec Super+F1, ferme la fenêtre ouverte.
//! - Couleurs : uniquement celles du thème GTK (@window_bg_color, currentColor).

use crate::keys::Listing;
use gtk::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::process::ExitCode;

const APP_ID: &str = "io.github.glbprod.waysnap.Keys";

const CSS: &str = "
window.waysnap-keys { background: none; }
.waysnap-card {
  background-color: @window_bg_color;
  color: @window_fg_color;
  border: 1px solid alpha(currentColor, 0.15);
  border-radius: 12px;
  padding: 24px 28px;
}
.waysnap-title { font-weight: bold; font-size: 1.3em; }
.waysnap-keycap {
  border: 1px solid alpha(currentColor, 0.35);
  border-radius: 6px;
  padding: 2px 8px;
  font-weight: bold;
}
.waysnap-dim { opacity: 0.7; }
";

fn label(text: &str, class: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    if !class.is_empty() {
        l.add_css_class(class);
    }
    l
}

fn card(listing: &Listing) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 16);
    card.add_css_class("waysnap-card");
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    card.append(&label(&listing.title, "waysnap-title"));

    if !listing.shortcuts.is_empty() {
        let grid = gtk::Grid::new();
        grid.set_row_spacing(8);
        grid.set_column_spacing(24);
        for (row, s) in (0..).zip(&listing.shortcuts) {
            let keys = label(&s.keys, "waysnap-keycap");
            keys.set_halign(gtk::Align::Start);
            grid.attach(&keys, 0, row, 1, 1);
            grid.attach(&label(&s.action, ""), 1, row, 1, 1);
        }
        card.append(&grid);
    }
    for n in &listing.notes {
        let l = label(n, "");
        l.set_wrap(true);
        l.set_max_width_chars(48);
        card.append(&l);
    }
    card.append(&label(&listing.close_hint, "waysnap-dim"));
    card
}

fn build(app: &gtk::Application, listing: &Listing) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let win = gtk::ApplicationWindow::new(app);
    win.set_title(Some(&listing.title));
    win.add_css_class("waysnap-keys");
    let card = card(listing);
    win.set_child(Some(&card));

    if gtk4_layer_shell::is_supported() {
        win.init_layer_shell();
        win.set_namespace(Some("waysnap-keys"));
        win.set_layer(Layer::Overlay);
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            win.set_anchor(edge, true);
        }
        win.set_exclusive_zone(-1); // couvre aussi les panneaux
        win.set_keyboard_mode(KeyboardMode::Exclusive);
    } else {
        // Compositeur sans layer-shell : fenêtre ordinaire, fermée quand elle
        // perd le focus.
        win.set_decorated(false);
        win.set_resizable(false);
        win.connect_is_active_notify(|w| {
            if !w.is_active() && w.is_visible() {
                w.close();
            }
        });
    }

    let keys = gtk::EventControllerKey::new();
    let w = win.clone();
    keys.connect_key_pressed(move |_, key, _, mods| {
        let super_f1 =
            key == gtk::gdk::Key::F1 && mods.contains(gtk::gdk::ModifierType::SUPER_MASK);
        if key == gtk::gdk::Key::Escape || super_f1 {
            w.close();
            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });
    win.add_controller(keys);

    // Clic hors de la carte : fermeture.
    let click = gtk::GestureClick::new();
    click.set_button(0);
    let w = win.clone();
    click.connect_pressed(move |_, _, x, y| {
        let inside = w
            .pick(x, y, gtk::PickFlags::DEFAULT)
            .is_some_and(|p| p == card || p.is_ancestor(&card));
        if !inside {
            w.close();
        }
    });
    win.add_controller(click);

    win.present();
}

/// Ouvre la fenêtre ; si une instance est déjà ouverte, la ferme.
pub fn run(listing: Listing) -> ExitCode {
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| match app.active_window() {
        Some(open) => open.close(),
        None => build(app, &listing),
    });
    // Les arguments de waysnap ne sont pas pour GTK.
    if app.run_with_args::<&str>(&[]) == gtk::glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
