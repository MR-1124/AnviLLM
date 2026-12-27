//! The few words about a button under a resting mouse. `ui/tip.slint` shows them. Here they go away
//! again, also when the button itself is gone and can't tell that the mouse has left it.

use slint::winit_030::winit::dpi::LogicalPosition;
use slint::winit_030::winit::event::{ElementState, WindowEvent};
use slint::ComponentHandle;

use crate::app::Shared;
use crate::{AppWindow, Tips};

pub fn show_switch(ui: &AppWindow, app: &Shared) {
    ui.global::<Tips>().set_on(!app.borrow().tips_off);
}

pub fn switch(ui: &AppWindow, app: &Shared) {
    {
        let app = &mut *app.borrow_mut();
        app.tips_off = !app.tips_off;
        app.save_list();
    }
    show_switch(ui, app);
}

/// Every event of the window comes by here first.
pub fn watch(ui: &AppWindow, event: &WindowEvent) {
    let tips = ui.global::<Tips>();
    if tips.get_text().is_empty() {
        return;
    }
    let over = match event {
        WindowEvent::CursorMoved { position, .. } => {
            let at = position.to_logical::<f32>(ui.window().scale_factor().into());
            !inside(at, (tips.get_x(), tips.get_y()), (tips.get_width(), tips.get_height()))
        }
        WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } | WindowEvent::CursorLeft { .. } | WindowEvent::Focused(false) => true,
        WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Pressed,
        _ => false,
    };
    if over {
        tips.invoke_hide();
    }
}

fn inside(at: LogicalPosition<f32>, (x, y): (f32, f32), (width, height): (f32, f32)) -> bool {
    (x..=x + width).contains(&at.x) && (y..=y + height).contains(&at.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mouse_beside_the_button_is_not_on_it() {
        let on = |x, y| inside(LogicalPosition::new(x, y), (100.0, 50.0), (32.0, 30.0));
        assert!(on(100.0, 50.0) && on(132.0, 80.0) && on(110.0, 60.0));
        assert!(!on(99.0, 60.0) && !on(133.0, 60.0) && !on(110.0, 49.0) && !on(110.0, 81.0));
    }
}
