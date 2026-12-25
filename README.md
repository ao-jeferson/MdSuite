# MdSuite

Suíte Markdown nativa sobre um motor único em Rust.

| Parte | Pasta | Estado |
|---|---|---|
| Motor | [`crates/mdsuite-engine`](crates/mdsuite-engine) | Usado pelo leitor e pela impressora |
| Leitor | [`apps/reader`](apps/reader) | Primeira versão para macOS, Windows e Linux |
| Impressora `.md` | [`printer`](printer/README.pt-BR.md) | Protótipos para macOS, Windows, Linux e Android |

O leitor para Android ainda não existe. Veja a [arquitetura](docs/architecture.md).

## Leitor

Requer Rust 1.95 ou posterior. No Linux, instale também `libgtk-3-dev`.

```sh
cargo run --release -p mdsuite-reader -- arquivo.md
```

- Abre arquivos pelo botão, por `Ctrl+O` (`Cmd+O` no macOS), arrastando para a janela ou pela linha de comando.
- Mostra tabelas, listas de tarefas, notas de rodapé, código colorido e imagens locais.
- Recarrega o arquivo quando outro programa o altera.
- Não acessa a rede sozinho: imagens remotas aparecem como link. Links do documento nunca abrem programas.

## Testes

```sh
cargo test -p mdsuite-engine -p mdsuite-reader -p printer-core -p mdvp-ipp-adapter
cargo test --release -p mdsuite-reader -- --ignored --nocapture   # mede um arquivo grande
```

A fonte Source Sans 3, incluída no leitor, usa a licença [OFL 1.1](apps/reader/assets/SourceSans3-OFL.txt). O restante usa a [licença MIT](LICENSE).
