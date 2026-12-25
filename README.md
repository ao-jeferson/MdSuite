# MdSuite

Suíte Markdown nativa sobre um motor único em Rust.

| Parte | Pasta | Estado |
|---|---|---|
| Motor | [`crates/mdsuite-engine`](crates/mdsuite-engine) | Usado pelo leitor e pela impressora |
| Leitor | [`apps/reader`](apps/reader) | Primeira versão para macOS, Windows e Linux |
| Leitor para iPhone e iPad | [`apps/ios`](apps/ios) | Primeira versão em SwiftUI, sobre o mesmo motor |
| Impressora `.md` | [`printer`](printer/README.pt-BR.md) | Protótipos para macOS, Windows, Linux e Android |

O leitor para Android ainda não existe. Veja a [arquitetura](docs/architecture.md).

## Leitor

Requer Rust 1.95 ou posterior. No Linux, instale também `libgtk-3-dev`.

```sh
cargo run --release -p mdsuite-reader -- arquivo.md
```

- Abre um arquivo ou uma pasta inteira pelos botões, por `Ctrl+O` e `Ctrl+Shift+O` (`Cmd` no macOS), arrastando para a janela ou pela linha de comando.
- Ao abrir uma pasta, lista os arquivos Markdown dela e das subpastas, com filtro por nome. Pastas ocultas, `node_modules` e `target` ficam de fora.
- Mostra tabelas, listas de tarefas, notas de rodapé, código colorido e imagens locais.
- Recarrega o arquivo quando outro programa o altera.
- Não acessa a rede sozinho: imagens remotas aparecem como link. Links do documento nunca abrem programas.

### Instalar no Mac

```sh
apps/reader/macos/install.sh --default
printer/packaging/macos/install.sh --default
```

O primeiro comando instala o `MdSuite.app` em `/Applications` e o torna o aplicativo padrão para `.md`. O segundo adiciona a impressora "Markdown Virtual Printer", que aparece no diálogo de impressão de qualquer aplicativo, e a torna padrão. Sem `--default`, eles só instalam. Para remover a impressora, use `printer/packaging/macos/uninstall.sh`.

## iPhone e iPad

Requer o Xcode 26 ou posterior, o [rustup](https://rustup.rs) e os alvos do iOS:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
open apps/ios/MdSuite.xcodeproj
```

Escolha um simulador e clique em Run. Para usar um aparelho, escolha antes o seu time em Signing & Capabilities. O iOS libera só o arquivo escolhido, então as imagens ao lado dele aparecem como texto.

## Testes

```sh
cargo test -p mdsuite-engine -p mdsuite-ffi -p mdsuite-reader -p printer-core -p mdvp-ipp-adapter
cargo test --release -p mdsuite-reader -- --ignored --nocapture   # mede um arquivo grande
```

A fonte Source Sans 3, incluída no leitor, usa a licença [OFL 1.1](apps/reader/assets/SourceSans3-OFL.txt). O restante usa a [licença MIT](LICENSE).
