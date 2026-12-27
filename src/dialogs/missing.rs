//! Some Linux desktops have no window for choosing files. Asking for one is then answered at once
//! with nothing, faster than a person can close a window, and that is how it is noticed.

use std::future::Future;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use super::Say;
use crate::app::Shared;
use crate::AppWindow;

const TOO_FAST: Duration = Duration::from_millis(150);
const HELP: &str = "Your desktop has no window for choosing files. Install xdg-desktop-portal-gtk or zenity";

pub fn watched<T>(
    ui: &AppWindow,
    app: &Shared,
    say: impl Say,
    answer: impl Future<Output = Option<T>>,
) -> impl Future<Output = Option<T>> {
    let (ui, app, asked) = (ui.as_weak(), app.clone(), Instant::now());
    async move {
        let answer = answer.await;
        if let (None, true, Some(ui)) = (&answer, asked.elapsed() < TOO_FAST, ui.upgrade()) {
            say(&ui, &app, HELP);
        }
        answer
    }
}
