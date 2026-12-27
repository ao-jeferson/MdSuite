# Contributing to MdSuite

Contribuições são bem-vindas. (Contributions are welcome.)

## Before you start

- For a large change, open an Issue first so the scope can be discussed.
- Keep one pull request to one goal.
- Do not include private conversations, personal documents or test files with personal data. Test fixtures must be invented.

## Pull requests

- Describe the behavior, the platform affected and how you verified it.
- Run the tests listed in the [README](README.md) that cover the code you changed.
- Document user-visible behavior in English and Brazilian Portuguese when practical.
- Pull requests are merged with a merge commit.

## Code

- The engine in `crates/mdsuite-engine` is shared. Changes there must keep the reader and the printer working.
- Each platform keeps its native interface. Do not replace a native UI with a web view.

## Releases

See [docs/releases.md](docs/releases.md). Only maintainers create version tags.

---

Contribuições por pull request são bem-vindas. Para mudanças grandes, abra uma Issue antes. Use dados fictícios em testes, sem documentos pessoais, e descreva o comportamento, a plataforma e como você testou.
