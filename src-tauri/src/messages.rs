//! Language of the app and the texts that the page does not show.
//!
//! @see https://developer.apple.com/documentation/foundation/nslocale/preferredlanguages

use std::sync::LazyLock;

use objc2_foundation::NSLocale;

/// Texts of the app in one language.
pub struct Texts {
    /// Code of the language.
    pub language: &'static str,
    /// Part of the addresses of the websites that sets the language.
    pub path: &'static str,
    /// Addition to the name of an entry that was changed on this computer and in the account.
    pub conflict_mark: &'static str,
    pub about: &'static str,
    pub close_window: &'static str,
    pub copy: &'static str,
    pub cut: &'static str,
    pub docs: &'static str,
    pub edit: &'static str,
    pub file: &'static str,
    pub full_screen: &'static str,
    pub help: &'static str,
    pub hide: &'static str,
    pub hide_others: &'static str,
    pub minimize: &'static str,
    pub paste: &'static str,
    pub quit: &'static str,
    pub redo: &'static str,
    pub select_all: &'static str,
    pub services: &'static str,
    pub undo: &'static str,
    pub view: &'static str,
    pub window: &'static str,
    pub zoom: &'static str,
}

const EN: Texts = Texts {
    language: "en",
    path: "",
    conflict_mark: "(from this Mac)",
    about: "About Skarb",
    close_window: "Close Window",
    copy: "Copy",
    cut: "Cut",
    docs: "Skarb Docs",
    edit: "Edit",
    file: "File",
    full_screen: "Toggle Full Screen",
    help: "Help",
    hide: "Hide Skarb",
    hide_others: "Hide Others",
    minimize: "Minimize",
    paste: "Paste",
    quit: "Quit Skarb",
    redo: "Redo",
    select_all: "Select All",
    services: "Services",
    undo: "Undo",
    view: "View",
    window: "Window",
    zoom: "Zoom",
};

const BE: Texts = Texts {
    language: "be",
    path: "/be",
    conflict_mark: "(з гэтага Mac)",
    about: "Пра Skarb",
    close_window: "Закрыць акно",
    copy: "Капіяваць",
    cut: "Выразаць",
    docs: "Дакументацыя Skarb",
    edit: "Праўка",
    file: "Файл",
    full_screen: "На ўвесь экран",
    help: "Даведка",
    hide: "Схаваць Skarb",
    hide_others: "Схаваць астатнія",
    minimize: "Згарнуць",
    paste: "Уставіць",
    quit: "Завяршыць Skarb",
    redo: "Паўтарыць",
    select_all: "Вылучыць усё",
    services: "Службы",
    undo: "Адмяніць",
    view: "Выгляд",
    window: "Акно",
    zoom: "Змяніць маштаб",
};

const RU: Texts = Texts {
    language: "ru",
    path: "/ru",
    conflict_mark: "(с этого Mac)",
    about: "О Skarb",
    close_window: "Закрыть окно",
    copy: "Копировать",
    cut: "Вырезать",
    docs: "Документация Skarb",
    edit: "Правка",
    file: "Файл",
    full_screen: "Во весь экран",
    help: "Справка",
    hide: "Скрыть Skarb",
    hide_others: "Скрыть остальные",
    minimize: "Свернуть",
    paste: "Вставить",
    quit: "Завершить Skarb",
    redo: "Повторить",
    select_all: "Выбрать все",
    services: "Службы",
    undo: "Отменить",
    view: "Вид",
    window: "Окно",
    zoom: "Изменить масштаб",
};

/// Returns the texts in the first supported language from the list.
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

/// Texts in the preferred language of the user. The tests use English.
pub static TEXTS: LazyLock<&'static Texts> = LazyLock::new(|| {
    if cfg!(test) {
        return &EN;
    }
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
        assert_eq!(find(&["ru-BY", "en-US"]), "ru");
        assert_eq!(find(&["pl-PL"]), "en");
    }
}
