# Publicar o MdSuite nas lojas

Esta pasta reúne o que falta para enviar o leitor à Google Play e à Microsoft Store. Nada é publicado sem a sua confirmação explícita, e as contas de desenvolvedor são criadas por você.

- Textos da listagem, em português e inglês: [listagem.md](listagem.md)
- Política de privacidade: [../privacidade.md](../privacidade.md). Ela precisa de uma URL pública para as duas lojas. Sugestão: publicar no site da Hadestech ou pela página do repositório.

## Google Play (Android)

**Você precisa fazer:**

1. Criar a conta de desenvolvedor no Google Play Console (taxa única de US$ 25, com verificação de identidade). Para contas pessoais novas, o Google costuma exigir um teste fechado com 12 pessoas por 14 dias antes da produção (confira a regra atual no Play Console).
2. Confirmar a chave de upload do app. A chave existente (`mdsuite.p12`, alias `mdsuite`) pode ser usada para assinar o AAB; guarde a senha fora do repositório.
3. Decidir se a publicação será pela conta pessoal ou por uma conta da Hadestech.

**Técnico, pendente:**

- Gerar um **AAB** (`bundleRelease`), que é o formato exigido pela Play. O workflow atual gera só APK.
- Confirmar o `applicationId` `io.github.ao_jeferson.mdsuite`. Ele não pode mudar depois da publicação.
- `minSdk` 26 e `targetSdk` 36 estão configurados, o que atende às exigências atuais.
- Preencher no Play Console: ficha da listagem, classificação de conteúdo, público-alvo (não destinado a crianças), política de privacidade e a declaração de segurança de dados (sem coleta).
- Enviar capturas de tela de celular (pelo menos 2) e o ícone de 512 × 512.

## Microsoft Store (Windows)

**Você precisa fazer:**

1. Criar a conta de desenvolvedor no Partner Center. A taxa é única (individual ou empresa) e exige verificação.
2. Reservar o nome "MdSuite" no Partner Center.

**Técnico, pendente:**

- O app está como pacote **não empacotado** (`WindowsPackageType=None`). A Store exige **MSIX**. Será preciso ativar o empacotamento no `MdSuite.csproj` e gerar o `.msixupload`.
- A Microsoft assina o MSIX enviado à Store, então a Store não depende do SignPath. O SignPath continua sendo opção para o zip do GitHub.
- O `Package.appxmanifest` precisa do nome, da publisher e da versão reservados no Partner Center.
- Capturas de tela (pelo menos 1, de 1366 × 768 ou maior) e ícones da listagem.
- Requisito atual do Windows 10 1809 ou posterior (`TargetPlatformMinVersion` 10.0.17763.0 já configurado).

## Ordem sugerida

1. Você cria as contas.
2. Eu gero o AAB e o MSIX em uma branch, com os nomes reservados.
3. Você revisa os textos e a política de privacidade e confirma os dados.
4. Você envia para a faixa de teste interno (Play) e para envio de pré-certificação (Store).
5. Publicação só depois da sua confirmação.
