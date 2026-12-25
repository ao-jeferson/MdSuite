/// User-facing text, in Brazilian Portuguese or English by system language.
pub struct Strings {
    pub open: &'static str,
    pub outline: &'static str,
    pub theme: &'static str,
    pub welcome: &'static str,
    pub welcome_hint: &'static str,
    pub open_failed: &'static str,
    pub too_large: &'static str,
    pub missing_section: &'static str,
    pub unsupported_link: &'static str,
}

const PT: Strings = Strings {
    open: "Abrir…",
    outline: "Sumário",
    theme: "Alternar tema claro/escuro",
    welcome: "Abra um arquivo Markdown",
    welcome_hint: "Arraste um arquivo .md para esta janela ou use o botão Abrir.",
    open_failed: "Não foi possível abrir",
    too_large: "o arquivo passa do limite de 64 MiB",
    missing_section: "Seção não encontrada:",
    unsupported_link: "Este link não pode ser aberto no leitor:",
};

const EN: Strings = Strings {
    open: "Open…",
    outline: "Outline",
    theme: "Switch light/dark theme",
    welcome: "Open a Markdown file",
    welcome_hint: "Drag a .md file into this window or use the Open button.",
    open_failed: "Could not open",
    too_large: "the file is over the 64 MiB limit",
    missing_section: "Section not found:",
    unsupported_link: "The reader cannot open this link:",
};

pub fn for_system() -> &'static Strings {
    match sys_locale::get_locale() {
        Some(locale) if locale.to_lowercase().starts_with("pt") => &PT,
        _ => &EN,
    }
}
