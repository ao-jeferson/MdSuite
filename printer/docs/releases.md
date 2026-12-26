# Processo de releases

## Versões e notas

Usamos Semantic Versioning quando a compatibilidade do CLI estiver estabilizada: `MAJOR.MINOR.PATCH`. Antes de `1.0.0`, mudanças incompatíveis podem ocorrer entre versões menores e devem estar destacadas nas notas.

Cada release deve incluir resumo, mudanças, correções, limitações conhecidas, instruções de instalação/atualização e links para código e arquivos distribuídos. O `CHANGELOG.md` mantém o histórico no repositório.

## Preparação

1. Revise Issues e roadmap concluídos para a versão.
2. Atualize a versão em `crates/printer-core/Cargo.toml` e as entradas de `CHANGELOG.md`.
3. Revise dependências, documentação e sistemas suportados.
4. Crie uma tag anotada `printer-vX.Y.Z` em `main` e publique uma GitHub Release com as notas.
5. Anexe os pacotes nativos gerados pela automação e informe hashes.

O GitHub Actions valida o núcleo e produz artefatos experimentais. Uma tag Windows gera um MSIX de submissão assinado temporariamente para o Partner Center; **não é um instalador para entregar pelo GitHub**. O Microsoft Store re-assina o pacote aprovado e distribui o app aos usuários. As variáveis de repositório `WINDOWS_STORE_PACKAGE_NAME` e `WINDOWS_STORE_PUBLISHER` devem conter exatamente as identidades do app reservadas no Partner Center; `WINDOWS_STORE_PUBLISHER_DISPLAY_NAME` pode definir o nome público. A prévia de branch/PR continua usando identidade genérica e certificado temporário, sem confiança para distribuição.

O `.pkg` macOS atual não é assinado/notarizado e ainda usa o backend CUPS antigo que falha com SIP; não o distribua como instalação funcional. A release Linux continua no modelo backend/PPD de sistema e ainda não tem assinatura de arquivo/repositório. O APK Android é assinado para depuração. Impressoras e fluxos completos ainda precisam de validação por sistema.

### Signing requirements / Requisitos de assinatura

- **Windows:** distribuição pública seguirá pela Microsoft Store: ela assina os MSIX submetidos após aprovação, sem exigir que o projeto compre/guarde uma chave de assinatura confiável. O Partner Center e a reserva das identidades do app ainda precisam ser configurados. O certificado temporário do workflow é somente para assinar o artefato que será submetido; nunca o distribua como instalador público.
- **macOS:** precisa de `Developer ID Installer` para o `.pkg`, assinatura dos binários quando aplicável e notarização Apple. Esse material não está configurado neste repositório.
- **Linux:** publique a chave pública e assine metadados de um repositório APT ou distribua assinatura destacada GPG do `.deb`; uma assinatura isolada não torna a instalação confiável sem o usuário confiar na chave. A chave de release ainda não está configurada.
- **Android:** o APK existente é debug-signed; distribuição de release precisa de keystore de produção em segredo do Actions.

O job que publica uma GitHub Release exige `PUBLISH_SIGNED_RELEASES=true` e as quatro variáveis `MACOS_RELEASE_READY`, `WINDOWS_RELEASE_READY`, `LINUX_RELEASE_READY` e `ANDROID_RELEASE_READY` definidas como `true`. Deixe-as desativadas até cada sistema ter integração de impressão funcional, assinatura de produção e validação ponta a ponta. A submissão Windows exige uma conta Partner Center e uma reserva de app; isso não é automatizado pela esteira. O artefato Windows de submissão à Store fica fora dos assets públicos da GitHub Release.

Nunca envie chaves privadas, PFX, P12 ou senhas pelo chat nem as comite no repositório. Configure variáveis e segredos diretamente em **GitHub → Settings → Secrets and variables → Actions**. Não publique pacote de um sistema cuja integração de impressão ainda esteja quebrada.

Quando o GitHub não tem um Mac disponível, o job do macOS é cancelado sem rodar. Isso não bloqueia o PR nem a publicação: a release sai sem o pacote do macOS e o job `mac-result` registra um aviso. Se o job rodar e falhar, `mac-result` falha e a publicação para.
