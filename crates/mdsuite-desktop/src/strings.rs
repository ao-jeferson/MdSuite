use mdsuite_engine::Alert;

/// User-facing text, in Brazilian Portuguese or English by system language.
pub struct Strings {
    pub open: &'static str,
    pub open_folder: &'static str,
    pub files: &'static str,
    pub refresh: &'static str,
    pub filter: &'static str,
    pub scanning: &'static str,
    pub no_files: &'static str,
    pub truncated: &'static str,
    pub outline: &'static str,
    pub theme: &'static str,
    pub welcome: &'static str,
    pub welcome_hint: &'static str,
    pub open_failed: &'static str,
    pub too_large: &'static str,
    pub missing_section: &'static str,
    pub unsupported_link: &'static str,
    alerts: [&'static str; 5],
}

impl Strings {
    pub fn alert(&self, alert: Alert) -> &'static str {
        self.alerts[match alert {
            Alert::Note => 0,
            Alert::Tip => 1,
            Alert::Important => 2,
            Alert::Warning => 3,
            Alert::Caution => 4,
        }]
    }
}

const PT: Strings = Strings {
    open: "Abrir…",
    open_folder: "Abrir pasta…",
    files: "Arquivos",
    refresh: "Procurar arquivos de novo",
    filter: "Filtrar por nome",
    scanning: "Procurando arquivos…",
    no_files: "Nenhum arquivo Markdown nesta pasta.",
    truncated: "A pasta é muito grande: a lista mostra só os primeiros 20.000 arquivos.",
    outline: "Sumário",
    theme: "Alternar tema claro/escuro",
    welcome: "Abra um arquivo Markdown",
    welcome_hint: "Arraste arquivos .md ou uma pasta para esta janela, ou use os botões acima.",
    open_failed: "Não foi possível abrir",
    too_large: "o arquivo passa do limite de 64 MiB",
    missing_section: "Seção não encontrada:",
    unsupported_link: "Este link não pode ser aberto no leitor:",
    alerts: ["Nota", "Dica", "Importante", "Aviso", "Cuidado"],
};

const EN: Strings = Strings {
    open: "Open…",
    open_folder: "Open folder…",
    files: "Files",
    refresh: "Look for files again",
    filter: "Filter by name",
    scanning: "Looking for files…",
    no_files: "No Markdown files in this folder.",
    truncated: "This folder is very large: the list shows only the first 20,000 files.",
    outline: "Outline",
    theme: "Switch light/dark theme",
    welcome: "Open a Markdown file",
    welcome_hint: "Drag .md files or a folder into this window, or use the buttons above.",
    open_failed: "Could not open",
    too_large: "the file is over the 64 MiB limit",
    missing_section: "Section not found:",
    unsupported_link: "The reader cannot open this link:",
    alerts: ["Note", "Tip", "Important", "Warning", "Caution"],
};

pub fn for_system() -> &'static Strings {
    match sys_locale::get_locale() {
        Some(locale) if locale.to_lowercase().starts_with("pt") => &PT,
        _ => &EN,
    }
}
