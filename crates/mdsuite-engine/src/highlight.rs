//! Colors for code blocks. A small scanner for the common languages: it marks
//! what the eye looks for and never tries to understand the program.

use crate::document::{Token, TokenKind};

struct Language {
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    /// Characters that open and close strings.
    quotes: &'static str,
    keywords: &'static str,
    ignore_case: bool,
    /// Lines start with `key:` or `key =`.
    has_keys: bool,
    /// `$name` is a variable.
    has_variables: bool,
}

const C_LIKE: Language = Language {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: "\"'",
    keywords: "",
    ignore_case: false,
    has_keys: false,
    has_variables: false,
};
const HASH: Language = Language {
    line_comments: &["#"],
    block_comment: None,
    ..C_LIKE
};

const RUST: &str = "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while";
const JAVASCRIPT: &str = "abstract any as async await boolean break case catch class const continue debugger declare default delete do else enum export extends false finally for from function get if implements import in instanceof interface keyof let namespace new null number of private protected public readonly return set static string super switch this throw true try type typeof undefined var void while with yield";
const C: &str = "alignas auto bool break case catch char class const constexpr continue default define delete do double else endif enum explicit extern false final float for friend goto if ifdef ifndef include inline int long namespace new noexcept nullptr operator override private protected public register return short signed sizeof static struct switch template this throw true try typedef typename union unsigned using virtual void volatile while";
const JAVA: &str = "abstract as async await base boolean bool break byte case catch char class companion const continue data default delegate do double else enum event extends false final finally float for foreach fun get if implements import in init instanceof int interface internal is lateinit long namespace native new null object open operator out override package params private protected public readonly record ref return sealed set short static string struct super suspend switch synchronized this throw throws transient true try typealias using val var virtual void volatile when where while yield";
const GO: &str = "break case chan const continue default defer else fallthrough false for func go goto if import interface iota map nil package range return select struct switch true type var";
const SWIFT: &str = "actor any as associatedtype async await break case catch class continue default defer deinit do else enum extension false fileprivate final for func guard if import in indirect init inout internal is lazy let mutating nil nonisolated open override private protocol public repeat rethrows return self Self some static struct subscript super switch throw throws true try typealias var weak where while";
const PHP: &str = "abstract and array as break case catch class clone const continue declare default do echo else elseif extends false final finally fn for foreach function global if implements include instanceof interface match namespace new null or private protected public readonly require require_once return static switch throw trait true try use var while yield";
const PYTHON: &str = "and as assert async await break case class continue def del elif else except False finally for from global if import in is lambda match None nonlocal not or pass raise return self True try while with yield";
const RUBY: &str = "alias and attr_accessor attr_reader begin break case class def do else elsif end ensure extend false for if in include module next nil not or private raise redo require require_relative rescue retry return self super then true undef unless until when while yield";
const SHELL: &str = "alias break case continue do done elif else esac eval exec exit export false fi for function if in local readonly return set shift source then true trap unset until while";
const SQL: &str = "add all alter and as asc begin between by case check column commit constraint create cross database default delete desc distinct drop else end exists foreign from full function group having if in index inner insert into is join key left like limit not null offset on or order outer primary procedure references returning right rollback select set table then transaction trigger truncate union unique update using values view when where with";
const LUA: &str = "and break do else elseif end false for function goto if in local nil not or repeat return then true until while";
const DOCKER: &str = "add arg cmd copy entrypoint env expose from healthcheck label onbuild run shell stopsignal user volume workdir as";
const POWERSHELL: &str = "begin break catch class continue do else elseif end exit filter finally for foreach function if in param process return switch throw trap try until using while";
const LITERALS: &str = "true false null yes no on off";

fn language(name: &str) -> Option<Language> {
    let keywords = |keywords| Some(Language { keywords, ..C_LIKE });
    let hash = |keywords| Some(Language { keywords, ..HASH });
    match name {
        "rust" | "rs" => keywords(RUST),
        "js" | "javascript" | "jsx" | "mjs" | "ts" | "typescript" | "tsx" => Some(Language {
            keywords: JAVASCRIPT,
            quotes: "\"'`",
            ..C_LIKE
        }),
        "c" | "h" | "cpp" | "c++" | "cc" | "hpp" | "cxx" | "objc" | "objective-c" | "arduino" => {
            keywords(C)
        }
        "java" | "kotlin" | "kt" | "kts" | "cs" | "csharp" | "c#" | "scala" | "dart" | "groovy"
        | "gradle" => keywords(JAVA),
        "go" | "golang" => Some(Language {
            keywords: GO,
            quotes: "\"'`",
            ..C_LIKE
        }),
        "swift" => keywords(SWIFT),
        "php" => Some(Language {
            keywords: PHP,
            line_comments: &["//", "#"],
            has_variables: true,
            ..C_LIKE
        }),
        "css" | "scss" | "less" => Some(Language {
            has_keys: true,
            has_variables: true,
            ..C_LIKE
        }),
        "json" | "jsonc" | "json5" | "jsonl" => keywords("true false null"),
        "python" | "py" | "python3" => hash(PYTHON),
        "ruby" | "rb" => hash(RUBY),
        "sh" | "bash" | "zsh" | "shell" | "fish" | "console" | "shellsession" => Some(Language {
            keywords: SHELL,
            has_variables: true,
            ..HASH
        }),
        "powershell" | "ps1" | "pwsh" => Some(Language {
            keywords: POWERSHELL,
            block_comment: Some(("<#", "#>")),
            has_variables: true,
            ignore_case: true,
            ..HASH
        }),
        "yaml" | "yml" | "toml" | "properties" | "env" | "dotenv" => Some(Language {
            keywords: LITERALS,
            has_keys: true,
            ..HASH
        }),
        "ini" | "conf" | "cfg" => Some(Language {
            keywords: LITERALS,
            line_comments: &["#", ";"],
            has_keys: true,
            ..HASH
        }),
        "dockerfile" | "docker" => Some(Language {
            keywords: DOCKER,
            ignore_case: true,
            has_variables: true,
            ..HASH
        }),
        "makefile" | "make" | "cmake" | "nginx" | "hcl" | "terraform" | "tf" | "r" => {
            Some(Language {
                keywords: LITERALS,
                has_variables: true,
                ..HASH
            })
        }
        "sql" | "postgresql" | "postgres" | "mysql" | "sqlite" | "plsql" | "tsql" => {
            Some(Language {
                keywords: SQL,
                line_comments: &["--"],
                ignore_case: true,
                ..C_LIKE
            })
        }
        "lua" => Some(Language {
            keywords: LUA,
            line_comments: &["--"],
            block_comment: Some(("--[[", "]]")),
            ..C_LIKE
        }),
        _ => None,
    }
}

pub fn highlight(lang: &str, text: &str) -> Vec<Token> {
    let mut out = Tokens::default();
    let lang = lang.to_ascii_lowercase();
    match lang.as_str() {
        "html" | "xml" | "svg" | "xhtml" | "vue" | "svelte" | "plist" | "xaml" => {
            markup(text, &mut out)
        }
        "diff" | "patch" => diff(text, &mut out),
        name => match language(name) {
            Some(language) => code(&language, name, text, &mut out),
            None => out.push(None, text),
        },
    }
    out.0
}

#[derive(Default)]
struct Tokens(Vec<Token>);

impl Tokens {
    fn push(&mut self, kind: Option<TokenKind>, text: &str) {
        if text.is_empty() {
            return;
        }
        match self.0.last_mut() {
            Some(last) if last.kind == kind => last.text.push_str(text),
            _ => self.0.push(Token {
                kind,
                text: text.to_owned(),
            }),
        }
    }
}

fn code(language: &Language, name: &str, text: &str, out: &mut Tokens) {
    let is_json = name.starts_with("json");
    let mut rest = text;
    let mut line_start = true;
    let mut previous = '\n';
    while let Some(c) = rest.chars().next() {
        if line_start && language.has_keys {
            let key = key_length(rest);
            if key > 0 {
                out.push(Some(TokenKind::Property), &rest[..key]);
                rest = &rest[key..];
                line_start = false;
                previous = 'a';
                continue;
            }
        }
        line_start = c == '\n' || (line_start && (c.is_whitespace() || "-{;".contains(c)));
        // "#" and "--" inside a word or a URL do not start a comment.
        let can_comment = previous.is_whitespace() || !language.line_comments.contains(&"#");
        let comment = match language.block_comment {
            Some((open, close)) if rest.starts_with(open) => Some(
                rest[open.len()..]
                    .find(close)
                    .map_or(rest.len(), |end| open.len() + end + close.len()),
            ),
            _ if can_comment && language.line_comments.iter().any(|c| rest.starts_with(c)) => {
                Some(rest.find('\n').unwrap_or(rest.len()))
            }
            _ => None,
        };
        let (kind, length) = if let Some(length) = comment {
            (Some(TokenKind::Comment), length)
        } else if language.quotes.contains(c) {
            match string_length(rest, c, name) {
                Some(length) if is_json && rest[length..].trim_start().starts_with(':') => {
                    (Some(TokenKind::Property), length)
                }
                Some(length) => (Some(TokenKind::String), length),
                None => (None, c.len_utf8()),
            }
        } else if c.is_ascii_digit() {
            let is_part = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '_';
            let length = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
            (Some(TokenKind::Number), length)
        } else if c == '$' && language.has_variables {
            let is_part = |c: char| c.is_alphanumeric() || "_{}".contains(c);
            let name = rest[1..].find(|c| !is_part(c)).unwrap_or(rest.len() - 1);
            (Some(TokenKind::Property), 1 + name)
        } else if c.is_alphabetic() || c == '_' {
            let is_part = |c: char| c.is_alphanumeric() || c == '_';
            let length = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
            (
                word_kind(language, &rest[..length], &rest[length..]),
                length,
            )
        } else {
            (None, c.len_utf8())
        };
        out.push(kind, &rest[..length]);
        previous = rest[..length].chars().next_back().unwrap_or(c);
        rest = &rest[length..];
    }
}

fn word_kind(language: &Language, word: &str, after: &str) -> Option<TokenKind> {
    let is_keyword = language.keywords.split(' ').any(|keyword| {
        keyword == word || (language.ignore_case && keyword.eq_ignore_ascii_case(word))
    });
    if is_keyword {
        Some(TokenKind::Keyword)
    } else if after.starts_with('(') || after.starts_with("!(") {
        Some(TokenKind::Function)
    } else if !language.ignore_case && word.starts_with(char::is_uppercase) && !language.has_keys {
        Some(TokenKind::Type)
    } else {
        None
    }
}

/// Length of the key in `key: value`, `key = value`, or `[section]`.
fn key_length(rest: &str) -> usize {
    if rest.starts_with('[') {
        let line = rest.lines().next().unwrap_or(rest).trim_end();
        return if line.ends_with(']') { line.len() } else { 0 };
    }
    let is_part = |c: char| c.is_alphanumeric() || "_-./".contains(c);
    let length = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
    let after = rest[length..].trim_start_matches([' ', '\t']);
    let separated = after
        .strip_prefix(':')
        .is_some_and(|value| value.is_empty() || value.starts_with(char::is_whitespace))
        || after.starts_with('=');
    if separated && !rest.starts_with('-') {
        length
    } else {
        0
    }
}

/// `None` when the quote does not open a string, as in a Rust lifetime.
fn string_length(rest: &str, quote: char, language: &str) -> Option<usize> {
    if quote == '\'' && matches!(language, "rust" | "rs") {
        let mut inside = rest[1..].chars();
        let first = inside.next();
        if first != Some('\\') && inside.next() != Some('\'') {
            return None;
        }
    }
    let triple: String = [quote; 3].iter().collect();
    if rest.starts_with(&triple) {
        let end = rest[3..].find(&triple);
        return Some(end.map_or(rest.len(), |end| end + 6));
    }
    let mut escaped = false;
    for (index, c) in rest.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            _ if c == quote => return Some(index + 1),
            '\n' if quote != '`' => return None,
            _ => {}
        }
    }
    (quote == '`').then_some(rest.len())
}

fn markup(text: &str, out: &mut Tokens) {
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push(None, &rest[..start]);
        rest = &rest[start..];
        if rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(rest.len(), |end| end + 3);
            out.push(Some(TokenKind::Comment), &rest[..end]);
            rest = &rest[end..];
            continue;
        }
        let name = rest[1..].trim_start_matches(['/', '!', '?']);
        if !name.starts_with(char::is_alphabetic) {
            out.push(None, "<");
            rest = &rest[1..];
            continue;
        }
        let is_name = |c: char| c.is_alphanumeric() || "-:_.".contains(c);
        let name_start = rest.len() - name.len();
        let name_end = name_start + name.find(|c| !is_name(c)).unwrap_or(name.len());
        out.push(Some(TokenKind::Keyword), &rest[..name_end]);
        rest = &rest[name_end..];
        while let Some(c) = rest.chars().next() {
            let (kind, length) = match c {
                '>' => (Some(TokenKind::Keyword), 1),
                '"' | '\'' => {
                    let end = rest[1..].find(c).map_or(rest.len(), |end| end + 2);
                    (Some(TokenKind::String), end)
                }
                c if is_name(c) => {
                    let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
                    (Some(TokenKind::Property), end)
                }
                c => (None, c.len_utf8()),
            };
            out.push(kind, &rest[..length]);
            rest = &rest[length..];
            if c == '>' {
                break;
            }
        }
    }
    out.push(None, rest);
}

fn diff(text: &str, out: &mut Tokens) {
    for line in text.split_inclusive('\n') {
        let kind = match line.as_bytes().first() {
            _ if line.starts_with("+++") || line.starts_with("---") => Some(TokenKind::Comment),
            Some(b'+') => Some(TokenKind::Added),
            Some(b'-') => Some(TokenKind::Removed),
            Some(b'@') => Some(TokenKind::Function),
            _ => None,
        };
        out.push(kind, line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `kind:text` for each colored token.
    fn colored(lang: &str, text: &str) -> Vec<String> {
        let tokens = highlight(lang, text);
        let joined: String = tokens.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(joined, text, "no character may be lost");
        tokens
            .iter()
            .filter_map(|t| Some(format!("{:?}:{}", t.kind?, t.text)))
            .collect()
    }

    #[test]
    fn marks_the_parts_of_a_program() {
        assert_eq!(
            colored(
                "rust",
                "fn a<'a>(x: &'a Str) { b('\\'', \"é\\\"\", 1.5) } // fim"
            ),
            [
                "Keyword:fn",
                "Type:Str",
                "Function:b",
                "String:'\\''",
                "String:\"é\\\"\"",
                "Number:1.5",
                "Comment:// fim"
            ]
        );
        assert_eq!(
            colored("sql", "SELECT x FROM t -- c"),
            ["Keyword:SELECT", "Keyword:FROM", "Comment:-- c"]
        );
        assert_eq!(
            colored("python", "\"\"\"a\nb\"\"\"\ndef f(): # x"),
            [
                "String:\"\"\"a\nb\"\"\"",
                "Keyword:def",
                "Function:f",
                "Comment:# x"
            ]
        );
    }

    #[test]
    fn marks_data_markup_and_diffs() {
        assert_eq!(
            colored("json", r#"{"a": "b", "c": [1, true]}"#),
            [
                "Property:\"a\"",
                "String:\"b\"",
                "Property:\"c\"",
                "Number:1",
                "Keyword:true"
            ]
        );
        assert_eq!(
            colored("yaml", "- nome: x#y # nota\nurl: http://a"),
            ["Property:nome", "Comment:# nota", "Property:url"]
        );
        assert_eq!(
            colored("html", "<!-- a --><p class=\"b\">1 < 2</p>"),
            [
                "Comment:<!-- a -->",
                "Keyword:<p",
                "Property:class",
                "String:\"b\"",
                "Keyword:>",
                "Keyword:</p>"
            ]
        );
        assert_eq!(
            colored("diff", "+a\n-b\n c"),
            ["Added:+a\n", "Removed:-b\n"]
        );
    }

    #[test]
    fn unknown_and_broken_code_keeps_its_text() {
        assert!(colored("nada", "if (x) 1").is_empty());
        for lang in [
            "rust",
            "js",
            "css",
            "php",
            "bash",
            "toml",
            "html",
            "lua",
            "powershell",
        ] {
            for text in [
                "\"", "'é", "`", "/*", "<", "<a ", "<!--", "$", "${", "[x", "\"\"\"é", "\\",
            ] {
                colored(lang, text);
            }
        }
    }
}
