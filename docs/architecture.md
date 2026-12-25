# Arquitetura

```text
arquivo .md ──> motor: decode + parse ──> Document ──> leitor (egui)
                                             └──> mdsuite-ffi: JSON ──> app iOS (SwiftUI)
trabalho de impressão ──> printer-core: texto do PDF ──> motor: format_as_markdown ──> arquivo .md
```

## Motor (`crates/mdsuite-engine`)

Não lê arquivos, não abre janelas e não acessa a rede. Cada aplicativo cuida disso. `parse` devolve uma árvore de blocos que não depende de interface, e limita o aninhamento para que um arquivo malicioso não esgote a pilha.

## Leitor (`apps/reader`)

A interface usa [egui](https://github.com/emilk/egui), que desenha a janela diretamente em Rust, sem navegador embutido, e funciona em macOS, Windows e Linux. Em troca, os botões não são os controles padrão de cada sistema. O seletor de arquivos é o do sistema.

O leitor guarda a altura de cada bloco e só desenha os visíveis. Os blocos abaixo da tela são medidos aos poucos, com um limite de tempo por quadro, para que arquivos grandes abram na hora.

## iPhone e iPad (`apps/ios`)

O app usa SwiftUI e recebe o documento do motor em JSON, por `crates/mdsuite-ffi`. O egui não serve aqui por enquanto: ele depende do winit, que ainda não publicou o suporte ao [ciclo de vida de cenas](https://github.com/rust-windowing/winit/pull/4723) exigido de apps compilados com o SDK do iOS 27.

## Impressora (`printer`)

Veio de [markdown-virtual-printer](https://github.com/ao-jeferson/markdown-virtual-printer), com o histórico de commits. Os adaptadores de cada sistema estão descritos em [`printer/docs/architecture.md`](../printer/docs/architecture.md). As versões da impressora usam tags `printer-vX.Y.Z`.
