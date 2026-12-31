# Dicionário de dados

O Griddo não tem banco de dados nem servidor. O que ele guarda são os ajustes, as cópias das telas e dos contatos, os apelidos dos widgets, o histórico da saúde, se a pessoa quiser, e um log, em arquivos no computador da pessoa, e as chaves de IA e a senha dos contatos, no cofre de senhas do sistema. Este documento diz onde cada dado fica, o que há nele e em que formato o iPhone envia as telas.

- [Onde cada coisa fica](#onde-cada-coisa-fica)
- [Ajustes](#ajustes)
- [Cópias das telas](#cópias-das-telas)
- [Cópia dos contatos](#cópia-dos-contatos)
- [Apelidos dos widgets](#apelidos-dos-widgets)
- [Histórico da saúde](#histórico-da-saúde)
- [Lista da exportação](#lista-da-exportação)
- [Chaves de IA](#chaves-de-ia)
- [Senha dos contatos](#senha-dos-contatos)
- [Log](#log)
- [O que só existe na memória](#o-que-só-existe-na-memória)
- [Formato das telas do iPhone](#formato-das-telas-do-iphone)
- [Dados que vêm com o Griddo](#dados-que-vêm-com-o-griddo)

Os motivos de segurança e privacidade estão em [SECURITY.md](SECURITY.md).

## Onde cada coisa fica

| O quê | Onde | Até quando |
|---|---|---|
| Ajustes | `settings.json`, na pasta de dados | Até a pessoa apagar |
| Cópias das telas | `backups/`, na pasta de dados | Até a pessoa apagar |
| Cópias dos contatos | `contacts/`, na pasta de dados | Até a pessoa apagar |
| Apelidos dos widgets | `widgets/`, na pasta de dados | Até a pessoa tirar o apelido ou apagar |
| Histórico da saúde, se a pessoa quiser | `health/`, na pasta de dados | O prazo dos ajustes, ou até a pessoa apagar |
| Originais exportados e a lista deles, se a pessoa quiser | A pasta que ela escolheu | Até a pessoa apagar |
| Chaves de IA guardadas | Cofre de senhas do sistema | Até a pessoa remover |
| E-mail e senha dos contatos, se a pessoa quiser | Cofre de senhas do sistema | Até a pessoa sair da conta |
| Log | `griddo.log`, na pasta de logs | Dois arquivos de 1 MB, no máximo |
| Rascunho, últimos usos, ícones | Memória | Até o Griddo fechar |
| Lista das mídias, miniaturas e resumos dos arquivos | Memória | Até outro iPhone ser aberto ou o Griddo fechar |
| Contatos lidos, escolhas e edições | Memória | Até a pessoa sair da conta ou o Griddo fechar |

O caminho das duas pastas em cada sistema está em [DEPLOYMENT.md](DEPLOYMENT.md#pastas-e-arquivos). A das cópias das telas também se abre em "Ajustes", "Cópias", "Abrir pasta", e a dos contatos, na tela das cópias deles.

O registro de confiança entre o iPhone e o computador não fica com o Griddo. Ele é do serviço USB do sistema, que no Windows e no macOS é o da Apple.

O [servidor de desenvolvimento](API.md#servidor-de-desenvolvimento) guarda tudo em uma pasta temporária, que apaga quando para com Ctrl+C.

## Ajustes

`settings.json` é um JSON com os campos abaixo, em camelCase. Um campo ausente vale o de sempre, e um campo desconhecido é ignorado. Por isso o arquivo de outra versão do Griddo costuma servir. Já um valor que esta versão não conhece, como um tema novo, faz o arquivo inteiro ser tratado como danificado.

| Campo | Tipo | Valor de sempre | Limites | Onde se muda |
|---|---|---|---|---|
| `language` | `"pt-BR"`, `"en-US"` ou `null` | `null` | | "Geral", "Idioma" |
| `theme` | `"system"`, `"light"` ou `"dark"` | `"system"` | | "Geral", "Aparência" |
| `reduceMotion` | booleano | `false` | | "Geral", "Reduzir movimento" |
| `organize.style` | `"routine"`, `"subject"` ou `"minimal"` | `"routine"` | | Etapa "Telas", "Pedir uma sugestão" |
| `organize.keepFolders` | booleano | `false` | | "Sugestão das telas" |
| `organize.smallestFolder` | número de apps | 2 | 1 a 99 | "Sugestão das telas" |
| `cleanup.unusedDays` | dias | 21 | 1 a 3650 | "Limpeza" |
| `cleanup.offloaded` | booleano | `true` | | "Limpeza" |
| `protections.bundleIds` | lista de `bundleId` | vazia | | "Limpeza" e etapa "Uso" |
| `protections.words` | lista de palavras | vazia | | "Limpeza" |
| `patience.reads` | leituras | 20 | 2 a 240 | "Avançado" |
| `patience.waitMs` | milissegundos | 500 | 50 a 10000 | "Avançado" |
| `cable.address` | texto, `endereço:porta` | vazio | | "Avançado" |
| `cable.detectionSeconds` | segundos | 3 | 1 a 600 | "Avançado" |
| `cable.requestSeconds` | segundos | 10 | 1 a 600 | "Avançado" |
| `cable.pairingSeconds` | segundos | 60 | 1 a 600 | "Avançado" |
| `cable.appsSeconds` | segundos | 60 | 1 a 600 | "Avançado" |
| `cable.removalSeconds` | segundos | 120 | 1 a 600 | "Avançado" |
| `cable.writeReplySeconds` | segundos | 2 | 1 a 600 | "Avançado" |
| `pictures.longestSide` | pixels | 1800 | 640 a 4096 | "Avançado" |
| `pictures.most` | imagens por vez | 10 | 1 a 20 | "Avançado" |
| `pictures.fromIphone` | booleano | `true` | | "Avançado" |
| `pictures.lookSeconds` | segundos | 2 | 1 a 60 | "Avançado" |
| `ai.provider` | `id` do provedor | `"anthropic"` | | Janela da chave |
| `ai.models` | modelo por provedor | vazio | | Janela da chave |
| `ai.modelsForPeople` | modelo por provedor | vazio | | "Contatos" |
| `ai.addresses` | endereço por provedor | vazio | | Janela da chave |
| `ai.effort` | `"low"`, `"medium"` ou `"high"` | `"medium"` | | "Sugestão por IA" |
| `ai.maxOutputTokens` | tokens | 16000 | 1000 a 128000 | "Avançado" |
| `ai.timeoutSeconds` | segundos | 300 | 10 a 3600 | "Avançado" |
| `contacts.region` | duas letras de um país | `"BR"` | um país que existe | "Contatos" |
| `contacts.areaCode` | texto, só números | vazio | até 5 números | "Contatos" e a tela dos contatos |
| `contacts.address` | endereço `https` | vazio | | "Avançado" |
| `contacts.timeoutSeconds` | segundos | 30 | 5 a 600 | "Avançado" |
| `contacts.batch` | contatos por vez | 50 | 1 a 200 | "Avançado" |
| `contacts.reads` | leituras | 5 | 1 a 60 | "Avançado" |
| `contacts.waitMs` | milissegundos | 1000 | 50 a 30000 | "Avançado" |
| `photos.largeVideoMb` | MB | 100 | 1 a 100000 | "Fotos" |
| `photos.page` | mídias por vez | 60 | 12 a 500 | "Fotos" |
| `photos.pieceKb` | KB | 1024 | 64 a 4096 | "Avançado" |
| `photos.previewMb` | MB | 8 | 1 a 64 | "Avançado" |
| `health.keepHistory` | booleano | `false` | | "Saúde" e a tela da saúde |
| `health.keepDays` | dias | 365 | 1 a 3650 | "Saúde" |
| `health.batch` | apps por vez | 10 | 1 a 100 | "Avançado" |

Os nomes entre aspas na última coluna são partes da tela "Ajustes", quando não há outra indicação. A janela da chave se abre no botão "Adicionar chave" ou "Trocar".

O que não se vê pelo nome:

- **`language`** fica `null` até a primeira abertura, quando a interface escolhe pelo idioma do sistema. Ele também decide o nome das pastas novas.
- **`organize.style`**: `routine` põe primeiro o dia a dia, depois o trabalho, os dois fora de pastas, e por fim o resto, em pastas por assunto. `subject` põe até o trabalho em pastas. `minimal` usa o mínimo de telas e deixa fora de pasta só parte dos apps do dia a dia.
- **`cleanup.unusedDays`** é escolhido em semanas na tela. O arquivo aceita qualquer número de dias.
- **`protections`** soma à proteção que vem com o Griddo e nunca a diminui. As palavras valem inteiras, sem diferença de acento nem de maiúscula: "inter" não alcança "Pinterest".
- **`patience`** diz quantas vezes e com que intervalo ler as telas depois de gravar. O mínimo é 2 porque são duas leituras iguais seguidas que mostram que o iPhone terminou.
- **`pictures.fromIphone`** pega pelo cabo os prints tirados com a etapa "Uso" aberta, e **`pictures.lookSeconds`** é o tempo entre duas buscas. Depois de uma falha, a espera é cinco vezes maior.
- **`cable.address`** só aceita endereço numérico com porta, como `127.0.0.1:27015`. Vazio usa o lugar de sempre do sistema.
- **`ai.addresses`** troca o endereço de um provedor. A tela só o oferece para "Outro endereço". Um `http` só vale para este computador ou para a rede de casa.
- **`ai.effort`** e **`ai.maxOutputTokens`** vão para qualquer provedor. No Claude, o primeiro só vai quando a API diz que o modelo o aceita, e o segundo vai sempre. Nos outros, se um dos dois é recusado, o Griddo pergunta de novo sem esse e vale o padrão do modelo.

- **`ai.modelsForPeople`** só vale para achar empresas nos nomes dos contatos. Vazio usa o inicial do provedor para isso ou, na falta dele, o modelo de sempre, se ele puder. As regras estão em [INTEGRATIONS.md](INTEGRATIONS.md#perguntas-sobre-pessoas).
- **`contacts.region`** e **`contacts.areaCode`** completam os telefones que não dizem o país ou o DDD. Um país que não existe volta a ser o Brasil, e o que não é número sai do DDD.
- **`contacts.address`** vazio usa o iCloud. Ele não muda com uma conta aberta.
- **`contacts.reads`** e **`contacts.waitMs`** dizem quantas vezes e com que intervalo ler a conta depois de gravar.
- **`photos.pieceKb`** é quanto de um arquivo fica na memória por vez, e **`photos.previewMb`** é a maior foto aberta inteira só para ser mostrada, quando não traz miniatura.
- **`health.keepDays`** só apaga as medições velhas quando uma nova é guardada.

Os limites estão em `crates/service/src/settings.rs`. Os tipos e os valores de sempre estão lá, em `crates/core/src`, em `crates/contacts/src`, em `crates/ai/src/provider.rs` e em `crates/device/src/config.rs`. Um número fora do limite é levado ao limite mais próximo, tanto ao ler como ao salvar, para que nenhum valor deixe o Griddo esperando para sempre. Um número que não cabe no campo, como um negativo, faz o arquivo inteiro ser tratado como danificado.

### Como o arquivo é gravado

O arquivo novo é escrito inteiro e sincronizado com o disco em `settings.new.json`, e só então toma o lugar do antigo. Uma queda de energia deixa um dos dois, nunca a metade. No Linux e no macOS só o dono abre a pasta (0700) e o arquivo (0600).

Um arquivo que não serve nunca é descartado em silêncio:

| Situação | O que acontece com ele |
|---|---|
| O conteúdo está danificado | Vira `settings.damaged.json` na hora |
| O sistema não deixa ler, mesmo depois de algumas tentativas | Vira `settings.unread.json` antes da primeira gravação |

Se já houver um com esse nome, o novo ganha um número: `settings.unread-2.json`. Nenhum é apagado nem trocado.

Nos dois casos o Griddo abre com os valores de sempre, e `about` responde `settingsLost: true`.

`settings.json` pode dizer algo sobre a pessoa, por causa dos apps e das palavras que ela protegeu. A chave de IA nunca está nele.

## Cópias das telas

Uma cópia guarda a ordem dos ícones, das pastas e dos widgets. Não guarda apps, dados de apps nem os espaços vazios entre os ícones, que o iPhone não informa. O código está em `crates/core/src/backup.rs`.

```text
backups/
  0123456789abcdef/                 um iPhone
    2026-01-31T12-00-00Z.plist      as telas
    2026-01-31T12-00-00Z.json       os detalhes
    2026-01-31T12-00-00Z-2.plist    outra cópia do mesmo segundo
    2026-01-31T12-00-00Z-2.json
```

O nome da pasta são os 16 primeiros caracteres do SHA-256 de `griddo:` mais o identificador do iPhone. Assim o identificador não aparece na pasta do Griddo. Quem o guarda inteiro é o serviço USB do sistema, no registro de confiança. O nome do arquivo é o momento em UTC, seguido de um número quando já existe outro igual.

O `.plist` é uma lista de propriedades em XML com o que o iPhone enviou, no [formato das telas](#formato-das-telas-do-iphone). O `.json` traz o que a tela "Restaurar" mostra:

| Campo | O que é |
|---|---|
| `id` | O nome do arquivo, sem a extensão |
| `createdAt` | Momento da cópia, em RFC 3339 |
| `reason` | Por que foi feita |
| `deviceName`, `productType`, `iosVersion` | Nome do iPhone, modelo (como `iPhone17,1`) e versão do iOS |
| `contents` | Quantas telas, pastas, apps, sites (`webClips`) e widgets há nela. Uma pilha conta como um widget |
| `sha256` | Soma do arquivo `.plist` |

| `reason` | Quando |
|---|---|
| `opened` | O iPhone foi aberto ou lido de novo |
| `beforeWrite`, `afterWrite` | Antes e depois de gravar |
| `beforeRemoval`, `afterRemoval` | Antes e depois de remover apps |
| `asked` | A pessoa pediu |
| `imported` | Veio de um arquivo |

As automáticas, que são todas menos as duas últimas, não se repetem: se a cópia mais nova já tem as mesmas telas, vale ela. Por isso a cópia citada antes de uma gravação costuma ter `reason` igual a `opened`.

Regras que o código garante:

- **O Griddo nunca apaga nem sobrescreve uma cópia.** Não há limpeza automática: quem quiser espaço apaga os arquivos à mão.
- **Sem cópia, nada é gravado nem removido.** A cópia é lida de volta logo depois de salva.
- **A soma é conferida a cada leitura.** Um `.plist` alterado dá `backup.damaged`. Um `.json` ilegível ou renomeado aparece na lista de arquivos com problema. Um `.plist` sem o `.json` não aparece.
- **Só o dono lê**, no Linux e no macOS: 0700 nas pastas e 0600 nos arquivos.

As cópias não são cifradas e têm nomes de apps e de sites.

Uma cópia trazida de um arquivo passa a ser do iPhone aberto naquele momento. O nome, o modelo e a data nos detalhes são os desse iPhone e da importação, não os da origem do arquivo. O arquivo precisa ser uma lista de propriedades em XML de até 4 MB.

A demonstração também gera cópias, em uma pasta própria.

## Cópia dos contatos

Feita antes de cada gravação de contatos, inclusive a que desfaz outra. O [teste de gravação](DEPLOYMENT.md#testar-a-gravação) usa o mesmo formato, na pasta de `GRIDDO_CONTACTS_COPIES`. O código está em `crates/contacts/src/copies.rs`.

```text
contacts/
  0123456789abcdef/                 uma conta: o começo do SHA-256 de "griddo:" mais o e-mail
    2026-01-31T12-00-00Z.vcf        os contatos como estavam, só os que iam mudar
    2026-01-31T12-00-00Z.json       os detalhes
    2026-01-31T12-00-00Z-2.vcf      outra cópia do mesmo segundo
    2026-01-31T12-00-00Z-2.json
```

| Campo dos detalhes | O que é |
|---|---|
| `id` | Nome dos dois arquivos |
| `createdAt` | Momento da cópia, em RFC 3339 |
| `cards` | Quantos contatos há nela |
| `sha256` | Resumo do `.vcf`. Se ele não bate, a cópia é recusada |

- O `.vcf` é um arquivo de contatos comum, que outros programas abrem. **Ele não é cifrado.**
- Como nas telas, a cópia é lida de volta logo depois de salva, e o Griddo nunca apaga nem sobrescreve uma.

## Apelidos dos widgets

Um JSON por iPhone em `widgets/`. O nome do arquivo é o mesmo resumo do identificador que dá nome à pasta das cópias. Cada apelido leva a três resumos (SHA-256): o da instância, o do app, tipo e tamanho e o do que foi escolhido. O arquivo mostra o apelido, e nada do que a pessoa escolheu dá para ler de volta. O apelido não vai para o iPhone.

## Histórico da saúde

Só existe se a pessoa ligar "Guardar histórico neste computador". É um JSON por iPhone em `health/`, com o mesmo nome de arquivo dos apelidos.

| Campo | O que tem |
|---|---|
| `version` | Número do formato |
| `space` | Data, espaço total e espaço livre de cada medição completa |
| `last` | A última medição completa: a data, o espaço e, por `bundleId`, o tamanho do app, o dos dados e se o iOS o descarregou |

Não há nome nem identificador do iPhone, nomes de apps ou último uso. Um arquivo que não dá para ler vale como histórico vazio, e a pessoa pode apagá-lo na tela.

## Lista da exportação

`.griddo-export.json`, na pasta que a pessoa escolheu e só se ela marcar "Deixar uma lista na pasta". Para cada cópia há um resumo (`source`) do iPhone com o arquivo de origem, o lugar da cópia dentro da pasta, o tamanho e o SHA-256. O caminho da cópia tem o nome do arquivo. O nome e o identificador do iPhone não estão lá. Uma lista que não serve vira `.griddo-export.unread-1.json` e nunca é apagada.

## Chaves de IA

Uma chave que a pessoa decidiu guardar vai para o cofre de senhas do sistema, em uma entrada por provedor:

| Parte da entrada | Valor |
|---|---|
| Serviço | `Griddo` |
| Conta | `ai:` mais o `id` do provedor, como `ai:anthropic` |
| Conta, quando o endereço não é o de sempre do provedor | A mesma, mais `@` e o começo do endereço, como `ai:other@https://ia.example.com` |

O nome com que cada sistema mostra a entrada está em [SECURITY.md](SECURITY.md#os-direitos-da-pessoa).

Qual é o cofre de cada sistema está em [INTEGRATIONS.md](INTEGRATIONS.md#cofre-de-senhas).

A chave de "Outro endereço" pertence ao endereço digitado: um endereço novo começa sem chave, para que ela não seja enviada a quem não a emitiu.

Uma chave não guardada fica só na memória e vence a guardada enquanto existe. Escolher não guardar apaga a que estava no cofre. Sem um cofre que responda, é o único modo que funciona. O código está em `crates/service/src/vault.rs`.

## Senha dos contatos

A senha de app fica no mesmo cofre, no serviço `Griddo`, na conta `contacts:icloud`. Com outro servidor, a conta é `contacts:` mais o começo do endereço, como `contacts:https://dav.example.com`, para que uma senha nunca vá ao servidor de outra. O conteúdo é o e-mail e a senha, juntos, para que o e-mail não fique em nenhum arquivo.

Ela só é guardada se a pessoa quiser e depois que a conta a aceita. "Sair da conta" a apaga.

## Log

`griddo.log` ajuda a entender um problema. Quando passa de 1 MB, o Griddo troca de arquivo e mantém só um antigo. Os horários são os do computador.

O que entra e o que nunca entra está em [SECURITY.md](SECURITY.md#log). A regra está em `apps/desktop/src-tauri/src/logs.rs`.

## O que só existe na memória

Some quando o Griddo fecha ou quando outro iPhone é aberto:

- o identificador do iPhone, as telas lidas, os apps e os tamanhos;
- o rascunho e o histórico de desfazer;
- **o último uso de cada app**, que diz muito sobre a pessoa;
- as respostas da etapa "Uso" e as imagens dela;
- os ícones;
- a lista das fotos e dos vídeos, com nomes e datas, as miniaturas e os resumos do conteúdo;
- as medições da saúde, quando o histórico está desligado;
- a leitura dos widgets de antes, para achar o que chegou;
- o retrato da primeira tela, que tem nomes e avisos e só dura enquanto aparece.

As chaves de IA não guardadas ficam até o Griddo fechar, mesmo que outro iPhone seja aberto, ou até a pessoa usar "Remover chave".

## Formato das telas do iPhone

O iPhone envia uma lista de listas. A primeira é a barra (o dock), e cada uma das outras é uma tela. O Griddo lê os campos abaixo e devolve todos os outros como vieram, mesmo os que não conhece. Há duas exceções: ele tira as frações de segundo das datas e, ao gravar, repete em `uniqueIdentifier` o que a pessoa escolheu em cada widget fora de uma pilha.

```text
[
  [app, app, app, app],            a barra
  [widget, app, pasta, app],       a primeira tela
  [app, site]                      a segunda
]
```

O tipo de cada item sai dos campos que ele tem. A primeira linha que servir vale:

| Tipo | Como se reconhece | Outros campos lidos |
|---|---|---|
| Pasta | `listType` igual a `folder` | `displayName`, `iconLists` (uma lista de itens por página) |
| Pilha de widgets | `elements` com mais de um | `gridSize`. Em cada elemento, os do widget |
| Widget | `elementType`, `elements` ou `iconType` igual a `custom` | `gridSize`, `containerBundleIdentifier` (o app dono), `widgetIdentifier`, `userSelectedElementIdentifier` (o que a pessoa escolheu nele) |
| Site salvo na tela | `webClipURL` | `displayName` |
| App | `bundleIdentifier` ou `displayIdentifier` | `displayName` |
| Desconhecido | Nenhum dos anteriores | `displayName`, `gridSize` |

O que engana:

- Um `iconLists` não basta para ser pasta, porque os widgets têm um vazio.
- Um app que o iOS descarregou vem sem `bundleIdentifier`. O `displayIdentifier` diz qual é.
- Um widget vem sem nome. O Griddo mostra o do app dono. Quando o dono é um app do iOS que não está em nenhuma tela, o nome vem de [`ios_apps.json`](#dados-que-vêm-com-o-griddo) e, na falta dele, vale o fim do identificador.
- Os apps que estão só na Biblioteca de Apps não vêm nesta lista. O Griddo os descobre comparando com os apps instalados.
- Uma tela com espaços vazios vem igual a uma sem eles.

O que o iPhone faz com a lista ao gravar está em [crates/device/README.md](../crates/device/README.md).

### Identificadores dentro do Griddo

Cada item ganha um `id` com o tipo e o identificador que veio do iPhone: `app:`, `clip:`, `widget:` ou `folder:`. Uma pilha também usa `widget:`, porque quando fica com um widget só ela vira esse widget, com o mesmo identificador. Um item desconhecido usa `other:` e uma soma do conteúdo. Se dois ficarem iguais, o segundo recebe `#2`. Uma pasta criada no Griddo começa com `new:`, `topic:` ou `ai:` (a que a IA sugeriu), e o iPhone não vê esse nome.

O iPhone pode trocar o identificador de um widget ao gravar. Por isso, ao comparar duas leituras, o que sobra é casado pelo que é: o app dono, o tipo e o tamanho.

### Tamanhos e limites

Um app, um site ou uma pasta ocupa um lugar. Um widget ocupa conforme `gridSize`:

| `gridSize` | Colunas por linhas | Lugares |
|---|---|---|
| `small` | 2 por 2 | 4 |
| `medium` | 4 por 2 | 8 |
| `large` | 4 por 4 | 16 |
| `extraLarge` | 4 por 6 | 24 |

Um tamanho fora desta tabela não é adivinhado. O widget continua onde está, e a tela dele pode perder itens, mas não receber.

Os limites vêm do próprio iPhone, em `getHomeScreenIconMetrics`. O que ele não disser fica com o valor da tabela:

| Limite | Valor | Campo do iPhone |
|---|---|---|
| Colunas e linhas da tela | 4 e 6 | `homeScreenIconColumns`, `homeScreenIconRows` |
| Itens na barra | 4 | `homeScreenIconDockMaxCount` |
| Telas | 15 | `homeScreenIconMaxPages` |
| Colunas e linhas da pasta | 3 e 3 | `homeScreenIconFolderColumns`, `homeScreenIconFolderRows` |
| Páginas de uma pasta | 15 | `homeScreenIconFolderMaxPages` |

Widgets só ficam em telas, e uma pasta não entra em outra. Uma tela que o iPhone já mostrava é sempre aceita, mesmo que passe de um limite.

O código está em `item.rs`, `snapshot.rs` e `grid.rs`, em `crates/core/src`. `crates/simulator/data/iphone.json` tem um exemplo de cada tipo, menos o desconhecido.

## Dados que vêm com o Griddo

Estes arquivos entram no programa ao compilar. Mudar um deles pede uma versão nova, mas não pede mudança no código.

| Arquivo | O que decide |
|---|---|
| `crates/core/data/protected.json` | Quais apps o Griddo nunca sugere remover, e por quê |
| `crates/core/data/topics.json` | O assunto de cada app e o nome das pastas |
| `crates/core/data/ios_apps.json` | O nome dos apps do iOS, para os widgets deles |
| `crates/core/data/widgets.json` | O app do Claude e os tipos de widget dele já vistos em um iPhone, hoje nenhum |
| `crates/ai/data/providers.json` | Os provedores de IA oferecidos |
| `crates/ai/prompts/*.md` | As instruções enviadas à IA |
| `crates/contacts/data/brazil.json` | Os DDDs e os telefones de serviço do Brasil |
| `crates/contacts/data/names.json` | O que fica em letra pequena ou grande em um nome |
| `crates/contacts/data/companies.json` | As palavras que mostram uma empresa em um nome |
| `crates/contacts/data/labels.json` | Os rótulos que a Apple conhece, como "Casa" e "Mãe" |
| `crates/simulator/data/contacts.vcf` | Os contatos inventados dos testes |
| `crates/simulator/data/iphone.json` | O iPhone da demonstração e dos testes |
| `crates/simulator/data/album.json` e `photos/` | As fotos desenhadas para a demonstração e os testes |

`protected.json` e `topics.json` descrevem apps do mesmo jeito:

- `bundleIds`: apps exatos;
- `words`: palavras ou expressões inteiras no nome, sem diferença de acento nem de maiúscula. Um nome que junta duas palavras, como "CamScanner", precisa da própria entrada;
- `genres`: números de gênero da App Store, como 6015 para finanças;
- `prefixes`: começos de `bundleId`, só usados pelos assuntos.

Um app é procurado primeiro por `bundleIds`, depois por `words`, `genres` e `prefixes`. O que é mais exato ganha.

**`protected.json`** tem uma descrição para cada motivo: `password`, `document`, `bank`, `health`, `message` e `media`. Quando dois servem pelo mesmo critério, vale o primeiro desta ordem, que está no tipo `Protection` e não no arquivo. `gameGenres` evita que um jogo seja protegido pelo nome ou pelo gênero: é jogo quem tem um desses como gênero principal na App Store. `keptOnServers` lista apps em que o gênero não basta, porque o conteúdo deles está na internet. Tirar um app, uma palavra ou um gênero das descrições pode fazer o Griddo sugerir a remoção de um app com dados que só existem no iPhone.

**`topics.json`** é uma lista em ordem: a das pastas na sugestão e a de quem ganha quando dois assuntos servem. O `id` `work` tem tela própria no jeito "Por rotina". O último da lista recebe o que não coube em nenhum outro, então precisa continuar sendo `other`. Cada assunto tem nome nos dois idiomas, com até 14 letras.

**`ios_apps.json`** dá o nome de cada app do iOS nos dois idiomas. O iPhone só informa o nome de um deles quando o app está em uma tela.

**`providers.json`** é explicado em [INTEGRATIONS.md](INTEGRATIONS.md#como-acrescentar-um-provedor). O primeiro da lista é o de quem nunca escolheu. O `id` também nomeia a chave no cofre e os campos dos ajustes: trocar o de um provedor faz a pessoa perder a chave e o modelo escolhidos.

**`iphone.json`** descreve os apps e depois a barra e as telas, com os apps pelo nome. Quem não aparece em nenhuma tela fica só na Biblioteca de Apps. `lastUsedDays` só existe aqui: um iPhone de verdade não informa o último uso. Tudo nele é inventado, com `com.example` nos apps que não existem. Vários testes citam apps deste arquivo pelo nome.

Depois de mudar um destes arquivos, rode os testes, que os leem inteiros:

```bash
cargo test -p griddo-core -p griddo-ai -p griddo-simulator -p griddo-service
```
