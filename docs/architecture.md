# Arquitetura

```text
arquivo .md ──> motor: decode + parse ──> Document ──> leitor de Linux (GTK)
                                             ├──> mdsuite-ffi: JSON ──> leitores de Mac, iPhone e iPad (SwiftUI) e de Windows (WinUI)
                                             └──> JNI: JSON ──> leitor de Android (Compose)
trabalho de impressão ──> printer-core: desenho do PDF ──> blocos na ordem de leitura ──> arquivo .md e imagens
```

## Motor (`crates/mdsuite-engine`)

Não lê arquivos, não abre janelas e não acessa a rede. Cada aplicativo cuida disso. `parse` devolve uma árvore de blocos que não depende de interface, e limita o aninhamento para que um arquivo malicioso não esgote a pilha.

## Leitores

Cada sistema tem a sua interface, com os controles nativos dele, sobre o mesmo motor: SwiftUI no Mac, no iPhone e no iPad; GTK no Linux; WinUI no Windows; Compose no Android. Os leitores em Rust (`apps/linux` e `apps/reader`) dividem as cores, a busca de arquivos, os links e os textos em `crates/mdsuite-desktop`.

**Mac, iPhone e iPad (`apps/apple`).** Um só projeto do Xcode. O app recebe o documento do motor em JSON, por `crates/mdsuite-ffi`. Só a janela muda entre o Mac e os aparelhos móveis.

**Linux (`apps/linux`).** GTK 4 e libadwaita. O documento inteiro fica em um único `TextView`, então a seleção atravessa os blocos e o GTK só organiza a parte visível. As tabelas são widgets; em documentos com muitas, elas são criadas conforme a leitura chega perto.

**Windows (`apps/windows`).** WinUI 3 em C#, sem empacotamento e com tudo o que precisa na própria pasta. Usa a mesma biblioteca C do leitor de Mac. Só as linhas visíveis do documento são criadas.

**Android (`apps/android`).** Kotlin e Jetpack Compose. O crate em `apps/android/engine` entrega o documento em JSON por JNI. Os arquivos chegam pelo seletor do sistema ou por outro aplicativo, sem permissão de acesso ao armazenamento.

**egui (`apps/reader`).** A primeira interface, em [egui](https://github.com/emilk/egui). Desenha a janela diretamente em Rust e abre no Windows, no Linux e no Mac.

## Impressora (`printer`)

Veio de [markdown-virtual-printer](https://github.com/ao-jeferson/markdown-virtual-printer), com o histórico de commits. Os adaptadores de cada sistema estão descritos em [`printer/docs/architecture.md`](../printer/docs/architecture.md). As versões da impressora usam tags `printer-vX.Y.Z`.
