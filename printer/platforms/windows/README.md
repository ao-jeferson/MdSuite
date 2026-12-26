# Windows Print Support virtual printer

Windows adapter status: **experimental; Windows 11 24H2 (build 26100) or later; printer registration and end-to-end printing are not yet host-validated.**

The app uses Microsoft's Print Support Virtual Printer architecture. Windows registers the virtual printer from the MSIX manifest, sends OXPS jobs to the app, shows the `.md` Save As dialog, and exposes **Keep formatting** through the print ticket. This is the native Windows printer API already intended for the project; the missing part is trusted distribution and host validation.

## Public installation through Microsoft Store

The current GitHub Release cannot contain a self-signed MSIX as a public installer. Microsoft Store submission re-signs an accepted MSIX with a Microsoft-trusted signature, so end users do not need to import a publisher certificate. The local developer ZIP is only for testing.

1. Create a Microsoft Partner Center developer account, reserve the app name, and copy the package **Name** and **Publisher** identities from its app identity page.
2. Add them as GitHub Actions repository variables `WINDOWS_STORE_PACKAGE_NAME` and `WINDOWS_STORE_PUBLISHER`. Optionally set `WINDOWS_STORE_PUBLISHER_DISPLAY_NAME`.
3. Create a version tag. The release workflow builds an MSIX artifact named `mdvp-windows-store-submission`; it is not attached to GitHub Releases.
4. Upload the artifact to the reserved Partner Center submission and complete Microsoft's certification process. Microsoft signs the published package.
5. Users install the app from its Store listing; the Store manages package trust and per-user installation.

This submission step is manual: the repository does not have Partner Center credentials or a reserved app identity configured. Store policy and device management can still restrict app installation.

## Developer preview

Branch/PR builds produce a ZIP containing a temporary self-signed package and user-scoped install/uninstall scripts. It is not for public distribution. Self-signed MSIX trust may be rejected by Windows or device policy; the script does not elevate or alter machine-wide trust. Use only on a test machine.

## Português (Brasil)

Estado do adaptador Windows: **experimental; requer Windows 11 24H2 (build 26100) ou posterior; registro da impressora e impressão completa ainda não foram validados em um Windows real.**

O app usa a arquitetura nativa **Print Support Virtual Printer** da Microsoft. O Windows registra a impressora a partir do manifesto MSIX, envia trabalhos OXPS ao app, mostra o diálogo para salvar `.md` e lê **Manter formatação** das opções de impressão. A API nativa já está implementada; falta uma distribuição confiável e a validação no sistema.

## Instalação pública pela Microsoft Store

O GitHub Release não deve distribuir o MSIX autoassinado de desenvolvimento. A Microsoft Store assina novamente o pacote aprovado, então o usuário final não precisa importar um certificado.

1. Crie uma conta de desenvolvedor no Microsoft Partner Center, reserve o nome do app e copie as identidades **Name** e **Publisher** do pacote.
2. Configure-as como variáveis de repositório do GitHub Actions `WINDOWS_STORE_PACKAGE_NAME` e `WINDOWS_STORE_PUBLISHER`. Opcionalmente, configure `WINDOWS_STORE_PUBLISHER_DISPLAY_NAME`.
3. Crie uma tag de versão. O workflow gera o artefato MSIX `mdvp-windows-store-submission`, separado dos arquivos públicos do GitHub Release.
4. Envie o artefato à submissão reservada no Partner Center e conclua a certificação da Microsoft. A Microsoft assina o pacote publicado.
5. Os usuários instalam pela página do app na Store; a Microsoft gerencia a assinatura e a instalação por usuário.

A submissão é manual porque este repositório não tem credenciais do Partner Center nem identidade de app reservada. Políticas da Store e gerenciamento do dispositivo ainda podem restringir instalações.

## Prévia para desenvolvedores

Builds de branch/PR geram um ZIP com pacote autoassinado temporário e scripts de instalação/remoção no perfil do usuário. Não o distribua publicamente. O Windows ou a política do dispositivo pode recusar certificados autoassinados; o script não eleva privilégios nem altera a confiança da máquina. Use somente em máquina de teste.
