//! The macOS menu bar.
//!
//! The default one quits without telling the app, which would skip the
//! confirmation, so its "Quit" is replaced.

use tauri::{
    AppHandle,
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
};

use crate::commands::MenuLabels;

const QUIT: &str = "quit";

/// Shows the menu in English until the UI sends the user's language.
pub(crate) fn install(app: &AppHandle) -> tauri::Result<()> {
    let english = MenuLabels {
        about: "About Kira".into(),
        hide: "Hide Kira".into(),
        hide_others: "Hide Others".into(),
        show_all: "Show All".into(),
        quit: "Quit Kira".into(),
        edit: "Edit".into(),
        undo: "Undo".into(),
        redo: "Redo".into(),
        cut: "Cut".into(),
        copy: "Copy".into(),
        paste: "Paste".into(),
        select_all: "Select All".into(),
        window: "Window".into(),
        minimize: "Minimize".into(),
        zoom: "Zoom".into(),
        full_screen: "Toggle Full Screen".into(),
        close_window: "Close Window".into(),
    };
    show(app, &english)?;
    app.on_menu_event(|app, event| {
        if event.id() == QUIT {
            crate::quit::request(app);
        }
    });
    Ok(())
}

/// Replaces the menu bar with one that uses these texts.
pub(crate) fn show(app: &AppHandle, labels: &MenuLabels) -> tauri::Result<()> {
    let quit = MenuItem::with_id(app, QUIT, &labels.quit, true, Some("CmdOrCtrl+Q"))?;
    let kira = Submenu::with_items(
        app,
        &app.package_info().name,
        true,
        &[
            &PredefinedMenuItem::about(app, Some(&labels.about), None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(&labels.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(&labels.hide_others))?,
            &PredefinedMenuItem::show_all(app, Some(&labels.show_all))?,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    // Without it, copy and paste shortcuts do not work in text fields.
    let edit = Submenu::with_items(
        app,
        &labels.edit,
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(&labels.undo))?,
            &PredefinedMenuItem::redo(app, Some(&labels.redo))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, Some(&labels.cut))?,
            &PredefinedMenuItem::copy(app, Some(&labels.copy))?,
            &PredefinedMenuItem::paste(app, Some(&labels.paste))?,
            &PredefinedMenuItem::select_all(app, Some(&labels.select_all))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        &labels.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(&labels.minimize))?,
            &PredefinedMenuItem::maximize(app, Some(&labels.zoom))?,
            &PredefinedMenuItem::fullscreen(app, Some(&labels.full_screen))?,
            &PredefinedMenuItem::close_window(app, Some(&labels.close_window))?,
        ],
    )?;
    app.set_menu(Menu::with_items(app, &[&kira, &edit, &window])?)?;
    Ok(())
}
