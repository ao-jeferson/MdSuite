# Versões para distribuição

Uma tag `vX.Y.Z` na `main` executa [`release.yml`](../.github/workflows/release.yml), que compila, assina, testa e publica os arquivos na página de releases do GitHub.

```sh
git tag v0.1.0 && git push origin v0.1.0
```

| Arquivo | Conteúdo | Assinatura |
|---|---|---|
| `MdSuite-X.Y.Z-macos-arm64.dmg` | Leitor para Mac com Apple Silicon | Developer ID, com notarização |
| `MdSuite-Printer-X.Y.Z-macos-arm64.pkg` | Impressora para Mac | Developer ID, com notarização |
| `MdSuite-X.Y.Z-windows-x64.zip` | Leitor para Windows | Authenticode, pelo SignPath |
| `MdSuite-X.Y.Z-android.apk` | Leitor para Android | Chave própria do projeto |
| `MdSuite-Printer-X.Y.Z-android.apk` | Impressora para Android | A mesma chave |
| `MdSuite-X.Y.Z-linux-amd64.deb` | Leitor para Ubuntu 24.04 e Debian 13 ou posteriores | Atestado do GitHub |

Todos os arquivos recebem um [atestado do GitHub](https://docs.github.com/en/actions/concepts/security/artifact-attestations), que prova que foram compilados neste repositório. Ele não precisa de credencial. Para conferir: `gh attestation verify ARQUIVO --repo ao-jeferson/MdSuite`.

Um arquivo só entra na release quando a assinatura do sistema dele está configurada. Os outros ficam nos artefatos da execução, com o nome `unsigned-*`, para teste. Se o GitHub não tiver um Mac disponível, a release sai sem os arquivos de Mac; execute de novo os jobs que não rodaram antes de criar a próxima tag.

As impressoras para Windows e Linux ainda não entram. A do Windows depende da Microsoft Store, e o pacote de Linux ainda usa o backend antigo do CUPS. O leitor para iPhone e iPad só pode ser distribuído pela App Store ou pelo TestFlight.

## Credenciais

Cadastre em **Settings → Secrets and variables → Actions**. Nunca envie uma chave por chat nem a coloque no repositório.

### Android

Crie a chave uma vez e guarde uma cópia do arquivo e da senha. Sem ela, quem instalou o app não consegue atualizar.

```sh
keytool -genkeypair -keystore mdsuite.p12 -storetype PKCS12 -alias mdsuite \
  -keyalg RSA -keysize 4096 -validity 10000 -dname CN=MdSuite
base64 -i mdsuite.p12 | gh secret set ANDROID_KEYSTORE --repo ao-jeferson/MdSuite
gh secret set ANDROID_KEYSTORE_PASSWORD --repo ao-jeferson/MdSuite
```

No Brasil, o Android também exige desde 30 de setembro de 2026 que o desenvolvedor [registre o app](https://developer.android.com/developer-verification/guides), mesmo fora da Play Store. A conta completa custa US$ 25 e pede um documento. A conta limitada é gratuita e vale para até 50 aparelhos. Sem o registro, a pessoa precisa passar por um processo avançado para instalar.

### Mac

Requer o [Apple Developer Program](https://developer.apple.com/programs/).

| Segredo | Valor |
|---|---|
| `APPLE_CERTIFICATES` | Arquivo `.p12` em base64 com os certificados "Developer ID Application" e "Developer ID Installer" e as chaves deles |
| `APPLE_CERTIFICATES_PASSWORD` | Senha do `.p12` |
| `APPLE_API_KEY` | Texto do arquivo `.p8` de uma chave de equipe da API do App Store Connect |
| `APPLE_API_KEY_ID` | Identificador dessa chave |
| `APPLE_API_ISSUER` | Issuer ID da mesma página |

### Windows

O [SignPath Foundation](https://signpath.org/terms) assina projetos de código aberto sem custo. Ele exige que o projeto já tenha uma versão publicada no formato a assinar e alguma reputação, e decide caso a caso. O Artifact Signing da Microsoft não atende o Brasil.

Depois da aprovação, crie no SignPath o projeto `MdSuite` com a política `release-signing`, configure a assinatura de `MdSuite.exe`, `MdSuite.dll` e `mdsuite_ffi.dll` dentro da pasta `MdSuite` do zip e cadastre:

| Nome | Tipo |
|---|---|
| `SIGNPATH_API_TOKEN` | Segredo |
| `SIGNPATH_ORGANIZATION_ID` | Variável |

Cada release espera até uma hora pela aprovação da assinatura no SignPath.
