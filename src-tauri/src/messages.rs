//! @see https://docs.rs/objc2-foundation/latest/objc2_foundation/struct.NSLocale.html
//! @see https://serde.rs/container-attrs.html#rename_all

use std::sync::LazyLock;

use objc2_foundation::NSLocale;
use serde::Serialize;

/// Texts of the app in one language.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Texts {
    /// Code of the language.
    pub language: &'static str,
    pub save_page: &'static str,
    pub open_bookmarks: &'static str,
    pub settings: &'static str,
    pub sign_in: &'static str,
    pub sign_out: &'static str,
    pub check_updates: &'static str,
    pub install_update: &'static str,
    pub quit: &'static str,
    pub saved: &'static str,
    pub already_saved: &'static str,
    pub signed_in: &'static str,
    pub signed_out: &'static str,
    pub up_to_date: &'static str,
    pub no_browser: &'static str,
    pub no_page: &'static str,
    pub no_automation_access: &'static str,
    pub no_accessibility_access: &'static str,
    pub sign_in_first: &'static str,
    pub sign_in_cancelled: &'static str,
    pub offline: &'static str,
    pub failed: &'static str,
    pub invalid_shortcut: &'static str,
    pub busy_shortcut: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
    pub shortcut: &'static str,
    pub change_shortcut: &'static str,
    pub press_shortcut: &'static str,
    pub launch_at_login: &'static str,
}

const BE: Texts = Texts {
    language: "be",
    save_page: "Дадаць старонку ў закладкі",
    open_bookmarks: "Адкрыць закладкі",
    settings: "Налады",
    sign_in: "Увайсці",
    sign_out: "Выйсці",
    check_updates: "Праверыць абнаўленні",
    install_update: "Усталяваць абнаўленне",
    quit: "Закрыць Skarb",
    saved: "Захавана",
    already_saved: "Ужо ў закладках",
    signed_in: "Вы ўвайшлі",
    signed_out: "Вы выйшлі",
    up_to_date: "Абнаўленняў няма",
    no_browser: "Спачатку адкрыйце браўзер",
    no_page: "Няма старонкі",
    no_automation_access: "Дазвольце доступ: Аўтаматызацыя",
    no_accessibility_access: "Дазвольце доступ: Універсальны доступ",
    sign_in_first: "Спачатку ўвайдзіце",
    sign_in_cancelled: "Уваход не завершаны",
    offline: "Няма злучэння",
    failed: "Не атрымалася",
    invalid_shortcut: "Патрэбныя літара або лічба і хаця б дзве клавішы з ⌃ ⌥ ⇧ ⌘.",
    busy_shortcut: "Гэта спалучэнне занятае. Паспрабуйце іншае.",
    title: "Skarb жыве ў радку меню",
    hint: "Шукайце хвалю з крыжыкаў уверсе экрана. Адкрыйце старонку ў браўзеры і націсніце:",
    shortcut: "Спалучэнне клавіш",
    change_shortcut: "Змяніць",
    press_shortcut: "Націсніце новае спалучэнне",
    launch_at_login: "Запускаць пры ўваходзе ў сістэму",
};

const RU: Texts = Texts {
    language: "ru",
    save_page: "Добавить страницу в закладки",
    open_bookmarks: "Открыть закладки",
    settings: "Настройки",
    sign_in: "Войти",
    sign_out: "Выйти",
    check_updates: "Проверить обновления",
    install_update: "Установить обновление",
    quit: "Закрыть Skarb",
    saved: "Сохранено",
    already_saved: "Уже в закладках",
    signed_in: "Вы вошли",
    signed_out: "Вы вышли",
    up_to_date: "Обновлений нет",
    no_browser: "Сначала откройте браузер",
    no_page: "Нет страницы",
    no_automation_access: "Разрешите доступ: Автоматизация",
    no_accessibility_access: "Разрешите доступ: Универсальный доступ",
    sign_in_first: "Сначала войдите",
    sign_in_cancelled: "Вход не завершён",
    offline: "Нет соединения",
    failed: "Не получилось",
    invalid_shortcut: "Нужны буква или цифра и хотя бы две клавиши из ⌃ ⌥ ⇧ ⌘.",
    busy_shortcut: "Это сочетание занято. Попробуйте другое.",
    title: "Skarb живёт в строке меню",
    hint: "Ищите волну из крестиков вверху экрана. Откройте страницу в браузере и нажмите:",
    shortcut: "Сочетание клавиш",
    change_shortcut: "Изменить",
    press_shortcut: "Нажмите новое сочетание",
    launch_at_login: "Запускать при входе в систему",
};

const EN: Texts = Texts {
    language: "en",
    save_page: "Save this page",
    open_bookmarks: "Open bookmarks",
    settings: "Settings",
    sign_in: "Sign in",
    sign_out: "Sign out",
    check_updates: "Check for updates",
    install_update: "Install the update",
    quit: "Quit Skarb",
    saved: "Saved",
    already_saved: "Already saved",
    signed_in: "Signed in",
    signed_out: "Signed out",
    up_to_date: "Up to date",
    no_browser: "Open a browser first",
    no_page: "No page to save",
    no_automation_access: "Allow access in Automation",
    no_accessibility_access: "Allow access in Accessibility",
    sign_in_first: "Sign in first",
    sign_in_cancelled: "Not signed in",
    offline: "No connection",
    failed: "Something went wrong",
    invalid_shortcut: "Use a letter or a digit with at least two of ⌃ ⌥ ⇧ ⌘.",
    busy_shortcut: "This shortcut is taken. Try another one.",
    title: "Skarb lives in the menu bar",
    hint: "Look for the wave of cross-stitches at the top of the screen. Open a page in a browser and press:",
    shortcut: "Shortcut",
    change_shortcut: "Change",
    press_shortcut: "Press a new shortcut",
    launch_at_login: "Open at login",
};

/// Returns the texts for the first supported language from the list.
fn select(languages: impl IntoIterator<Item = String>) -> &'static Texts {
    languages
        .into_iter()
        .find_map(|language| match language.split('-').next() {
            Some("be") => Some(&BE),
            Some("ru") => Some(&RU),
            Some("en") => Some(&EN),
            _ => None,
        })
        .unwrap_or(&EN)
}

/// Texts in the preferred language of the user.
pub static TEXTS: LazyLock<&'static Texts> = LazyLock::new(|| {
    select(
        NSLocale::preferredLanguages()
            .iter()
            .map(|language| language.to_string()),
    )
});

#[cfg(test)]
mod tests {
    use super::select;

    #[test]
    fn selects_the_first_supported_language() {
        let find = |codes: &[&str]| select(codes.iter().map(|code| code.to_string())).language;
        assert_eq!(find(&["pl-PL", "be-BY", "en-US"]), "be");
        assert_eq!(find(&["pl-PL"]), "en");
    }
}
