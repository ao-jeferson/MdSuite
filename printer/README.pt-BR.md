# Markdown Virtual Printer

**Imprima em Markdown pelo diálogo nativo de impressão.**

Uma impressora virtual livre, feita para aparecer junto às impressoras físicas no diálogo do sistema. Os aplicativos enviam trabalhos pelo fluxo nativo de impressão; a impressora gera um documento Markdown e abre a janela do sistema para salvá-lo.

Prioridade de desenvolvimento: macOS, Windows e depois Linux. Um protótipo experimental de serviço de impressão nativo para Android já compila na CI e ainda precisa ser validado em dispositivo; iOS permanece no roadmap, sem previsão.

O núcleo compartilhado em Rust lê o documento recebido pela fila de impressão e gera Markdown. A caixa **Manter formatação**, marcada por padrão, organiza o texto legível como relatório; desmarcada, mantém o texto extraído como código-fonte Markdown. No protótipo IPP para macOS/Linux, essa escolha aparece por enquanto como dois destinos de impressora; ainda falta implementar uma opção personalizada no diálogo de impressão. A fila pode achatar a semântica do documento, então nem sempre é possível reconstruir a aparência visual exata.

## Estado do desenvolvimento

O núcleo compartilhado em Rust tem adaptadores próprios por sistema. Um protótipo de impressora IPP local em Rust está em desenvolvimento para macOS e Linux; os pacotes CUPS da release ainda são experimentais e não foram substituídos. Consulte o [ROADMAP.md](ROADMAP.md) e as [notas do adaptador](crates/ipp-adapter/README.md) para ver o estado por sistema.

Contribuições: pull requests são bem-vindos. Consulte [CONTRIBUTING.md](CONTRIBUTING.md), [ROADMAP.md](ROADMAP.md) e [docs/BRANCHING.md](docs/BRANCHING.md).

[English](README.md) · [Arquitetura](docs/architecture.md) · [Processo de releases](docs/releases.md) · Licença MIT.

Protótipos por sistema: [adaptador IPP para macOS/Linux](crates/ipp-adapter/README.md) · [Windows](platforms/windows/README.md) · [Android](platforms/android/README.md).
