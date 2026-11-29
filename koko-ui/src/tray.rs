//! Tray icon for Windows and macOS, using the `tray-icon` crate (the tauri project's, actively maintained).
//! Left click or "Open koko" shows the window, "Quit" exits. Linux has no tray: tray-icon would need GTK and
//! libappindicator there, which is a heavy dependency for a desktop that may not even show tray icons.
//! This file only compiles on Windows and macOS, so it is checked by CI there and has not been run by hand.

use iced::futures::{channel::mpsc, SinkExt, Stream, StreamExt};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const OPEN: &str = "koko-open";
const QUIT: &str = "koko-quit";

use crate::app::Action;
use std::cell::RefCell;

thread_local! {
    /// Holds the icon alive on the main thread. Dropping it removes the icon from the tray.
    static ICON: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
}

/// A solid accent-colored disc, drawn here so no image file has to ship.
fn icon() -> Option<Icon> {
    const N: u32 = 32;
    let mut px = Vec::with_capacity((N * N * 4) as usize);
    let c = (N as f32 - 1.0) / 2.0;
    for y in 0..N {
        for x in 0..N {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let a = if d <= c - 1.0 { 255 } else { 0 };
            px.extend_from_slice(&[0xE8, 0xC8, 0x7A, a]);
        }
    }
    Icon::from_rgba(px, N, N).ok()
}

/// Must run on the main thread once the event loop is going (macOS requires that).
pub fn create() -> bool {
    let build = || -> Option<TrayIcon> {
        let menu = Menu::new();
        menu.append(&MenuItem::with_id(OPEN, "Open koko", true, None)).ok()?;
        menu.append(&MenuItem::with_id(QUIT, "Quit", true, None)).ok()?;
        TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip("koko").with_icon(icon()?).build().ok()
    };
    match build() {
        Some(t) => {
            ICON.with(|i| *i.borrow_mut() = Some(t));
            true
        }
        None => false,
    }
}

pub fn events() -> impl Stream<Item = Action> {
    iced::stream::channel(8, async move |mut out: mpsc::Sender<Action>| {
        let (tx, mut rx) = mpsc::unbounded::<Action>();
        let t1 = tx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let _ = t1.unbounded_send(Action::Open);
            }
        }));
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| match e.id.0.as_str() {
            OPEN => {
                let _ = tx.unbounded_send(Action::Open);
            }
            QUIT => {
                let _ = tx.unbounded_send(Action::Quit);
            }
            _ => {}
        })));
        while let Some(a) = rx.next().await {
            if out.send(a).await.is_err() {
                return;
            }
        }
    })
}
