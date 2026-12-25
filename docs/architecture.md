# Arquitetura

```text
arquivo .md ──> motor: decode + parse ──> Document ──> leitor de Windows e Linux
                                             └──> mdsuite-ffi: JSON ──> leitor de Mac, iPhone e iPad (SwiftUI)
trabalho de impressão ──> printer-core: texto do PDF ──> motor: format_as_markdown ──> arquivo .md
```

## Motor (`crates/mdsuite-engine`)

Não lê arquivos, não abre janelas e não acessa a rede. Cada aplicativo cuida disso. `parse` devolve uma árvore de blocos que não depende de interface, e limita o aninhamento para que um arquivo malicioso não esgote a pilha.

## Leitores

Cada sistema tem a sua interface, com os controles nativos dele, sobre o mesmo motor: SwiftUI no Mac, no iPhone e no iPad; GTK no Linux; WinUI no Windows; Compose no Android. As três últimas ainda não existem.

**Mac, iPhone e iPad (`apps/apple`).** Um só projeto do Xcode. O app recebe o documento do motor em JSON, por `crates/mdsuite-ffi`. Só a janela muda entre o Mac e os aparelhos móveis.

**Windows e Linux (`apps/reader`).** Interface provisória em [egui](https://github.com/emilk/egui), que desenha a janela diretamente em Rust. Ela guarda a altura de cada bloco e só desenha os visíveis. Os blocos abaixo da tela são medidos aos poucos, com um limite de tempo por quadro, para que arquivos grandes abram na hora.

## Impressora (`printer`)

Veio de [markdown-virtual-printer](https://github.com/ao-jeferson/markdown-virtual-printer), com o histórico de commits. Os adaptadores de cada sistema estão descritos em [`printer/docs/architecture.md`](../printer/docs/architecture.md). As versões da impressora usam tags `printer-vX.Y.Z`.
