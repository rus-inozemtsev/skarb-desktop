//! @see https://v2.tauri.app/learn/window-menu/
//! @see https://docs.rs/tauri/latest/tauri/menu/constant.HELP_SUBMENU_ID.html

use tauri::{
    AppHandle, Runtime,
    menu::{HELP_SUBMENU_ID, Menu, MenuEvent, MenuItem},
};

use crate::{config::DOCS_URL, open_url};

/// Identifier of the menu item that opens the documentation.
const DOCS_ID: &str = "docs";

/// Creates the menu of the app.
///
/// - takes the default menu of Tauri
/// - adds the link to the documentation to the "Help" menu
pub fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    if let Some(item) = menu.get(HELP_SUBMENU_ID)
        && let Some(help) = item.as_submenu()
    {
        help.append(&MenuItem::with_id(
            app,
            DOCS_ID,
            "Skarb Docs",
            true,
            None::<&str>,
        )?)?;
    }
    Ok(menu)
}

/// Opens the documentation when the user chooses its menu item.
pub fn handle<R: Runtime>(_app: &AppHandle<R>, event: MenuEvent) {
    if event.id() == DOCS_ID
        && let Err(error) = open_url(DOCS_URL)
    {
        eprintln!("Failed to open the documentation: {error:?}");
    }
}
