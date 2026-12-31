# Guia para quem muda este repositório

O Griddo organiza as telas de um iPhone pelo cabo USB e os contatos pela conta do iCloud. Ele mexe em coisas de verdade: um erro pode bagunçar as telas ou apagar dados de alguém. Leia [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) antes de mudar algo que passa pelo núcleo.

## Regras de segurança que nenhuma mudança pode quebrar

- Só `crates/core` cria `ApprovedWrite` e `ApprovedRemoval`, depois das conferências e do sim da pessoa. O recurso `test-support` é só para testes.
- Nunca repita sozinho uma gravação ou uma remoção: o pedido pode ter chegado. Leia o iPhone e decida.
- A cópia das telas, ou dos contatos, vem antes de gravar e de remover. Sem ela, nada segue. Nenhuma cópia é apagada ou sobrescrita.
- As proteções da limpeza (`crates/core/data/protected.json`) não têm como ser desligadas. Um app protegido só sai se a pessoa o escolher depois do aviso.
- A IA só sugere. A resposta dela passa por `repair()`, ou vira um palpite desmarcado nos contatos, e pela revisão da pessoa. Uma pergunta sobre contatos leva só nome, sobrenome e cargo, e nunca vai a um modelo de `keepers`.
- As fotos do iPhone só se leem. Não existe pedido que grave ou apague em `/DCIM`, e nenhum entra. A exportação nunca escreve por cima de um arquivo do computador.
- Pilhas e cópias de widgets ficam fora do desenho e só rodam onde `takes_widget_changes()` diz sim, que hoje é só o simulador. O que ninguém mediu em um iPhone aparece como não validado, e o tipo de um widget do Claude não se adivinha.
- Nada de um iPhone real entra no repositório: telas, cópias, listas de apps, contatos, quantidades, identificadores. Exemplos são inventados.
- Só `crates/contacts` cria `ApprovedCard`, depois da cópia e do sim da pessoa. `crates/contacts-icloud` nunca cria nem apaga um contato, e só grava por cima da versão que a pessoa viu.
- Só rode `write-test` contra um servidor que imita o iCloud. Em uma conta de verdade, quem roda é a pessoa.
- Nunca escreva no log chaves, o identificador do iPhone (UDID), nomes de apps, nomes de fotos, a pasta da exportação, o que foi escolhido em um widget, o texto do pedido ao Claude ou o `detail` de uma falha. O limite `warn` para bibliotecas de fora em `apps/desktop/src-tauri/src/logs.rs` fica: em `debug`, a `idevice` escreve chaves.

## Comandos

Na raiz (Rust 1.94.1 ou mais novo, a CI usa a versão de `.github/actions/rust/action.yml`):

```sh
cargo test -p griddo-core                            # um crate
cargo test --locked --workspace --all-features       # tudo, precisa das bibliotecas da janela
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo fmt --all --check                              # só confere
bash scripts/check-bindings.sh                       # refaz src/bindings e falha se estava velho
node scripts/check-versions.mjs                      # a versão é a mais nova do registro de mudanças
node scripts/notices.mjs target/notices.txt          # as licenças das bibliotecas, de todos os sistemas. Precisa do npm ci em apps/desktop
docker compose up --build                            # interface em http://127.0.0.1:5173, sem Rust nem Node
docker compose run --rm --build contacts             # conta os contatos de uma conta do iCloud. Quem digita a senha é a pessoa, nunca você
docker compose up --build site                       # o site que apresenta o Griddo, em http://127.0.0.1:8787
docker build --target checks .                       # as conferências da CI que rodam no Linux, sem os instaladores
```

Em `apps/desktop` (Node 22.22.2 ou mais novo, `npm ci` antes):

```sh
npm run typecheck
npm run lint
npm test                      # um arquivo: npm test -- src/state/draft.test.ts
npm run build
npm run e2e                   # testes no navegador, depois de npm run build e npx playwright install --with-deps. Precisa do Rust e do griddo-dev-server fechado
```

Para trabalhar na interface com iPhones e contatos inventados, deixe `cargo run -p griddo-dev-server` aberto na raiz e `npm run dev` em `apps/desktop`. Abra http://127.0.0.1:5173.

A janela real sai de `npm run tauri -- dev`, em `apps/desktop`. Ela usa o iPhone que estiver no cabo e sobe o Vite sozinha, então feche o `npm run dev` antes. `npm run tauri -- build` monta os instaladores. O que cada sistema precisa ter instalado está em [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md).

**Nunca rode um formatador em modo de escrita** (`cargo fmt` sem `--check`, `eslint --fix`) sem permissão. Ele muda arquivos que não têm a ver com a tarefa.

## Onde cada coisa fica

| O que | Onde |
|---|---|
| Regra sobre telas, limpeza, gravação ou cópias | `crates/core/src` |
| Assuntos, apps protegidos, nomes dos apps do iOS, provedores de IA | `crates/core/data`, `crates/ai/data` |
| Widgets um por um, apelidos, pilhas em teste, saúde do iPhone | `widget.rs`, `nickname.rs`, `stack.rs`, `health.rs`, em `crates/core/src` |
| Fotos: análise, idênticos, exportação | `crates/media/src` |
| Pedidos dos widgets, das fotos e da saúde | `widgets.rs`, `photos.rs`, `health.rs`, em `crates/service/src` |
| Conversa com o iPhone | `crates/device/src` |
| Falhas e hábitos do iPhone e da conta de contatos, para os testes | `crates/simulator/src` |
| Cartões de contato, campos, consertos, empresas nos nomes, repetidos, regras para gravar e cópias | `crates/contacts/src`, com os dados em `crates/contacts/data` |
| Conversa com o iCloud, teste de conexão e de gravação | `crates/contacts-icloud/src` e `examples/check.rs` |
| Conta aberta e escolhas da pessoa nos contatos | `crates/service/src/agenda.rs` e `contacts.rs` |
| Textos enviados à IA | Instruções em `crates/ai/prompts`, o resto em `crates/ai/src/organize.rs`, `usage.rs` e `companies.rs` |
| Pedido novo da interface | `request.rs`, `service.rs` ou `ai.rs`, `view.rs`, em `crates/service/src` |
| Ajuste novo | `crates/service/src/settings.rs`, com limites, e `apps/desktop/src/steps/settings.tsx` |
| Estado e ações da interface | `apps/desktop/src/state` |
| Etapas, tela de organizar, contatos, diálogos, peças | `steps`, `board`, `contacts`, `dialogs`, `parts`, em `apps/desktop/src` |
| Modelos do pedido ao Claude | `apps/desktop/src/widgets/models.ts` |
| Janela, comandos, log | `apps/desktop/src-tauri/src` |
| Site que apresenta o Griddo | `site`: textos em `texts`, versão e endereços em `config.json` |
| Testes de um crate, da interface e no navegador | `tests` do crate, ao lado do arquivo (`*.test.ts`), `apps/desktop/e2e` |

`apps/desktop/src/bindings` é gerada do Rust: mude o tipo no Rust e rode `scripts/check-bindings.sh`. Um código de falha novo pede o texto `fail.<code>` nos dois idiomas.

## Convenções

- **Idioma.** Identificadores, comentários e commits em inglês. Documentos em português do Brasil, menos os que recebem quem chega: `README.md` (com `README.pt-BR.md` ao lado, e os dois mudam juntos) e `CONTRIBUTING.md` são em inglês. Os textos da interface nascem em `pt-BR.json` e vão também para `en-US.json`, com as mesmas chaves, em ordem alfabética.
- **Travessão** não é pontuação, nem nos textos da interface nem nos documentos.
- **Comentários** curtos, que dizem o porquê. O código diz o quê.
- **Rust.** Sem `unsafe` (o compilador recusa). Sem `unwrap` nem `expect` fora dos testes. Uma exceção leva `#[expect(..., reason = "...")]`.
- **Nada fixo no código que possa ser escolha da pessoa.** Um limite, um prazo ou um endereço é um ajuste, com valor inicial, limites e lugar na interface.
- **Teste primeiro.** Escreva o teste que falha e depois o código. Um hábito novo do iPhone vira antes uma falha (`Fault`) do simulador.
- **Layout só no Rust.** A interface desenha o que recebe e não calcula onde as coisas cabem.
- **Cores.** Laranja só para o cabo. Botão vermelho só para o que não tem volta. Cores e medidas vêm de `apps/desktop/src/styles/tokens.css`.

## Pronto quer dizer

1. Testes, `clippy`, `cargo fmt --all --check`, `typecheck` e `lint` passam.
2. Os documentos afetados mudam na mesma entrega: [índice de `/docs`](docs/README.md) e, para fatos medidos no iPhone, [crates/device/README.md](crates/device/README.md).
3. A mudança está em [docs/CHANGELOG.md](docs/CHANGELOG.md). A versão se escreve só em `Cargo.toml`, e a mais nova do registro tem de ser a mesma. A interface a mostra sozinha.
4. Só se diz que algo foi testado em um iPhone ou em um sistema quando foi.
