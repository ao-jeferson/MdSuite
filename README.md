# MdSuite

Suíte Markdown nativa sobre um motor único em Rust.

| Parte | Pasta | Estado |
|---|---|---|
| Motor | [`crates/mdsuite-engine`](crates/mdsuite-engine) | Usado pelo leitor e pela impressora |
| Leitor para Mac, iPhone e iPad | [`apps/apple`](apps/apple) | SwiftUI |
| Leitor para Linux | [`apps/linux`](apps/linux) | GTK 4 e libadwaita |
| Leitor para Windows | [`apps/reader`](apps/reader) | Interface provisória em egui; será trocada por WinUI |
| Impressora `.md` | [`printer`](printer/README.pt-BR.md) | Protótipos para macOS, Windows, Linux e Android |

O leitor para Android ainda não existe. Veja a [arquitetura](docs/architecture.md).

## Leitor para Linux

Requer Rust 1.95 ou posterior, GTK 4.14 e libadwaita 1.5 (Ubuntu 24.04 ou equivalente). No Debian e no Ubuntu, instale `libgtk-4-dev` e `libadwaita-1-dev`.

```sh
cargo run --release -p mdsuite-linux -- arquivo.md
apps/linux/install.sh --default
```

O segundo comando instala o leitor em `~/.local`, sem `sudo`, e o torna o aplicativo padrão para `.md`. Sem `--default`, ele só instala.

## Leitor para Windows

```sh
cargo run --release -p mdsuite-reader -- arquivo.md
```

## O que os leitores fazem

- Abre um arquivo ou uma pasta inteira pelos botões, por `Ctrl+O` e `Ctrl+Shift+O`, arrastando para a janela ou pela linha de comando.
- Ao abrir uma pasta, lista os arquivos Markdown dela e das subpastas, com filtro por nome. Pastas ocultas, `node_modules` e `target` ficam de fora.
- Mostra tabelas, listas de tarefas, notas de rodapé, código colorido e imagens locais.
- Recarrega o arquivo quando outro programa o altera.
- Não acessa a rede sozinho: imagens remotas aparecem como link. Links do documento nunca abrem programas.

## Mac, iPhone e iPad

Requer o Xcode 26 ou posterior e o [rustup](https://rustup.rs). Para instalar no Mac:

```sh
apps/apple/macos/install.sh --default
printer/packaging/macos/install.sh --default
```

O primeiro comando instala o `MdSuite.app` em `/Applications` e o torna o aplicativo padrão para `.md`. O segundo adiciona a impressora "Markdown Virtual Printer", que aparece no diálogo de impressão de qualquer aplicativo, e a torna padrão. Sem `--default`, eles só instalam. Para remover a impressora, use `printer/packaging/macos/uninstall.sh`.

Para o iPhone e o iPad:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
open apps/apple/MdSuite.xcodeproj
```

Escolha um simulador e clique em Run. Para usar um aparelho, escolha antes o seu time em Signing & Capabilities. O iOS libera só o arquivo ou a pasta que você escolheu, então as imagens aparecem como texto.

## Testes

```sh
cargo test -p mdsuite-engine -p mdsuite-ffi -p mdsuite-reader -p printer-core -p mdvp-ipp-adapter
cargo test --release -p mdsuite-reader -- --ignored --nocapture   # mede um arquivo grande
```

A fonte Source Sans 3, incluída no leitor, usa a licença [OFL 1.1](apps/reader/assets/SourceSans3-OFL.txt). O restante usa a [licença MIT](LICENSE).
