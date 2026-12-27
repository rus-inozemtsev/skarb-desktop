//! @see https://v2.tauri.app/learn/window-menu/
//! @see https://docs.rs/tauri/latest/tauri/menu/struct.SubmenuBuilder.html
//! @see https://docs.rs/tauri/latest/tauri/menu/constant.HELP_SUBMENU_ID.html

use tauri::{
    AppHandle, Runtime,
    menu::{
        AboutMetadata, HELP_SUBMENU_ID, Menu, MenuBuilder, MenuEvent, SubmenuBuilder,
        WINDOW_SUBMENU_ID,
    },
};

use crate::{commands::open_docs, messages::TEXTS};

/// Identifier of the menu item that opens the documentation.
const DOCS_ID: &str = "docs";

/// Creates the menu of the app in the language of the user.
///
/// - builds the same submenus as the default menu of Tauri
/// - adds the link to the documentation to the "Help" menu
pub fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let package = app.package_info();
    let about = AboutMetadata {
        name: Some(package.name.clone()),
        version: Some(package.version.to_string()),
        ..Default::default()
    };
    let main = SubmenuBuilder::new(app, &package.name)
        .about_with_text(TEXTS.about, Some(about))
        .separator()
        .services_with_text(TEXTS.services)
        .separator()
        .hide_with_text(TEXTS.hide)
        .hide_others_with_text(TEXTS.hide_others)
        .separator()
        .quit_with_text(TEXTS.quit)
        .build()?;
    let file = SubmenuBuilder::new(app, TEXTS.file)
        .close_window_with_text(TEXTS.close_window)
        .build()?;
    let edit = SubmenuBuilder::new(app, TEXTS.edit)
        .undo_with_text(TEXTS.undo)
        .redo_with_text(TEXTS.redo)
        .separator()
        .cut_with_text(TEXTS.cut)
        .copy_with_text(TEXTS.copy)
        .paste_with_text(TEXTS.paste)
        .select_all_with_text(TEXTS.select_all)
        .build()?;
    let view = SubmenuBuilder::new(app, TEXTS.view)
        .fullscreen_with_text(TEXTS.full_screen)
        .build()?;
    let window = SubmenuBuilder::with_id(app, WINDOW_SUBMENU_ID, TEXTS.window)
        .minimize_with_text(TEXTS.minimize)
        .maximize_with_text(TEXTS.zoom)
        .separator()
        .close_window_with_text(TEXTS.close_window)
        .build()?;
    let help = SubmenuBuilder::with_id(app, HELP_SUBMENU_ID, TEXTS.help)
        .text(DOCS_ID, TEXTS.docs)
        .build()?;
    MenuBuilder::new(app)
        .items(&[&main, &file, &edit, &view, &window, &help])
        .build()
}

/// Opens the documentation when the user chooses its menu item.
pub fn handle<R: Runtime>(_app: &AppHandle<R>, event: MenuEvent) {
    if event.id() == DOCS_ID
        && let Err(error) = open_docs()
    {
        eprintln!("Failed to open the documentation: {error:?}");
    }
}
