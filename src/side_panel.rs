//! Connects the sidebar with the projects and chats. Which lines it shows is in `sidebar.rs`.

use slint::{ComponentHandle, ModelRc};

use crate::app::Shared;
use crate::connecting::{on, Handles};
use crate::conversation::{delete_chat, new_chat, show_chat, sync};
use crate::finishing::stop_reply;
use crate::{menus, project_settings, projects, renaming, AppWindow, Side};

pub fn connect(to: &Handles) {
    to.ui.global::<Side>().set_items(ModelRc::from(to.app.borrow().side_items.clone()));
    on!(to.Side.on_delete_chat, |ui, app, timers, index| delete_chat(&ui, &app, &timers, index as usize));
    on!(to.Side.on_new_project, |ui, app, timers| projects::new_project(&ui, &app, &timers));
    on!(to.SideMenu.on_open_project, |ui, app, timers, project| {
        project_settings::open(&ui, &app, project as usize);
    });
    on!(to.SideMenu.on_open_chat, |ui, app, timers, chat| menus::about_chat(&ui, &app, chat as usize));
    renaming::connect(to.ui, to.app);
    on!(to.Side.on_new_chat, |ui, app, timers| new_chat(&ui, &app, &timers, None));
    on!(to.Side.on_open_chat, |ui, app, timers, index| {
        stop_reply(&ui, &app, &timers);
        show_chat(&ui, &app, index as usize);
        ui.invoke_focus_input();
    });
    on!(to.Side.on_new_chat_in, |ui, app, timers, project| {
        new_chat(&ui, &app, &timers, Some(project as usize));
    });
    on!(to.Side.on_toggle_project, |ui, app, timers, project| {
        {
            let app = &mut *app.borrow_mut();
            let project = &mut app.projects[project as usize];
            project.open = !project.open;
            app.sidebar.rebuild(&app.projects, &app.chats);
            app.save_list();
        }
        refresh_sidebar(&ui, &app);
    });
    on!(to.Side.on_scrolled, |ui, app, timers, delta| {
        app.borrow_mut().sidebar.scroll += delta;
        refresh_sidebar(&ui, &app);
    });
    on!(to.Side.on_scroll_to, |ui, app, timers, to| {
        app.borrow_mut().sidebar.scroll = to;
        refresh_sidebar(&ui, &app);
    });
}

pub fn refresh_sidebar(ui: &AppWindow, app: &Shared) {
    let app = &mut *app.borrow_mut();
    let state = (app.current, app.confirm_delete, app.renaming.as_deref());
    let items = app.sidebar.visible(ui.get_side_view(), &app.projects, &app.chats, state);
    let side = ui.global::<Side>();
    sync(&app.side_items, items);
    side.set_content(app.sidebar.height());
    side.set_position(app.sidebar.scroll);
}
