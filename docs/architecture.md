# Arquitetura

```text
arquivo .md ──> motor: decode + parse ──> Document ──> leitor de Linux (GTK) e de Windows
                                             └──> mdsuite-ffi: JSON ──> leitor de Mac, iPhone e iPad (SwiftUI)
trabalho de impressão ──> printer-core: desenho do PDF ──> blocos na ordem de leitura ──> arquivo .md e imagens
```

## Motor (`crates/mdsuite-engine`)

Não lê arquivos, não abre janelas e não acessa a rede. Cada aplicativo cuida disso. `parse` devolve uma árvore de blocos que não depende de interface, e limita o aninhamento para que um arquivo malicioso não esgote a pilha.

## Leitores

Cada sistema tem a sua interface, com os controles nativos dele, sobre o mesmo motor: SwiftUI no Mac, no iPhone e no iPad; GTK no Linux; WinUI no Windows; Compose no Android. As duas últimas ainda não existem. As cores dos leitores de computador ficam em `crates/mdsuite-desktop`, junto com a busca de arquivos, os links e os textos da interface.

**Mac, iPhone e iPad (`apps/apple`).** Um só projeto do Xcode. O app recebe o documento do motor em JSON, por `crates/mdsuite-ffi`. Só a janela muda entre o Mac e os aparelhos móveis.

**Linux (`apps/linux`).** GTK 4 e libadwaita. O documento inteiro fica em um único `TextView`, então a seleção atravessa os blocos e o GTK só organiza a parte visível. As tabelas são widgets; em documentos com muitas, elas são criadas conforme a leitura chega perto.

**Windows (`apps/reader`).** Interface provisória em [egui](https://github.com/emilk/egui), que desenha a janela diretamente em Rust. Também abre no Linux e no Mac. Ela guarda a altura de cada bloco e só desenha os visíveis. Os blocos abaixo da tela são medidos aos poucos, com um limite de tempo por quadro, para que arquivos grandes abram na hora.

## Impressora (`printer`)

Veio de [markdown-virtual-printer](https://github.com/ao-jeferson/markdown-virtual-printer), com o histórico de commits. Os adaptadores de cada sistema estão descritos em [`printer/docs/architecture.md`](../printer/docs/architecture.md). As versões da impressora usam tags `printer-vX.Y.Z`.
