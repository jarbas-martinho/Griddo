# Arquitetura

## Visão geral

O Griddo é um app de computador feito em Rust com Tauri 2. As regras ficam em um núcleo que não conhece cabo, janela nem rede. O resto se encaixa nele.

```
apps/desktop            janela e interface (Tauri + React)
crates/core             modelo das telas e regras de segurança
crates/device           conversa com o iPhone pelo cabo
crates/simulator        iPhone simulado, para usar o app sem aparelho
```

| Pasta | Responsabilidade | O que não pode fazer |
|---|---|---|
| `crates/core` | Ler, organizar, conferir e remontar as telas | Acessar iPhone, rede ou janela |
| `crates/device` | Transportar dados pelo cabo | Decidir o que pode ser gravado |
| `crates/simulator` | Imitar um iPhone em memória | Ter regra própria de organização |
| `apps/desktop` | Mostrar e receber as escolhas da pessoa | Montar dados para o iPhone |

## Contrato com o iPhone

`crates/core/src/device.rs` define dois traits. `crates/device` e `crates/simulator` implementam os dois, e o app escolhe um deles ao abrir.

- `DeviceGateway`: `devices()` lista os aparelhos que o computador vê e `connect()` abre a conexão.
- `DeviceSession`: `info()`, `grid()`, `read_icon_state()`, `write_icon_state()`, `apps()`, `data_sizes()`, `remove_app()`, `icon_png()`, `condition()` e `first_screen_png()`.

O que cada lado garante:

1. **O transporte é fino.** `read_icon_state()` devolve a lista como veio do iPhone, dentro de `RawIconState::from_value()`. Quem interpreta é o núcleo.
2. **Só o núcleo libera uma gravação.** `write_icon_state()` recebe um `ApprovedWrite` e `remove_app()` recebe um `ApprovedRemoval`. Esses tipos não têm construtor público, então não há como gravar ou remover sem passar pelas conferências e pelo ok da pessoa. Nos testes de quem implementa o contrato, o recurso `test-support` libera `for_tests()`.
3. **Nada é repetido sozinho.** Se a conexão cair no meio de uma gravação, a implementação devolve o erro. O núcleo lê de novo e decide.
4. **`Ok` em uma gravação só diz que o iPhone recebeu o pedido.** O núcleo lê as telas outra vez e compara. Com a tela bloqueada, `write_icon_state()` devolve `DeviceError::Locked` sem enviar nada.
5. **Cada iPhone aparece uma vez.** Quando o mesmo aparelho responde por cabo e por Wi-Fi, vale o cabo.
6. **Medir dados é lento.** `apps()` traz tudo menos o tamanho dos dados. `data_sizes()` mede os dados de alguns apps por vez, e a interface preenche a lista aos poucos.
7. **Pedir só o que se usa.** `InstalledApp::ATTRIBUTES` lista o que pedir ao `installation_proxy`. O `iTunesMetadata` traz também dados da conta Apple de quem comprou o app: o núcleo lê os números de gênero e descarta o resto, sem guardar nem registrar.
8. **O UDID é dado pessoal.** `DeviceId` mostra só o final nos registros.

Dois auxiliares do núcleo evitam trabalho repetido em `crates/device`:

| Resposta do iPhone | Auxiliar |
|---|---|
| `getHomeScreenIconMetrics` | `GridSpec::from_metrics()` |
| Lista do `installation_proxy` (com `ShowPlaceholders`, para incluir os apps descarregados pelo iOS) | `InstalledApp::from_attributes()` |
| `DynamicDiskUsage` da mesma lista | `InstalledApp::data_bytes_from()` |

## Modelo das telas

`Snapshot::from_raw()` separa a leitura em duas partes: os **itens**, com o valor original de cada um, e o **layout**, que só guarda a posição dos identificadores. Organizar é mexer no layout.

`Snapshot::compose()` é o único caminho de volta ao formato do iPhone. Ele recusa um layout que perca, repita ou invente itens, e devolve cada item exatamente como veio. Só pastas são criadas ou renomeadas.

Campos desconhecidos e tipos novos de item são preservados: entram como `Unknown`, podem mudar de lugar e voltam intactos.
