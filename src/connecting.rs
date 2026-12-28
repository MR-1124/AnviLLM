//! What is needed to connect the buttons, keys and mouse of the window to what they do.

use std::rc::Rc;

use crate::app::{Shared, Timers};
use crate::AppWindow;

/// What every callback can reach.
pub struct Handles<'a> {
    pub ui: &'a AppWindow,
    pub app: &'a Shared,
    pub timers: &'a Rc<Timers>,
}

/// Clone the handles a callback needs and turn the weak window handle into a strong one. The
/// callback belongs to the window, or to one of the globals in `ui/`.
macro_rules! on {
    ($from:ident.$register:ident, $($rest:tt)*) => {
        on!(@ $from, $from.ui, $register, $($rest)*)
    };
    ($from:ident.$global:ident.$register:ident, $($rest:tt)*) => {
        on!(@ $from, $from.ui.global::<crate::$global>(), $register, $($rest)*)
    };
    (@ $from:ident, $owner:expr, $register:ident,
     |$ui:ident, $app:ident, $timers:ident $(, $arg:ident)*| $body:expr) => {{
        let (weak, $app, $timers) = ($from.ui.as_weak(), $from.app.clone(), $from.timers.clone());
        $owner.$register(move |$($arg),*| {
            let _ = (&$app, &$timers);
            let $ui = weak.unwrap();
            $body
        });
    }};
}
pub(crate) use on;
