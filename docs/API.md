# Interfaces internas

A interface do Griddo fala com o Rust por pedidos em JSON. O mesmo pedido serve na janela do programa e no navegador, com iPhones e contatos inventados. Não existe API pública: estes formatos mudam junto com o programa.

- [Como um pedido viaja](#como-um-pedido-viaja)
- [Pedidos](#pedidos)
- [Regras para quem chama](#regras-para-quem-chama)
- [Avisos durante uma mudança](#avisos-durante-uma-mudança)
- [Falhas](#falhas)
- [Janela](#janela)
- [Servidor de desenvolvimento](#servidor-de-desenvolvimento)

O lugar de cada crate está em [ARCHITECTURE.md](ARCHITECTURE.md). As conversas com o iPhone, com os provedores de IA e com a conta do iCloud estão em [INTEGRATIONS.md](INTEGRATIONS.md).

## Como um pedido viaja

O campo `type` diz qual é o pedido. Os outros campos são os parâmetros, em camelCase:

```json
{ "type": "edit", "edit": { "type": "moveScreen", "from": 0, "to": 1 }, "makeRoom": false }
```

A resposta é o valor da tabela abaixo, sem envelope. Uma falha traz `code` e `detail`:

```json
{ "code": "edit.unknownScreen", "detail": "there is no screen 9" }
```

`code` é estável e escolhe o texto que a pessoa lê. `detail` é técnico, em inglês, e pode citar apps e pastas: nunca vai para o log, e hoje a interface também não o mostra.

Os pedidos são declarados em um só lugar, a macro `requests!` em `crates/service/src/request.rs`. Cada linha liga um pedido a um método de `Service` e ao tipo da resposta. Os tipos TypeScript em `apps/desktop/src/bindings` são gerados a partir dos tipos em Rust. `Request.ts` tem os pedidos e `Replies.ts` tem a resposta de cada um.

Para criar um pedido, acrescente a linha na macro, escreva o método em `Service` e rode `bash scripts/check-bindings.sh`. O script regrava os tipos TypeScript e termina com erro quando havia diferença, para que ela entre no commit. A janela e o servidor de desenvolvimento não precisam de mudança.

## Pedidos

Os campos de cada tipo estão em `apps/desktop/src/bindings`, com comentários. Onde a coluna "Responde" tem `null`, basta saber que deu certo.

### iPhone

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `devices` | | `DetectedDevice[]` | Lista os iPhones que o computador vê. Não faz nenhum deles perguntar nada |
| `connect` | `id` | `Home` | Abre um iPhone, lê as telas e os apps e guarda uma cópia |
| `startDemo` | | `Home` | Abre o iPhone simulado da demonstração, sempre do começo |
| `disconnect` | | `null` | Fecha o iPhone. O que não foi gravado se perde |
| `refresh` | | `Home` | Lê de novo o iPhone aberto e mantém o rascunho |
| `icon` | `identifier` | `string` | Ícone de um app ou site |
| `firstScreen` | | `string \| null` | Retrato da primeira tela como o iPhone a desenha agora |
| `condition` | | `Condition` | Bateria, espaço total e espaço vazio neste momento |
| `newPicture` | `have` | `PhonePicture \| null` | Um print tirado no iPhone depois que a interface começou a procurar |

`Home` é tudo o que a interface precisa para começar: o aparelho, os limites da grade, os itens, os apps que estão só na Biblioteca de Apps, as telas de agora, o rascunho e a cópia. `copy` vem `null` quando a cópia não pôde ser guardada. `aftermath` só vem quando ninguém viu o fim de uma gravação e a leitura mostra que as telas não são mais as de antes. O conteúdo é o [de `Written`](#gravação-e-cópias).

`newPicture` começa com `have: null`: o que já está nas Fotos fica marcado como antigo e a resposta é `null`. Daí em diante, `have` leva os nomes dos prints que a interface já recebeu, e a resposta é o mais antigo dos que faltam. Um nome fora dessa procura não abre nada, porque o pedido não aceita escolher um arquivo. Sem o começo, como quando outro iPhone é aberto, o primeiro pedido vale como começo. Um print que o iPhone ainda não acabou de guardar fica para o próximo pedido, e uma imagem que não é um print é deixada de lado.

### Rascunho

O rascunho é o desenho novo, que só existe no computador. Nada aqui chega ao iPhone.

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `preview` | `edit` | `ScreensView` | Mostra o que uma mudança daria, sem fazê-la |
| `edit` | `edit`, `makeRoom` | `DraftView` | Faz uma mudança |
| `undo` | | `DraftView` | Volta um passo |
| `redo` | | `DraftView` | Refaz um passo |
| `reset` | | `DraftView` | Volta às telas do iPhone, como mais um passo |
| `guessWishes` | | `Wishes` | Palpite do que a pessoa quer à mão |
| `organize` | `wishes`, `options` | `DraftView` | Monta uma sugestão pelas regras, sem IA. Com `keepFolders`, ficam as pastas do desenho, com as mudanças da pessoa |

Uma mudança (`Edit`) é `move`, `nudge`, `createFolder`, `renameFolder`, `dissolveFolder` ou `moveScreen`. Telas e posições contam a partir de zero. As telas são numeradas como estavam antes da mudança, e as posições não contam o que foi pego.

`nudge` é o passo dado pelo teclado: leva um item ou uma pasta `by` lugares adiante, ou para trás com um número negativo. Em uma tela, os lugares são os do desenho, e um widget ocupa vários: com o número de colunas, a pessoa sobe ou desce uma linha. Como um widget só anda por linhas inteiras e um ícone preenche o vazio antes dele, o Rust procura o próximo lugar que muda a ordem. Depois do último, passa para a tela vizinha ou para a página vizinha da pasta. No fim de tudo, nada muda.

Com `makeRoom: false`, uma mudança que não cabe é recusada. Com `true`, o que sobra vai para a próxima tela com espaço. O resultado de `preview` conserva as telas e pastas que ficariam vazias, para que os números não mudem enquanto a pessoa arrasta.

### Gravação e cópias

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `propose` | | `ProposalView` | Diz tudo o que mudaria no iPhone e dá a impressão digital da proposta |
| `write` | `fingerprint` | `Written` | Grava a proposta aprovada e confere o resultado |
| `backups` | | `BackupsView` | Lista as cópias do iPhone aberto, da mais nova para a mais antiga |
| `saveBackup` | | `Backup` | Lê as telas e guarda uma cópia a pedido da pessoa |
| `importBackup` | `file` | `Backup` | Guarda como cópia o conteúdo de um arquivo |
| `lookAtBackup` | `id` | `BackupLook` | Mostra como uma cópia ficaria no iPhone de hoje |
| `restore` | `id` | `Restored` | Leva uma cópia para o rascunho |

`restore` não grava: depois dele vêm `propose` e `write`, como em qualquer mudança. O formato das cópias está em [DATA_DICTIONARY.md](DATA_DICTIONARY.md).

`BackupLook` e `Restored` dizem o que a cópia não traz de volta:

| Campo | O que tem |
|---|---|
| `gone` | Nomes dos apps que saíram do iPhone |
| `away` | Nomes do resto que não está mais nas telas: um widget retirado, um site apagado, um app que ficou só na Biblioteca de Apps. De uma pilha que ficou com um widget só, vêm os outros. Também um app do iOS, porque o iPhone não informa quais deles ainda tem |
| `added` | Itens que a cópia não tem. Um widget fica na tela onde está hoje, e o resto vai para o fim |

`BackupLook.same` diz se o iPhone já lista as telas como a cópia. A comparação é com a última leitura, não com o rascunho. Espaços vazios contam: quando o iPhone tem um deles acima de um widget e a cópia não, gravar a cópia ainda muda a tela, e `same` é `false`.

O resultado de uma gravação vem em `Written.outcome`:

| Valor | Significado |
|---|---|
| `done` | As telas são as pedidas. Um widget pode estar em outro lugar da mesma tela |
| `ignored` | As telas lidas depois são as de antes. Há relatos disso com a tela do iPhone bloqueada |
| `different` | As telas mudaram, mas não são as pedidas. `differences`, `aftermath.missing` e `aftermath.unexpected` dizem no quê |

`aftermath` diz o que o iPhone fez por conta própria. Os três últimos campos podem vir também com `done` e não são falhas da gravação:

| Campo | O que tem |
|---|---|
| `missing` | Nomes do que não está mais nas telas, sem contar os apps que saíram do iPhone. De uma pilha que perdeu widgets, vêm os que saíram. O Griddo não cria itens, então só a pessoa pode pôr de volta um widget que sumiu |
| `unexpected` | Itens que apareceram sem ninguém pedir |
| `cameBack` | Apps que saíram da Biblioteca de Apps para a última tela |
| `adjusted` | Telas em que o iPhone pôs um widget em outro lugar, contadas a partir de zero |
| `reset` | Widgets que perderam o que a pessoa tinha escolhido neles |

### Widgets

`Home.widgets` traz os widgets um por um, com os que estão em pilhas. Um widget é apontado por `item` e, dentro de uma pilha, por `member`.

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `markWidgets` | | `Home` | Lê as telas e guarda os widgets de agora, para achar depois o que chegar |
| `findWidgets` | | `FoundWidgets` | Lê de novo e aponta os widgets que chegaram (`new`) e os que mudaram (`changed`) |
| `nameWidget` | `widget`, `name` | `WidgetsView` | Guarda o apelido de um widget |
| `forgetNickname` | `name` | `WidgetsView` | Esquece um apelido, com ou sem dono |
| `planWidgetChange` | `change` | `WidgetPlanView` | Mostra como ficaria uma pilha ou uma cópia. Só no iPhone simulado |
| `writeWidgetChange` | `fingerprint` | `Written` | Grava a mudança aprovada. Só no iPhone simulado |
| `addDemoWidget` | `size` | `null` | Põe um widget inventado no iPhone da demonstração |

`findWidgets` precisa de um `markWidgets` antes, ou falha com `widget.noBefore`. `change` é `stack`, `reorder`, `separate` ou `duplicate`. `WidgetsView.canChange` diz se o iPhone aceita essas mudanças. Com mudanças no desenho, `planWidgetChange` falha com `widget.draftOpen`.

`Written.widgets` traz a conferência de cada widget. `position` diz se ele está no lugar, `content` se o que a pessoa escolheu continua, e `confirmed` é `false` quando resta algo para ela olhar no iPhone.

### Fotos

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `analyzePhotos` | | `PhotosView` | Lista e reconhece as mídias do iPhone aberto |
| `photos` | | `PhotosView \| null` | A última análise, se ela ainda vale |
| `findRepeated` | | `PhotosView` | Compara os arquivos do mesmo tamanho e marca os idênticos |
| `photoPreview` | `id` | `string \| null` | Uma imagem pequena, ou `null` quando não há como mostrar |
| `exportPhotos` | `ids`, `withTheRest`, `keepList` | `PhotosExported` | Copia os originais para a pasta escolhida e confere cada um |
| `stopPhotos` | | `null` | Para o trabalho e mantém o que já ficou pronto |

`id` só vale dentro de uma análise e não leva a nenhum outro arquivo. A pasta não é um parâmetro: ela vem de `choose_export_folder`, na [janela](#janela), e sem ela a resposta é `photos.noFolder`. `withTheRest` leva junto o vídeo da Live Photo e os ajustes da edição. `keepList` deixa na pasta a [lista da exportação](DATA_DICTIONARY.md#lista-da-exportação).

Uma análise ou uma exportação que para no meio não é uma falha: vem com `stoppedBy` e com o que ficou pronto.

`stopPhotos` e `stopHealth` só valem para o trabalho que já começou. Se o pedido de parar chegar antes do de começar, ele não tem efeito: quem chama pede de novo quando vier um aviso de andamento.

### Saúde

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `measureHealth` | | `HealthView` | Mede o iPhone aberto. Os resultados parciais chegam por aviso |
| `health` | | `HealthView \| null` | A última medição desde que o iPhone foi aberto |
| `healthHistory` | | `HealthHistory` | O espaço de cada data e os históricos guardados no computador |
| `forgetHealth` | `key` | `HealthHistory` | Apaga um histórico guardado |
| `stopHealth` | | `null` | Para a medição e mantém o que já chegou |

Cada parte diz se foi informada, se o iPhone não informa, se falhou ou se ainda não foi validada. Um valor que falta nunca vem como zero. `growth` compara com a última medição completa e vem `null` na primeira.

### Limpeza

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `cleanup` | | `CleanupApp[]` | Apps instalados pela pessoa: primeiro os sugeridos, depois os maiores. `widgets` conta os widgets que saem das telas junto com o app |
| `setLastUses` | `uses` | `CleanupApp[]` | Guarda o último uso informado de cada app |
| `measureData` | `bundleIds` | tamanho em bytes por `bundleId` | Mede os dados de alguns apps |
| `planRemoval` | `chosen`, `warned` | `PlanView` | Confere a lista a remover e dá a impressão digital dela |
| `remove` | `fingerprint` | `Removed` | Remove os apps da lista aprovada, um por vez |
| `stopRemoval` | | `null` | Termina o app do momento e deixa os outros |

O iPhone não informa ao computador quando um app foi usado. Por isso `uses` vem da pessoa: cada `bundleId` leva `{ "type": "on", "date": "2026-01-31" }`, `{ "type": "never" }` ou `null`, que esquece a informação.

`measureData` é lento. Peça poucos apps por vez: a interface pede oito. Quem não tem medida fica fora da resposta.

Um app protegido só entra na lista de `planRemoval` quando também está em `warned`. É assim que quem chama afirma que a pessoa o incluiu por conta própria. A última pergunta, antes do sim, precisa citar cada um deles.

`Removed.apps` diz o destino de cada app em `fate.type`: `removed`, `stillThere`, `notTried` ou `unknown`. O último quer dizer que a remoção pode ter chegado e não foi possível confirmar. Em `stillThere`, `fate.code` traz o código da recusa ou `null`. `stoppedBy` traz o código da falha que interrompeu o trabalho.

### Programa e ajustes

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `about` | | `About` | Versão, limites comuns da grade e se os ajustes se perderam |
| `settings` | | `Settings` | Ajustes em uso |
| `saveSettings` | `settings` | `Settings` | Guarda os ajustes e devolve o que ficou guardado |

`saveSettings` recebe todos os ajustes, não só o que mudou. Um campo ausente volta ao valor de sempre. Um número fora do limite volta para o limite mais próximo, então use a resposta, não o que enviou. `about` responde `settingsLost: true` quando havia um arquivo de ajustes que não pôde ser usado na abertura. Os campos e os limites estão em [DATA_DICTIONARY.md](DATA_DICTIONARY.md).

### IA

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `ai` | | `AiView` | Provedores, o que está em uso e o que falta configurar |
| `setAiKey` | `provider`, `key`, `keep` | `AiView` | Recebe uma chave |
| `forgetAiKey` | `provider` | `AiView` | Apaga a chave |
| `testAiKey` | `provider`, `key` | `ModelChoice[]` | Pergunta ao provedor se uma chave serve. Não guarda a chave nem mexe na que está em uso |
| `aiModels` | | `ModelChoice[]` | Modelos que a chave em uso alcança |
| `aiPreview` | `wishes`, `words` | `AiPreview` | Mostra o texto inteiro que `aiOrganize` enviaria. Nada é enviado |
| `aiOrganize` | `wishes`, `words` | `AiSuggestion` | Pede um desenho à IA e o leva para o rascunho |
| `aiReadUsage` | `files` | `UsageReading` | Pede à IA o último uso dos apps em imagens da tela de armazenamento |
| `aiCancel` | | `null` | Desiste do que a IA está fazendo |

Provedor, modelo e endereço são ajustes: mudam por `saveSettings`. A chave não é, e nenhum pedido a devolve. Ela vale para o provedor no endereço em uso: outro endereço começa sem chave, e `forgetAiKey` só apaga a do endereço de agora. Com `keep: false`, ela vale até o Griddo fechar, e a que estava no cofre de senhas é apagada.

`aiReadUsage` só devolve a leitura. Ela passa a valer quando a pessoa confere e a interface envia `setLastUses`. Junto com as imagens vão os nomes dos apps instalados.

### Contatos

Não dependem do iPhone. O que a pessoa escolhe e edita só existe no computador até `writeContacts`.

| Pedido | Parâmetros | Responde | O que faz |
|---|---|---|---|
| `contactsDoor` | | `ContactsDoor` | Diz se há uma senha guardada e se o cofre de senhas funciona |
| `enterContacts` | `login`, `keep` | `ContactsView` | Entra em uma conta e lê os contatos. Com `login: null`, usa a senha guardada |
| `readContacts` | | `ContactsView` | Lê de novo a conta aberta e mantém o que a pessoa escolheu |
| `contacts` | | `ContactsView \| null` | A conta aberta, como foi lida |
| `leaveContacts` | | `null` | Fecha a conta e esquece a senha. As cópias ficam |
| `pickTips` | `picks`, `isOn` | `ContactView[]` | Aceita ou recusa sugestões |
| `contactFields` | `id`, `tip` | `Fields` | Os campos de um contato, com o que foi aceito e, se `tip` vier, com essa sugestão também |
| `editContact` | `id`, `fields` | `ContactView` | Guarda o contato como a pessoa o preencheu |
| `dropContactEdit` | `id` | `ContactView` | Desiste da edição, e as sugestões voltam |
| `fillCompany` | `ids`, `company` | `ContactView[]` | Põe a mesma empresa em vários contatos |
| `planContacts` | | `ContactsPlan` | Diz tudo o que mudaria e dá a impressão digital da lista |
| `writeContacts` | `fingerprint` | `ContactsWritten` | Guarda uma cópia, grava a lista aprovada e confere |
| `stopContacts` | | `null` | Termina o contato do momento e deixa os outros. Uma leitura para na hora |
| `contactCopies` | | `ContactCopies` | Lista as cópias da conta aberta |
| `planContactCopy` | `id` | `ContactsPlan` | Prepara a volta de uma cópia, que também passa por `writeContacts` |
| `companyQuestion` | | `CompanyQuestion` | Mostra tudo o que `askCompanies` enviaria. Nada é enviado |
| `askCompanies` | | `CompanyAnswer` | Procura empresas nos nomes com a IA. `aiCancel` desiste |
| `modelsForPeople` | | `ModelChoice[]` | Os modelos que podem receber nomes de pessoas |

Cada sugestão (`TipView`) diz o motivo em `reason`, o antes e o depois. `isGuess` marca um palpite: ele chega com `isOn: false` e só vale se a pessoa aceitar. O que vem da IA é sempre um palpite. `ContactsView.repeated` mostra os contatos que parecem repetidos, e nenhum pedido os junta. `ContactsView.lostEdits` traz os nomes de quem perdeu a edição porque o contato mudou na conta.

`ContactsWritten.fates` diz o destino de cada contato, na ordem da lista:

| Valor | Significado |
|---|---|
| `changed` | Está como foi aprovado |
| `adjusted` | Chegou, e a conta guardou algo diferente, que vem em `differences` |
| `unchanged` | Ficou como estava. `code` diz por quê |
| `overtaken` | Mudou em outro lugar depois da leitura, e o Griddo não gravou por cima |
| `gone` | Não está mais na conta |
| `notTried` | O trabalho parou antes da vez dele |
| `unknown` | O pedido pode ter chegado, e não foi possível confirmar |

`stoppedBy` traz o código do que interrompeu o trabalho. `now` é a conta depois da gravação, ou `null` se ela não pôde ser lida.

## Regras para quem chama

### Quando um sim deixa de valer

Gravar e remover exigem duas chamadas. A primeira (`propose` ou `planRemoval`) devolve o que vai acontecer e uma `fingerprint`, a impressão digital daquele conteúdo exato. A segunda (`write` ou `remove`) só funciona com a mesma `fingerprint`. Assim o que chega ao iPhone é sempre o que a pessoa viu.

| Acontecimento | Proposta de gravação | Lista de remoção |
|---|---|---|
| Uma mudança no rascunho | Cai | Continua |
| `connect`, `startDemo`, `refresh`, `disconnect` ou o fim de um `remove` | Cai | Cai |
| `saveSettings` | Continua | Cai, porque um app pode ter virado protegido |
| Um pedido igual mais novo (`propose` ou `planRemoval`) | É trocada | É trocada |
| Usar uma vez | Cai, menos quando a gravação é recusada | Cai sempre |

Uma gravação recusada, como a que encontra a tela bloqueada, não derruba a proposta: o mesmo sim vale outra vez. Depois de um `refresh` é preciso chamar `propose` de novo. Se nada mudou, a `fingerprint` é a mesma, e a interface pode tentar outra vez uma gravação que não chegou a ser enviada, sem outra pergunta.

Uma gravação ou uma remoção nunca é reenviada pelo serviço. Em `write.unconfirmed` o desenho pode já estar no iPhone, e a proposta cai: leia de novo e chame `propose`. Se ele falhar com `write.nothingChanged`, não há mais o que gravar. Se devolver uma proposta, mostre o que ainda falta. Nos dois casos, `Home.aftermath` diz o que o iPhone fez por conta própria, e vem `null` quando as telas ainda são as de antes. Gravar outra vez pede um novo sim. O serviço não sabe se ele houve, então cabe a quem chama perguntar.

Nos contatos também são duas chamadas: `planContacts` ou `planContactCopy`, e depois `writeContacts`. O sim vale uma vez, mesmo que a gravação falhe. A lista cai quando a pessoa abre, aceita, recusa ou edita um contato, quando a IA traz palpites, quando a conta é lida de novo ou fechada e quando mudam o país ou o DDD dos ajustes. A vez do iPhone não interfere.

### Uma mudança por vez

Os pedidos que usam o rascunho ou as telas lidas esperam uns pelos outros. Durante uma gravação ou uma remoção:

- **respondem:** `devices`, `icon`, `firstScreen`, `condition`, `about`, `settings`, `ai`, `setAiKey`, `forgetAiKey`, `testAiKey`, `aiModels`, `aiCancel` e `stopRemoval`;
- **param entre um arquivo ou um grupo e outro:** os trabalhos das fotos e da saúde não usam a tranca do rascunho, mas dividem o cabo com o resto. Dois iguais ao mesmo tempo não existem: o segundo recebe `service.busy`;
- **esperam o fim:** todos os outros sobre o iPhone, inclusive `connect` e `disconnect`. `saveSettings` grava o arquivo na hora, e a resposta dele espera.

Os pedidos dos contatos esperam uns pelos outros, e não pelo iPhone. Durante uma gravação de contatos, `stopContacts`, `contactsDoor`, os ajustes e tudo o que é do iPhone respondem.

Os que vão ao iPhone ainda esperam a vez no cabo, que atende um pedido por serviço. Por isso a interface pede no máximo quatro ícones ao mesmo tempo.

A espera pela IA e a medição dos dados não travam o rascunho. Se a pessoa mudar algo enquanto a IA pensa, a sugestão é montada com os itens que o iPhone tem no fim. Se outro iPhone for aberto nesse meio-tempo, a sugestão é descartada com `ai.cancelled`.

`stopRemoval` vale desde que a lista foi preparada, mesmo que chegue antes de a remoção começar. O app do momento vai até o fim, porque interromper no meio deixaria o iPhone em um estado desconhecido.

### O que uma leitura nova faz com o rascunho

A regra é uma só para `connect`, `refresh` e a leitura que fecha uma gravação. Se as telas do iPhone não mudaram, como em uma gravação ignorada, o rascunho continua inteiro, com o histórico de desfazer. Se ele já tinha sido mandado e elas agora são as que ele pedia, ele recomeça delas, sem mudanças e sem histórico. Nos outros casos, se o rascunho tinha mudanças, ele é refeito com os itens de agora: o que saiu do iPhone sai dele, um widget que chegou fica na tela em que a pessoa o pôs, e o resto do que chegou vai para o fim. Isso vira um único passo do histórico. Os últimos usos e os tamanhos medidos também continuam.

Abrir outro iPhone começa do zero e perde o rascunho do anterior. Se `connect` falhar, o iPhone que estava aberto continua aberto.

Na primeira vez, `connect` faz o iPhone perguntar se confia no computador e falha com `device.needsTrust`. Repita só depois de uma ação da pessoa, porque cada tentativa cria chaves novas, como explica [crates/device/README.md](../crates/device/README.md).

Quando o cabo sai e volta, o serviço refaz a conexão sozinho na próxima leitura.

### Imagens e arquivos

Ícones e o retrato da primeira tela chegam como endereço `data:image/png;base64,...`, prontos para um `<img>`. A política de segurança da janela só aceita imagens dela mesma e de `data:`. O retrato tem nomes e avisos da pessoa: não o guarde.

Em `icon`, passe o campo `icon` do item ou o `bundleId` do app, não o `id` do item.

Arquivos vão para o Rust como base64 puro, sem o prefixo `data:`. `aiReadUsage` aceita PNG, JPEG e WebP, reconhecidos pelo conteúdo. `importBackup` aceita uma lista de propriedades em XML de até 4 MB. A binária é recusada, porque um arquivo minúsculo nesse formato pode encher a memória.

## Avisos durante uma mudança

`write`, `remove` e os pedidos que leem ou gravam contatos contam o que estão fazendo, para a pessoa que espera:

| Aviso | `step.type` | Campos |
|---|---|---|
| `write` | `reading`, `copying`, `writing`, `checking` | `checking` tem `read`, o número da leitura de conferência |
| `removal` | `copying`, `removing`, `checking` | `removing` tem `number` (a partir de 1), `total` e `name` |
| `photos` | `analyzing`, `exporting` | `analyzing` tem outro `step`, que é `listing`, `looking` (com `number`, `total` e `bytes`) ou `comparing` (com `bytes` e `total`). `exporting` tem `progress`, com `number`, `total`, `bytes` e `totalBytes` |
| `contacts` | `entering`, `reading`, `looking`, `writing` | `reading` tem `number` e `total`. `writing` tem outro `step`, que é `copying`, `writing` (com `number` e `total`) ou `checking` |

O aviso `health` não tem `step`: traz em `view` a medição até ali.

```json
{ "type": "removal", "step": { "type": "removing", "number": 2, "total": 5, "name": "Lanterna Pro" } }
```

Não há aviso de fim: quem diz que acabou é a resposta do pedido. Uma interface que se atrasa perde os avisos mais antigos, então não guarde estado a partir deles.

## Falhas

Cada código tem um texto em `apps/desktop/src/i18n/pt-BR.json` e `en-US.json`, na chave `fail.` seguida do código. Um código sem texto cai em `fail.unknown`. Os testes da interface falham quando um código do Rust não tem texto.

Uma falha guarda o código de onde nasceu. `write`, por exemplo, pode responder `backup.file` ou `device.locked`.

### `device`: a conversa com o iPhone

| Código | Quando acontece |
|---|---|
| `device.serviceUnavailable` | O serviço do sistema que fala com iPhones falta ou está parado. Em muitas distribuições Linux ele só liga quando o cabo entra, e a interface trata isso como o começo normal |
| `device.disconnected` | O iPhone saiu do cabo, ou quem respondeu não é o aparelho escolhido |
| `device.locked` | A tela do iPhone está bloqueada |
| `device.needsTrust` | O iPhone ainda não confia no computador |
| `device.trustDenied` | A pessoa escolheu não confiar |
| `device.timedOut` | A resposta não veio no tempo dos ajustes |
| `device.refused` | O iPhone entendeu o pedido e recusou |
| `device.unexpectedReply` | A resposta veio em um formato desconhecido |

### `core`: a leitura e a montagem das telas

| Código | Quando acontece |
|---|---|
| `core.unexpectedFormat` | O arquivo de uma cópia não é uma barra seguida das telas. Quando são as telas que o iPhone enviou, o código é `device.unexpectedReply` |
| `core.invalidPlist` | O arquivo não é uma lista de propriedades em XML, é grande demais ou não tem nada nas telas |
| `core.itemsDoNotMatch` | O desenho perderia, repetiria ou inventaria itens |
| `core.noRoom` | Não há como encaixar tudo nos limites do iPhone |

### `edit`: uma mudança recusada

O rascunho fica como estava.

| Código | Quando acontece |
|---|---|
| `edit.nothingPicked` | Nada foi escolhido |
| `edit.unknownItem`, `edit.unknownFolder`, `edit.unknownScreen` | O item, a pasta ou a tela não existe no rascunho |
| `edit.widgetOutsideScreen` | Um widget iria para a barra ou para uma pasta |
| `edit.dockTooFull`, `edit.folderTooFull` | A barra ou a pasta está cheia |
| `edit.screenTooFull` | A tela não tem espaço |
| `edit.screenDoesNotFit` | Há espaço na tela, mas não junto, no formato do widget |
| `edit.tooManyScreens` | O iPhone não aceita mais telas |
| `edit.folderWithoutName` | A pasta ficaria sem nome |
| `edit.unknownSize` | A tela tem um widget de tamanho desconhecido e só pode perder itens |

### `write`: a gravação

| Código | Quando acontece | Chegou ao iPhone? |
|---|---|---|
| `write.nothingChanged` | O rascunho é igual às telas | Não |
| `write.doesNotFit` | O desenho não cabe | Não |
| `write.notApproved` | A `fingerprint` não é a da proposta | Não |
| `write.iphoneChanged` | Itens entraram ou saíram do iPhone depois da proposta, ou um widget passou a mostrar outra coisa | Não |
| `write.lostItems` | A última conferência achou diferença nos itens, o que é um defeito do Griddo | Não |
| `write.unconfirmed` | O desenho foi enviado e o iPhone não pôde ser lido depois | Talvez |

### `removal`: a remoção de apps

Estes códigos vêm antes de qualquer remoção. O que falha no meio aparece em `Removed`, app por app.

| Código | Quando acontece |
|---|---|
| `removal.nothingChosen` | A lista está vazia |
| `removal.notInstalled` | Um app da lista não está no iPhone |
| `removal.partOfIos` | O app faz parte do iOS |
| `removal.protected` | Um app protegido não está em `warned` |
| `removal.notApproved` | A `fingerprint` não é a da lista, ou a lista já foi usada |

### `backup`: as cópias das telas

| Código | Quando acontece |
|---|---|
| `backup.file` | Não foi possível ler ou gravar na pasta das cópias |
| `backup.notFound` | A cópia não existe |
| `backup.damaged` | O arquivo não é mais o que foi guardado |

### `widget`: os widgets

Os que falam de pilhas e cópias só aparecem no iPhone simulado, e nenhum chega depois de a gravação sair.

| Código | Quando acontece |
|---|---|
| `widget.noBefore` | Não há uma leitura de antes para comparar |
| `widget.badName`, `widget.nameTaken` | O apelido está vazio, é grande demais ou já é de outro widget |
| `widget.nameNotSaved` | O arquivo dos apelidos não pôde ser gravado |
| `widget.unknown` | O widget não está mais nas telas |
| `widget.notHere` | Este iPhone não aceita mudanças em pilhas. É a resposta de todo iPhone real |
| `widget.draftOpen` | O desenho tem mudanças que ainda não foram gravadas |
| `widget.wrongKind` | A mudança não vale para este item |
| `widget.differentSizes`, `widget.unknownSize` | Os tamanhos não combinam ou não são conhecidos |
| `widget.stackIsFull`, `widget.sameChoice`, `widget.badOrder` | A pilha está cheia, já tem um igual ou a ordem não confere |
| `widget.noRoom` | Não há lugar para mais um widget |

### `photos` e `export`: as fotos

| Código | Quando acontece |
|---|---|
| `photos.noAnalysis` | A análise não foi feita ou não vale mais |
| `photos.noFolder` | A pasta não foi escolhida |
| `photos.unknown` | O arquivo não é desta análise |
| `photos.sourceChanged` | O arquivo mudou no iPhone depois da análise |
| `photos.stopped` | A pessoa parou |
| `export.noSpace`, `export.noFolder`, `export.notAllowed` | O disco encheu, a pasta sumiu ou o sistema não deixa gravar. Os próximos também falhariam, então a exportação para |
| `export.disk` | O computador não gravou este arquivo. Os outros seguem |
| `export.notTheSame` | A cópia não ficou igual e foi descartada |
| `export.badName` | O nome não serve em algum sistema |

### `health`: a saúde do iPhone

| Código | Quando acontece |
|---|---|
| `health.notSaved` | O histórico não pôde ser gravado ou apagado |
| `health.unknown` | O histórico não existe mais |
| `health.stopped` | A pessoa parou a medição |

### `contacts`: as escolhas da pessoa nos contatos

Nenhum deles chega a mudar algo na conta.

| Código | Quando acontece |
|---|---|
| `contacts.noAccount` | O pedido precisa de uma conta aberta |
| `contacts.noLogin` | Não veio um e-mail com senha, e não há uma senha guardada |
| `contacts.badEmail` | O e-mail não tem a forma de um |
| `contacts.notAppPassword` | A senha não tem o formato de uma senha de app. Ela não foi enviada |
| `contacts.notHere` | O contato ou a sugestão não existe mais |
| `contacts.noName` | O contato ficaria sem nome e sem empresa |
| `contacts.badDate` | Uma data não existe |
| `contacts.nothingChanges` | Não há nada para gravar |
| `contacts.notApproved` | A `fingerprint` não é a da lista, ou a lista já foi usada |
| `contacts.sameCardTwice` | O mesmo contato está duas vezes na lista |
| `contacts.isList` | O cartão é uma lista, e não uma pessoa |
| `contacts.noIdentity` | O cartão não tem identificador, e não daria para desfazer |
| `contacts.lostLines` | Gravar perderia algo do cartão |
| `contacts.cardChanged` | O cartão não é mais o que foi lido |

### `contactCopy`: as cópias dos contatos

| Código | Quando acontece |
|---|---|
| `contactCopy.file` | Não foi possível ler ou gravar na pasta das cópias. Sem a cópia, nada é gravado |
| `contactCopy.notFound` | A cópia não existe |
| `contactCopy.damaged` | O arquivo não é mais o que foi guardado |

### `account`: a conversa com a conta dos contatos

Os códigos e os números do HTTP que levam a cada um estão em [INTEGRATIONS.md](INTEGRATIONS.md#contatos-do-icloud).

### `ai`: o provedor de IA

Os códigos e os números do HTTP que levam a cada um estão em [INTEGRATIONS.md](INTEGRATIONS.md#erros).

### Outras

| Código | Quando acontece |
|---|---|
| `service.noIphone` | O pedido precisa de um iPhone aberto |
| `service.busy` | O mesmo trabalho já está em andamento com este iPhone |
| `service.badReply` | A resposta não pôde virar JSON |
| `settings.badCableAddress` | O endereço do serviço USB não tem a forma `127.0.0.1:27015` |
| `settings.badContactsAddress` | O endereço do servidor dos contatos não é válido ou não usa `https` |
| `settings.notSaved` | O arquivo de ajustes não pôde ser gravado |
| `vault.unavailable` | O cofre de senhas do sistema não respondeu |
| `window.noKeyPage` | O provedor não tem página de chaves |
| `window.notOpened` | O sistema não abriu a página ou a pasta |
| `app.badRequest` | O pedido não tem um formato conhecido, o que é um defeito do Griddo |
| `app.unreachable` | O Rust não respondeu |
| `app.onlyInWindow` | A ação só existe na janela, não no navegador |

Os códigos `app` nascem na própria interface, em `apps/desktop/src/service`.

## Janela

A janela só leva e traz: não há regra nela. A página pode chamar sete comandos, em `apps/desktop/src-tauri/src/commands.rs`:

| Comando | Parâmetros | O que faz |
|---|---|---|
| `call` | `request` | Entrega um pedido ao serviço e devolve a resposta ou a falha |
| `open_key_page` | `provider` | Abre no navegador a página de chaves do provedor |
| `open_copies_folder` | | Abre a pasta das cópias das telas no gerenciador de arquivos |
| `open_contact_copies_folder` | | Abre a pasta das cópias da conta de contatos aberta |
| `open_password_page` | | Abre no navegador a página da Apple que cria senhas de app |
| `open_claude_page` | | Abre no navegador uma conversa nova com o Claude. O texto do pedido não vai no endereço: a pessoa o copia e cola |
| `choose_export_folder` | | Mostra a janela do sistema para escolher a pasta da exportação e devolve o caminho, só para mostrar, ou `null` |

A página nunca manda um endereço nem um caminho: ela diz qual provedor, e o Rust sabe a página. Assim um defeito na interface não abre um lugar qualquer. Depois de um `saveSettings`, `call` também aplica o tema na barra de título e o idioma no menu do macOS.

A página ouve dois eventos, definidos em `news.rs`:

| Evento | Conteúdo | Quando |
|---|---|---|
| `service-event` | Um [aviso](#avisos-durante-uma-mudança) | Durante uma gravação, uma remoção, uma leitura de contatos, um trabalho com as fotos ou uma medição |
| `close-refused` | Nada | A pessoa tentou fechar a janela no meio de uma mudança, e ela ficou aberta |

Um comando novo precisa estar em quatro lugares, ou o Tauri o recusa: a função em `commands.rs`, a lista de `generate_handler!` em `lib.rs`, a constante `COMMANDS` em `build.rs` e a permissão em `capabilities/main.json`. Um pedido novo do serviço não passa por isso, porque viaja dentro de `call`.

O Tauri responde com um texto simples, sem código, quando o pedido não tem um formato conhecido ou não é permitido. `src/service/tauri.ts` transforma esse texto em `app.badRequest`.

A interface não chama o Tauri diretamente. `main.tsx` escolhe entre `src/service/tauri.ts` e `src/service/browser.ts`, e o resto usa as funções de `src/service/index.ts`.

## Servidor de desenvolvimento

`griddo-dev-server` responde aos mesmos pedidos por HTTP, para desenvolver e testar a interface em um navegador. Ele só conhece iPhones e contatos inventados e apaga tudo quando para com Ctrl+C. As chaves de IA e a senha dos contatos ficam só na memória. Ele nunca fala com o iCloud. Os pedidos à IA são de verdade: vão para o provedor escolhido.

```bash
cargo run -p griddo-dev-server
```

Como subir a interface junto e as variáveis de ambiente estão em [DEPLOYMENT.md](DEPLOYMENT.md).

| Endereço | O que faz |
|---|---|
| `POST /api/{mesa}/call` | Responde a um pedido |
| `GET /api/{mesa}/events` | Envia os avisos, como eventos do servidor (SSE) |
| `POST /api/{mesa}/export-folder` | Faz as vezes da janela que escolhe a pasta: aponta uma pasta temporária da mesa |
| `POST /api/{mesa}/iphones/{número}` | Faz algo acontecer a um iPhone |
| `POST /api/{mesa}/contacts` | Faz algo acontecer à conta de contatos |
| `GET /` | Entrega a interface já montada, quando `GRIDDO_DEV_SITE` aponta para ela |

`call` responde 200 com o valor, 422 com `code` e `detail` em uma falha e 400 com um texto quando o pedido não tem um formato conhecido. Um pedido pode ter até 64 MB, por causa das imagens.

O servidor só atende quando o cabeçalho `Host` é `localhost` ou um endereço numérico. Sem isso, um site aberto no mesmo navegador poderia alcançá-lo com um nome que aponta para este computador.

### Mesas

Cada nome em `{mesa}` é um computador à parte, com iPhones, contatos, rascunho, ajustes e cópias próprios. A mesa aparece no primeiro pedido. Isso deixa vários testes rodarem ao mesmo tempo. No navegador, `?desk=exemplo` escolhe a mesa. Sem ele, vale `main`.

Toda mesa tem dois iPhones:

| Número | `id` | Nome | No começo |
|---|---|---|---|
| 0 | `SIMULATED-FIRST` | iPhone de teste | No cabo |
| 1 | `SIMULATED-SECOND` | iPhone de trabalho | Fora do cabo |

### Fazer algo acontecer

O corpo aceita os campos abaixo. O que ele não diz fica como estava.

- `connected`: `false` tira o cabo e `true` põe de volta.
- `readiness`: `ready`, `locked` ou `needsTrust`. É o que aparece ao procurar iPhones e o que impede de abrir.
- `delayMs`: quanto cada resposta demora, em milissegundos. No começo, vale `GRIDDO_DEV_DELAY_MS`.
- `condition`: a bateria e o espaço que o iPhone passa a informar.
- `sizes`: o tamanho de alguns apps, por `bundleId`, com `app` e `data` em bytes. O que falta deixa de ser informado.
- `widgets`: widgets do Claude que a pessoa acrescenta agora, com `size` e `choice`.
- `faults`: os defeitos a imitar daqui em diante. A lista nova toma o lugar da anterior, e `[]` tira todos. O cabo que um defeito tirou só volta com `connected: true`.

| Defeito | O que imita |
|---|---|
| `"locked"` | A tela bloqueada: recusa gravar e remover |
| `"ignoresWrites"` | Aceita a gravação e não faz nada |
| `"dropsBeforeWrite"` | O cabo sai antes de o desenho chegar |
| `"dropsAfterWrite"` | O cabo sai depois que o desenho chega |
| `"comesBackAfterWrite"` | O mesmo, com o cabo de volta em seguida |
| `"losesTheAnswer"` | O desenho chega e a resposta se perde |
| `{ "takesReads": 3 }` | O desenho só aparece depois de algumas leituras |
| `"renewsWidgets"` | Os widgets ganham identificadores novos |
| `"resetsWidgets"` | Os widgets esquecem o que a pessoa escolheu |
| `"losesAWidget"` | O primeiro widget some das telas |
| `"movesTheLastItem"` | O último item vai para uma tela só dele |
| `"putsWidgetsFirst"` | Os widgets vão para o começo da tela |
| `{ "refusesRemoval": "com.example.tradutor" }` | O iPhone não deixa remover este app |
| `{ "dropsOnRemoval": "com.example.tradutor" }` | O cabo sai na vez deste app |
| `{ "removesLate": "com.example.tradutor" }` | O iPhone demora e só tira este app depois da conferência |

Nos contatos, o corpo aceita `delayMs` e `faults`, com as mesmas regras. Qualquer e-mail entra, com qualquer senha no formato `abcd-efgh-ijkl-mnop`.

| Defeito | O que imita |
|---|---|
| `"refusesPassword"` | A conta não aceita a senha |
| `{ "goesAwayAfter": 2 }` | A internet cai depois de tantos contatos gravados, no meio do seguinte |
| `{ "changesFirst": "Bruno Teles" }` | Alguém muda este contato no iPhone pouco antes da gravação |
| `{ "refuses": "Bruno Teles" }` | A conta não aceita este contato |

Este exemplo abre um iPhone na mesa `exemplo`, tira o cabo e tenta ler de novo. A última resposta é a falha `device.disconnected`.

```bash
mesa=http://127.0.0.1:4870/api/exemplo
json='content-type: application/json'
curl -s -H "$json" -d '{"type":"connect","id":"SIMULATED-FIRST"}' "$mesa/call"
curl -s -H "$json" -d '{"connected":false}' "$mesa/iphones/0"
curl -s -H "$json" -d '{"type":"refresh"}' "$mesa/call"
```
