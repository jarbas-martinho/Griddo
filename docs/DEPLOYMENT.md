# Usar, desenvolver e publicar

Para ver o Griddo funcionando sem iPhone e sem instalar Rust nem Node, basta o Docker:

```text
docker compose up --build
```

A interface abre em `http://127.0.0.1:5173`, com iPhones simulados. As outras formas estão abaixo.

## Usar

Os instaladores ficam na [página de versões](https://github.com/jarbas-martinho/Griddo/releases). As versões 0.x são de teste: faça antes um backup completo do iPhone.

| Sistema | Instalador | O que mais é preciso |
|---|---|---|
| Windows (x64) | `.exe` ou `.msi` | App "Dispositivos Apple", da Microsoft Store, aberto ao menos uma vez |
| Linux (x64) | `.deb`, `.rpm` ou `.AppImage` | `usbmuxd`. O `.deb` e o `.rpm` o trazem como dependência, o `.AppImage` não. O `.AppImage` também precisa de permissão para executar (`chmod +x`) e do FUSE. Sem o FUSE, abra-o com `APPIMAGE_EXTRACT_AND_RUN=1` |
| macOS 13.3 ou mais novo | `.dmg`, um para Apple Silicon e outro para Intel | Nada |

O `.exe` instala só para a conta atual. O programa para Linux é montado no Ubuntu 22.04 e não abre em sistemas com uma `glibc` mais antiga que a dele.

**O que já foi testado:**

- Com um iPhone real, no iOS 27.3 e no Windows 11: encontrar, ler, gravar e restaurar as telas. Uma pessoa também usou a janela instalada, que mostrou sozinha os prints novos.
- Só no iPhone simulado: a remoção de apps, o primeiro "Confiar neste computador?", os widgets do Claude, as fotos e a saúde. O que falta conferir está no [roteiro do planejamento](ROADMAP.md#widgets-fotos-e-saúde-o-que-falta-conferir).
- A janela, com o iPhone simulado: o caminho inteiro, do conectar ao restaurar, no Windows, no macOS e no Linux, sem uma pessoa ao teclado. No Linux, também em um Ubuntu 26.04 de uso real, com o programa tirado do `.deb` e em uma tela virtual X11. O Wayland ainda não foi testado.
- O programa instalado, sem iPhone: abre no Windows Server 2025, no Ubuntu 22.04 e no macOS 26, em computadores do GitHub. O instalador para Intel foi aberto em um Mac com Apple Silicon, pela Rosetta.

### Instaladores sem assinatura

Nenhum instalador tem a assinatura de um editor reconhecido. O do macOS tem só uma assinatura local (ad hoc), que não identifica ninguém. Por isso o Windows e o macOS avisam que a origem é desconhecida, e cabe à pessoa decidir se abre.

Antes de abrir, compare o arquivo com a linha dele em `SHA256SUMS.txt`, que vem com cada versão:

| Sistema | Comando |
|---|---|
| Windows (PowerShell) | `Get-FileHash ARQUIVO` |
| Linux | `sha256sum --check --ignore-missing SHA256SUMS.txt` |
| macOS | `shasum -a 256 ARQUIVO` |

### Pastas e arquivos

`ID` é `io.github.jarbas-martinho.griddo`.

| Sistema | Dados | Log |
|---|---|---|
| Windows | `%LOCALAPPDATA%\ID` | `%LOCALAPPDATA%\ID\logs` |
| Linux | `~/.local/share/ID` | `~/.local/share/ID/logs` |
| macOS | `~/Library/Application Support/ID` | `~/Library/Logs/ID` |

No Linux, `XDG_DATA_HOME` muda o começo dos dois caminhos. No Windows e no Linux, o componente que desenha a janela também guarda arquivos na pasta de dados.

A pasta de dados guarda os ajustes (`settings.json`) as cópias das telas (`backups/`) e dos contatos (`contacts/`), os apelidos dos widgets (`widgets/`) e, se a pessoa ligar, o histórico da saúde (`health/`). O conteúdo de cada arquivo está em [DATA_DICTIONARY.md](DATA_DICTIONARY.md#onde-cada-coisa-fica).

**Ao desinstalar no Windows**, o desinstalador do `.exe` oferece "Remover dados do programa". Essa opção apaga a pasta de dados, com todas as cópias das telas e dos contatos. Para guardar as cópias, deixe a opção desmarcada ou copie `backups` e `contacts` antes. As chaves de IA, a senha dos contatos e o registro de confiança não são apagados: veja [como apagar tudo](SECURITY.md#os-direitos-da-pessoa).

## Desenvolver

### No navegador, com Docker

| Comando | O que faz |
|---|---|
| `docker compose up --build` | Abre a interface em `http://127.0.0.1:5173` |
| `docker compose up --build --watch` | O mesmo, e refaz as imagens quando muda o Rust, uma dependência ou a configuração do Vite |
| `docker build --target checks .` | Faz as conferências que rodam no Linux, inclusive os testes no navegador |

Uma mudança em `apps/desktop/src` aparece na hora. O programa que as pessoas instalam não roda no Docker, porque precisa da janela e do cabo.

Quem usa um registro próprio do npm acrescenta `--secret id=npmrc,src=CAMINHO_DO_NPMRC` ao `docker build`.

### Testar a conexão com os contatos

Este teste entra em uma conta do iCloud de verdade e conta os contatos. Os três comandos abaixo só leem e só mostram quantidades. Ele é para quem desenvolve: no programa, o lugar é a tela "Contatos".

1. Em [account.apple.com](https://account.apple.com), na seção "Início de sessão e segurança", escolha "Senhas específicas de apps" e crie uma. A conta precisa da autenticação de dois fatores.
2. Na raiz do projeto, rode um dos comandos abaixo e digite o e-mail e essa senha quando ele pedir. A senha não aparece.
3. No fim, cancele essa senha na mesma página.

| Comando | O que faz |
|---|---|
| `docker compose run --rm --build contacts` | Conecta e conta os cartões, sem ler nenhum |
| `docker compose run --rm --build contacts diagnosis` | Lê os cartões na memória e diz quantos telefones, nomes e repetidos dá para arrumar |
| `docker compose run --rm --build -v "CAMINHO_DO_ARQUIVO:/agenda.vcf:ro" contacts file /agenda.vcf` | O mesmo, com um arquivo exportado e sem entrar em conta nenhuma |

Com o Rust instalado, `cargo run -p griddo-contacts-icloud --example check` faz o mesmo que o primeiro. Os outros dois são `-- diagnosis` e `-- file agenda.vcf`.

#### Testar a gravação

**Este teste muda uma conta de verdade.** Use uma conta Apple de testes, não a sua. Ele só mexe em um contato chamado "griddo teste", e para se não houver exatamente um.

1. No iPhone, com a conta de testes, crie um contato com o nome "griddo teste", o telefone `11 90000-1234` e uma foto. Ponha-o em uma lista e espere um minuto.
2. Rode `docker compose run --rm --build contacts write-test` e entre como no teste acima.
3. Leia o antes e o depois. Digite `gravar` para seguir.
4. Confira o contato no iPhone: o nome, o telefone, a empresa, o endereço com bairro, as datas, a rede social, a foto e a lista.
5. De volta ao terminal, digite `desfazer`, e confira de novo.

No Docker, a cópia do contato some junto com o contêiner, então desfaça antes de sair. Com o Rust instalado, use `-- write-test` e diga em `GRIDDO_CONTACTS_COPIES` a pasta das cópias.

O que acontece com os dados está em [SECURITY.md](SECURITY.md#contatos), e os erros, em [INTEGRATIONS.md](INTEGRATIONS.md#contatos-do-icloud).

### Direto no computador

Instale:

- **Rust 1.97.0**, a versão da conferência automática. A mínima é a 1.94.1.
- **Node 24**, a versão da conferência automática. A mínima é a 22.22.2 ou, no Node 24, a 24.15.
- **O que o Tauri pede em cada sistema**, na [lista oficial](https://v2.tauri.app/start/prerequisites/). No Ubuntu:

```text
sudo apt-get install build-essential libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf xdg-utils
```

No Windows sem o NASM, defina `AWS_LC_SYS_PREBUILT_NASM=1` antes de compilar. A biblioteca que cifra a conversa com a IA (`aws-lc-sys`) tem partes em assembly, e a variável manda usar as que já vêm prontas.

Depois, baixe as bibliotecas da interface:

```text
cd apps/desktop
npm ci
```

Para trabalhar no navegador, com iPhones simulados, use dois terminais. O primeiro, na raiz:

```text
cargo run -p griddo-dev-server
```

O segundo, em `apps/desktop`:

```text
npm run dev
```

A interface abre em `http://127.0.0.1:5173`. O endereço aceita `?desk=NOME`: cada nome é um computador à parte, com iPhones, contatos e ajustes próprios. Nos "Contatos", qualquer e-mail e qualquer senha no formato `abcd-efgh-ijkl-mnop` entram em uma conta inventada.

Para abrir a janela de verdade, feche o programa instalado, porque só uma cópia do Griddo roda por vez, e use os comandos abaixo em `apps/desktop`. A janela alcança o iPhone que estiver no cabo e usa a mesma pasta de dados do programa instalado, com os ajustes e as cópias de quem já o usa.

| Comando | O que faz |
|---|---|
| `npm run tauri dev` | Abre a janela e recarrega a cada mudança. Feche antes o `npm run dev`, que ele liga sozinho |
| `npm run tauri build` | Monta os instaladores do sistema atual, em `target/release/bundle`, na raiz |

### Conferir antes de enviar

Na raiz:

```text
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
scripts/check-bindings.sh
node scripts/check-versions.mjs
```

Em `apps/desktop`:

```text
npm run typecheck
npm run lint
npm test
npm run build
npx playwright install --with-deps
npm run e2e
```

`check-bindings.sh` compara os tipos da interface com os do Rust. Se eles mudaram, o script deixa os novos no lugar, prontos para o commit. No Windows, rode-o no Git Bash.

Nenhum desses testes precisa de um iPhone. O que lê um aparelho real está em [crates/device/README.md](../crates/device/README.md#testes).

### Testes no navegador

Os testes de `apps/desktop/e2e` percorrem a interface com o serviço de verdade e iPhones simulados. Eles rodam em dois motores: o Chromium, que é o da janela no Windows, e o WebKit, que é o dela no Linux e no macOS. Cada teste usa uma [mesa](API.md#mesas) só dele.

| Comando, em `apps/desktop` | O que faz |
|---|---|
| `npm run e2e` | Roda todos, nos dois motores |
| `npm run e2e -- --project=webkit e2e/board.spec.ts` | Roda um arquivo, em um motor |
| `npm run e2e -- -g "parte do nome"` | Roda os testes com essas palavras no nome |
| `npx playwright show-report` | Abre o relatório da última execução |
| `npm run e2e:installed` | Só no Windows e no macOS: percorre a janela do programa que foi instalado pelo `.exe` ou pelo `.dmg`, com a demonstração |

- **Antes, rode `npm run build`.** Os testes usam a interface montada em `dist`, não os arquivos de `src`.
- **Eles precisam do Rust**, porque ligam o servidor de desenvolvimento sozinhos.
- **Feche antes o `cargo run -p griddo-dev-server` e o Docker Compose**, que usam o mesmo endereço, ou escolha outro com `GRIDDO_DEV_ADDRESS`. Um servidor já ligado só serve se tiver sido aberto com `GRIDDO_DEV_SITE`.
- **`npm run e2e:installed` não precisa de nada disso**, só do programa instalado e fechado. Ele muda o idioma nos ajustes desse programa e guarda cópias do iPhone de demonstração. Em um terminal de administrador do Windows, o WebView2 só deixa o teste entrar com o valor de registro que está em `installers.yml`. No macOS, o teste usa a janela como um leitor de tela: precisa das ferramentas de linha de comando do Xcode e que o Terminal possa controlar o computador, em Ajustes do Sistema > Privacidade e Segurança > Acessibilidade.

### Licenças

O Griddo é [MIT](../LICENSE). O texto vai no começo de `dist/notices.txt` e também nos pacotes `.deb` e `.rpm`, no lugar em que cada um guarda licenças. Os instaladores do Windows não pedem que a pessoa a aceite, porque a MIT não pede isso de quem só usa o programa.

O programa leva dentro dele o trabalho de centenas de projetos, e a maioria pede que a licença acompanhe cada cópia. Ao montar o programa, `scripts/notices.mjs` junta os textos do que entra nele naquele sistema: as bibliotecas do Rust e da interface, a fonte e os ícones. Eles ficam em `dist/notices.txt`, que vai com a interface e aparece em **Ajustes > Licenças das bibliotecas**. Quem abre a interface sem montar o programa vê ali um aviso de que os textos não vieram.

Para ver de uma vez os textos de todos os sistemas, na raiz, depois do `npm ci` em `apps/desktop`:

```text
node scripts/notices.mjs target/notices.txt
```

Se uma biblioteca vem sem o texto da licença e o script não o acha em outro lugar, a montagem para e o erro diz o nome dela. Nesse caso, guarde o texto no repositório, com os autores que ela cita, e ponha o caminho na lista `kept` do script, como está feito com a `rlibphonenumber`.

**O `.AppImage` leva também bibliotecas do sistema**, como o WebKitGTK e o GTK, tiradas do computador que o monta. Antes de montar os instaladores no Linux, `scripts/system-licenses.mjs` junta as licenças delas, que ficam dentro do arquivo em `/usr/share/doc` e `/usr/share/common-licenses`. Só um Debian ou um Ubuntu sabe dizer de quem é cada biblioteca: em outro sistema, o `.AppImage` sai sem essas licenças e não deve ser distribuído. Este comando, na raiz, confere se falta alguma:

```text
node scripts/check-appimage.mjs target/release/bundle/appimage
```

### Variáveis de ambiente

Todas são opcionais, menos a última em um Windows sem o NASM.

| Variável | Quem lê | Padrão | Para que serve |
|---|---|---|---|
| `USBMUXD_SOCKET_ADDRESS` | Programa | O endereço usual do sistema | Outro endereço para o serviço USB |
| `GRIDDO_DEV_ADDRESS` | Servidor e testes no navegador | `127.0.0.1:4870` | Onde o servidor de desenvolvimento atende |
| `GRIDDO_DEV_DELAY_MS` | Servidor | `60` (`20` nos testes no navegador) | Demora do iPhone simulado, em milissegundos |
| `GRIDDO_DEV_SITE` | Servidor | Nenhum (`dist` nos testes no navegador) | Pasta da interface já montada, para o servidor também a oferecer |
| `GRIDDO_DEV_HOST` | Vite | `127.0.0.1` | Onde o Vite atende |
| `GRIDDO_DEV_SERVICE` | Vite | `http://127.0.0.1:4870` | Endereço do servidor de desenvolvimento |
| `GRIDDO_CONTACTS_AREA_CODE` | Teste dos contatos | Nenhum | DDD dos telefones que não têm um, como `11` |
| `GRIDDO_CONTACTS_ADDRESS` | Teste dos contatos, sem o Docker | `https://contacts.icloud.com/` | Outro servidor de contatos, para testar sem o iCloud |
| `GRIDDO_CONTACTS_COPIES` | Teste de gravação dos contatos | Nenhum (`/copies` no Docker) | Pasta da cópia feita antes de gravar. Sem ela, o teste não grava |
| `CHOKIDAR_USEPOLLING` | Docker Compose | `true` | Procurar mudanças de tempos em tempos. No Linux, `false` poupa processador |
| `GRIDDO_CHROMIUM` | Testes no navegador | Nenhum | Caminho de um Chromium já instalado. Com ele, os testes no WebKit não rodam |
| `AWS_LC_SYS_PREBUILT_NASM` | Compilação no Windows | Nenhum | `1` dispensa o NASM |

Não ponha o servidor de desenvolvimento em um endereço aberto à rede: ele não pede senha.

## Conferência automática

As rotinas estão em `.github/workflows`.

| Rotina | Quando roda | O que prova |
|---|---|---|
| `ci.yml`, `rust` | Pull request e `main` | O Rust compila e passa nos testes no Windows, no Linux e no macOS, e os tipos da interface estão em dia |
| `ci.yml`, `interface` | Pull request e `main` | As versões combinam, e a interface passa nos testes e é montada |
| `ci.yml`, `browser` | Pull request e `main` | A interface funciona no Chromium e no WebKit, com o serviço de verdade, iPhones simulados e contatos inventados |
| `ci.yml`, `installers` | Pull request e `main` | Os instaladores são montados nos três sistemas, e o programa instalado abre em cada um, sem iPhone. No Windows, o caminho inteiro funciona na janela, com a demonstração. O `.AppImage` leva as licenças do que carrega |
| `docker.yml` | Toda segunda-feira, à mão, ou em um pull request que mude os arquivos do Docker | `docker compose up` abre a interface, que fala com o serviço, e as conferências passam dentro da imagem |
| `release.yml` | Tag `v*` | A tag combina com a versão. Cria o rascunho com os instaladores |
| `audit.yml` | Toda segunda-feira, ou à mão | Nenhuma dependência tem falha conhecida fora das [exceções](SECURITY.md#o-que-protege-o-programa) |

Os instaladores de cada pull request ficam disponíveis por 7 dias na página da execução, junto com uma imagem da tela e o log de cada programa aberto. A rotina instala e abre o `.deb`, o `.AppImage`, os dois `.dmg`, o `.exe` e o `.msi` em inglês. O `.rpm` e o `.msi` em português só são montados. No Linux e no macOS, ela também confere se a pasta das cópias está fechada para as outras contas do computador.

**Limite conhecido.** O instalador do Linux usa `ubuntu-22.04`, o sistema mais antigo que o GitHub oferece, para abrir em mais distribuições. O GitHub o retira em abril de 2027. Depois disso, o lugar dele é do `ubuntu-24.04`, e sistemas com a `glibc` mais antiga que a dele deixam de ser atendidos.

## Publicar uma versão

A versão é escrita só em `Cargo.toml`. A janela, os instaladores e a tela de ajustes a leem de lá.

1. Mude `version` em `[workspace.package]`, no `Cargo.toml` da raiz.
2. Rode `cargo update --workspace` para levar o número ao `Cargo.lock`. As rotinas usam `--locked` e falham se ele ficar para trás.
3. Em [CHANGELOG.md](CHANGELOG.md), ponha a versão no alto, com a data, no formato que o arquivo já usa.
4. Rode `node scripts/check-versions.mjs`.
5. Leve a mudança a `main` e espere a conferência automática passar.
6. Crie a tag e a envie, com o número novo no lugar do exemplo:

```text
git tag v0.2.0
git push origin v0.2.0
```

7. Espere `release.yml`. Ele monta os instaladores do zero, sem reaproveitar compilações anteriores, e cria um rascunho com eles e o `SHA256SUMS.txt`.
8. Baixe os instaladores do rascunho e abra cada um no sistema dele.
9. Revise o texto e publique o rascunho. Até aí, ninguém de fora o vê. Marque-o como a versão mais recente ("latest"): marcada como "pre-release", a 0.1.0 não apareceu na página principal do repositório. Enquanto o [planejamento](ROADMAP.md) tiver pendências, o texto diz que é uma versão de teste e o que falta provar.

10. Mude `release.version`, em `site/config.json`, e publique o [site](#site), que aponta para os instaladores dessa versão.

### Versões que mudam juntas

| O que | Onde |
|---|---|
| Rust | `Dockerfile` e `.github/actions/rust/action.yml`. A mínima é `rust-version`, em `Cargo.toml` |
| Node | `Dockerfile`, `site/Dockerfile`, `ci.yml`, `installers.yml` e `audit.yml` |
| Playwright | A imagem no `Dockerfile` e `@playwright/test`, em `apps/desktop/package.json`. Cada versão só conhece os próprios navegadores |
| Tauri | `tauri`, em `apps/desktop/src-tauri/Cargo.toml`, e `@tauri-apps/api` e `@tauri-apps/cli`, em `apps/desktop/package.json` |

### Quando houver certificados

A assinatura entra no passo "Build the installers", de `installers.yml`. Os segredos devem vir só de `release.yml`, para que um pull request nunca os alcance.

| Sistema | O que é preciso |
|---|---|
| macOS, assinar | `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD` e `APPLE_SIGNING_IDENTITY` |
| macOS, autenticar na Apple | `APPLE_ID`, `APPLE_PASSWORD` e `APPLE_TEAM_ID` |
| Windows | `bundle.windows.signCommand`, em `tauri.conf.json`, e o que esse comando pedir |

## Site

O site que apresenta o Griddo fica em `site`, separado do programa. `node build.mjs` monta em `dist` uma página para cada idioma, sem nenhuma biblioteca. O Cloudflare serve esses arquivos.

| O que mudar | Onde |
|---|---|
| Textos | `site/texts`, um arquivo por idioma, com as mesmas chaves |
| Versão e nomes dos instaladores, endereços, idiomas | `site/config.json` |
| Apps da demonstração | `site/apps.json` |
| Nome no Cloudflare e regras de entrega | `site/wrangler.jsonc` e `site/src/_headers` |

Duas variáveis valem mais que `config.json` durante a montagem: `GRIDDO_VERSION`, a versão dos instaladores, e `SITE_URL`, o endereço do site. O endereço de hoje é https://griddo.telos-alternare.workers.dev. Quando o site ganhar um domínio, mude `siteUrl` em `config.json`: a imagem que aparece ao compartilhar o link depende dele.

Para ver o site como o Cloudflare o entrega, em http://127.0.0.1:8787:

```sh
docker compose up --build site
```

Para conferir e publicar, em `site`, depois de `npm ci`:

```sh
npm test
npm run deploy      # monta e publica. Na primeira vez, o navegador pede para entrar na conta do Cloudflare
```

Os arquivos são gratuitos e sem limite de acessos no plano grátis. Só os vídeos passam por código (`site/worker.js`), porque o Safari pede um vídeo em pedaços e o Cloudflare entrega um arquivo comum sempre inteiro. Esses pedidos contam no limite do plano grátis, de 100 mil por dia na conta inteira. Acima dele, o vídeo para até o dia seguinte, e o resto do site continua.
