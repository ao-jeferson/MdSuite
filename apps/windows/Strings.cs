using System.Globalization;

namespace MdSuite;

/// <summary>User-facing text, in Brazilian Portuguese or English by system language.</summary>
internal static class Strings
{
    private static readonly bool Pt = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "pt";

    private static string Pick(string pt, string en) => Pt ? pt : en;

    public static string Open => Pick("Abrir…", "Open…");
    public static string OpenFolder => Pick("Abrir pasta…", "Open folder…");
    public static string Files => Pick("Arquivos", "Files");
    public static string Filter => Pick("Filtrar por nome", "Filter by name");
    public static string Scanning => Pick("Procurando arquivos…", "Looking for files…");
    public static string NoFiles =>
        Pick("Nenhum arquivo Markdown nesta pasta.", "No Markdown files in this folder.");
    public static string Truncated => Pick(
        "A pasta é muito grande: a lista mostra só os primeiros 20.000 arquivos.",
        "This folder is very large: the list shows only the first 20,000 files.");
    public static string Outline => Pick("Sumário", "Outline");
    public static string Theme => Pick("Alternar tema claro/escuro", "Switch light/dark theme");
    public static string Welcome => Pick("Abra um arquivo Markdown", "Open a Markdown file");
    public static string WelcomeHint => Pick(
        "Arraste arquivos .md ou uma pasta para esta janela, ou use os botões acima.",
        "Drag .md files or a folder into this window, or use the buttons above.");
    public static string OpenFailed => Pick("Não foi possível abrir", "Could not open");
    public static string TooLarge =>
        Pick("o arquivo passa do limite de 64 MiB", "the file is over the 64 MiB limit");
    public static string MissingSection => Pick("Seção não encontrada:", "Section not found:");
    public static string UnsupportedLink =>
        Pick("Este link não pode ser aberto no leitor:", "The reader cannot open this link:");

    public static string Alert(string alert) => alert switch
    {
        "tip" => Pick("Dica", "Tip"),
        "important" => Pick("Importante", "Important"),
        "warning" => Pick("Aviso", "Warning"),
        "caution" => Pick("Cuidado", "Caution"),
        _ => Pick("Nota", "Note"),
    };
}
