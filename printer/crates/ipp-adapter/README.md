# Rust IPP adapter prototype

This binary is the first user-session print adapter prototype for macOS and Linux. It binds only to `127.0.0.1:8631`, has mDNS disabled, accepts only PDF/plain text/Markdown MIME types, and passes print jobs to the shared Rust core. It hands jobs to a helper in the logged-in user's session, which invokes the native save picker; this dialog-to-file flow is not yet verified end to end. It does not install a CUPS backend or PPD and does not require SIP changes.

The server currently exposes two destinations:

- **Markdown Virtual Printer (Report)** — formatted report output.
- **Markdown Virtual Printer (Markdown source)** — extracted Markdown source.

These two destinations represent the formatting choice because this generic IPP adapter does not yet expose a per-job custom checkbox consistently in macOS/Linux print dialogs. Windows retains its own native print option.

## Build and run locally

Build the Rust user-session agent and the adapter, then run the adapter as the logged-in desktop user:

```sh
cargo build -p printer-core --features desktop-ui,unix-printer --bin mdvp-agent
cargo run -p mdvp-ipp-adapter --features unix-adapter
```

The adapter starts the native save-dialog agent in a separate process and communicates through a private same-user socket with mode `0600`. The IPP service only listens on loopback. A queue must be added through the operating system's printer settings or CUPS administration. For a temporary CUPS queue, the IPP URLs are:

```text
ipp://127.0.0.1:8631/ipp/print/mdvp_report
ipp://127.0.0.1:8631/ipp/print/mdvp_source
```

Do not expose port 8631 to the network. This is a development prototype: the operating-system print dialogs, print formats selected by each client, cancellation behavior, and install/uninstall lifecycle still need validation on macOS and Linux hosts. The adapter uses the MIT-licensed `ipp-printer-app` crate pinned to 0.10.0 with its mDNS feature disabled; review that dependency again before a stable release.

The adapter does not yet claim IPP Everywhere certification. It advertises the document formats the converter can currently process; it does not implement required raster formats.

## Português (Brasil)

Este binário é o primeiro protótipo de impressão para macOS e Linux executado na sessão do usuário. Ele escuta somente em `127.0.0.1:8631`, mantém mDNS desativado, aceita apenas PDF/texto/Markdown e envia o trabalho ao núcleo Rust. O agente da sessão chama o seletor nativo para salvar o arquivo, mas esse fluxo ainda não foi validado de ponta a ponta. Não instala backend CUPS nem arquivo PPD e não exige alterar o SIP.

O protótipo mostra dois destinos: **Markdown Virtual Printer (Report)** para relatório formatado e **Markdown Virtual Printer (Markdown source)** para o código-fonte Markdown. Por enquanto, a escolha é feita no seletor de impressora; ainda não existe uma caixa nativa por trabalho nesses dois sistemas.

Compile o agente nativo de salvamento e o adaptador e execute o adaptador como usuário da sessão gráfica: `cargo build -p printer-core --features desktop-ui,unix-printer --bin mdvp-agent` e `cargo run -p mdvp-ipp-adapter --features unix-adapter`. O adaptador inicia o agente em outro processo e se comunica por um socket privado do mesmo usuário, com permissão `0600`. Depois, adicione uma fila IPP apontando para um dos endereços listados acima. Não exponha a porta 8631 à rede.

O fluxo dos diálogos de impressão, os formatos enviados por cada sistema, o cancelamento e o ciclo de instalação/remoção ainda precisam ser validados em macOS e Linux. A dependência `ipp-printer-app` é MIT e está fixada em 0.10.0; ela deve ser revisada novamente antes de uma release estável. Este protótipo ainda não é certificado como IPP Everywhere e não processa formatos raster obrigatórios pelo padrão.
