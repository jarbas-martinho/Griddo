# Arquitetura

O Griddo é um programa de computador feito em Rust, com uma janela Tauri 2 que mostra uma interface em React. Todas as regras ficam em um núcleo (`crates/core`) que não conhece cabo, janela nem rede. As outras partes levam pedidos até ele ou levam para o iPhone o que ele aprovou.

```mermaid
flowchart LR
    janela[Janela Tauri] --> servico
    navegador[Navegador] --> dev[dev-server] --> servico
    servico[service] --> nucleo[core]
    servico --> midia[media] -- contrato DeviceSession --> device
    servico --> ia[ai] --> provedor[Provedor de IA]
    servico --> contatos[contacts] -- contrato ContactAccount --> icloud[contacts-icloud] --> conta[Conta do iCloud]
    contatos -- contrato ContactAccount --> simulator
    nucleo -- contrato DeviceSession --> device --> iphone[iPhone no cabo]
    nucleo -- contrato DeviceSession --> simulator[simulator, em memória]
```

As setas mostram o caminho de um pedido, não as dependências entre os crates, que estão na tabela.

## As partes

| Parte | O que faz | O que não pode fazer | Depende de |
|---|---|---|---|
| `crates/core` | Modelo das telas e todas as regras | Falar com cabo, janela ou rede | nenhum outro crate do projeto |
| `crates/device` | Leva dados pelo cabo | Decidir o que pode ser gravado ou removido | `core` |
| `crates/simulator` | Imita um iPhone, com fotos inventadas, e uma conta de contatos em memória | Ter opinião sobre a organização das telas ou dos contatos | `core`, `contacts` |
| `crates/ai` | Conversa com os provedores de IA | Gravar, remover ou mudar o desenho | `core` |
| `crates/media` | Lista as fotos e os vídeos, acha os idênticos e exporta cópias conferidas | Gravar no iPhone, escrever por cima de um arquivo do computador ou guardar nomes | `core` |
| `crates/contacts` | Lê cartões de contato, sugere consertos e tem todas as regras para gravá-los | Falar com a rede ou mudar um cartão sem o sim da pessoa | nenhum outro crate do projeto |
| `crates/contacts-icloud` | Leva cartões de uma conta do iCloud e para ela | Decidir o que pode ser gravado, criar ou apagar um contato, mandar a senha a outro lugar | `contacts` |
| `crates/service` | Responde aos pedidos da interface e guarda o iPhone e a conta de contatos abertos | Gravar ou remover sem a aprovação de `core` ou de `contacts` | `core`, `ai`, `device`, `media`, `contacts`, `contacts-icloud`, `simulator` |
| `crates/dev-server` | Oferece o mesmo serviço por HTTP a um navegador | Alcançar um iPhone real | `core`, `service`, `simulator` |
| `apps/desktop` | Mostra as telas e recebe as escolhas da pessoa | Calcular layouts ou montar dados para o iPhone | `core`, `ai`, `service` (só a janela, `src-tauri`) |

O site, em `site`, só apresenta o Griddo. Não faz parte do programa e não usa nada dele.

O núcleo e a IA usam o `simulator` nos próprios testes. A única entrada e saída do núcleo são arquivos dele no computador: as cópias (`backup.rs`), os apelidos dos widgets (`nickname.rs`) e o histórico da saúde (`health.rs`). A de `contacts` são as cópias (`copies.rs`), e a de `media`, a pasta que a pessoa escolheu para exportar. Contatos e telas só se encontram no serviço: nenhum dos dois núcleos conhece o outro.

## Contrato com o iPhone

`crates/core/src/device.rs` define dois traits, implementados por `crates/device` e por `crates/simulator`.

- `DeviceGateway` acha os aparelhos: `devices()` lista e `connect()` abre a conexão.
- `DeviceSession` é um iPhone que confia no computador: `info()`, `grid()`, `read_icon_state()`, `write_icon_state()`, `apps()`, `data_sizes()`, `remove_app()`, `icon_png()`, `condition()`, `first_screen_png()`, `diagnostics()`, `takes_widget_changes()` e, para as fotos, `media()`, `media_file()` e `read_media()`.

O que cada lado garante:

1. **O transporte é fino.** `read_icon_state()` devolve a lista como veio do iPhone, em um `RawIconState`. Quem interpreta é o núcleo.
2. **Só o núcleo libera uma mudança.** `write_icon_state()` recebe um `ApprovedWrite` e `remove_app()` recebe um `ApprovedRemoval`. Os dois tipos só podem ser criados dentro do núcleo e são consumidos no uso. Nos testes de quem implementa o contrato, o recurso `test-support` libera `for_tests()`.
3. **Nada que muda o iPhone é repetido sozinho.** Se a conexão cair no meio, a implementação devolve o erro ou, quando a gravação já saiu, `Ok`. Nos dois casos o núcleo lê de novo para saber o que aconteceu.
4. **`Ok` em uma gravação só diz que o pedido saiu e que nenhuma recusa voltou.** O núcleo lê as telas outra vez e compara. Com a tela bloqueada, a implementação devolve `DeviceError::Locked` sem enviar nada.
5. **Procurar não incomoda.** `devices()` é chamado a cada poucos segundos: tem de ser rápido e não pode fazer o iPhone perguntar nada. Quem faz aparecer "Confiar neste computador?" é `connect()`, que devolve `NeedsTrust` enquanto a pessoa não responde.
6. **Cada iPhone aparece uma vez.** Quando o mesmo aparelho responde por cabo e por Wi-Fi, vale o cabo.
7. **Medir dados é lento.** `apps()` traz tudo menos o tamanho dos dados. `data_sizes()` mede poucos apps por vez, e a interface completa a lista aos poucos.
8. **Só se pede o que se usa.** `InstalledApp::ATTRIBUTES` lista os campos pedidos sobre cada app. O `iTunesMetadata` traz também dados da conta Apple: o núcleo lê os números de gênero e descarta o resto.
9. **O identificador do iPhone (UDID) é dado pessoal.** O `Debug` de `DeviceId` mostra só o final.
10. **O retrato da primeira tela é só para olhar.** Ele traz nomes, avisos e o conteúdo dos widgets. Não vai para arquivo, log nem IA.
11. **As fotos só se leem.** O contrato não tem como criar, mudar ou apagar uma. A leitura vem em pedaços, para um vídeo grande não ocupar a memória, e um caminho que a listagem não deu é recusado.
12. **O que não foi conferido fica sem resposta.** `diagnostics()` devolve `None` e `takes_widget_changes()` devolve `false` em um iPhone real, até alguém medir o que ele faz. Só o simulador responde.

O que foi medido em um iPhone real está em [crates/device/README.md](../crates/device/README.md).

## Modelo das telas

`Snapshot::from_raw()` separa uma leitura em duas partes:

- os **itens** (`Item`), cada um com o valor original que veio do iPhone;
- o **layout** (`Layout`), que só guarda a posição dos identificadores na barra de baixo, nas telas e nas pastas.

Organizar é mudar o layout. Os itens nunca mudam.

| `ItemKind` | O que é | Onde pode ficar |
|---|---|---|
| `App` | App instalado | Tela, pasta ou barra |
| `WebClip` | Site salvo na tela | Tela, pasta ou barra |
| `Widget` | Um widget | Só em uma tela |
| `WidgetStack` | Vários widgets no mesmo lugar | Só em uma tela |
| `Unknown` | Algo que esta versão não conhece | Tela, pasta ou barra |

Uma pasta não é um item: ela é uma entrada do layout (`Entry::Folder`), com nome e páginas.

**O desconhecido é preservado.** Um tipo novo de item entra como `Unknown` e volta intacto. Os campos que o Griddo não conhece ficam no valor original, inclusive nas pastas. Um widget de tamanho desconhecido também é aceito, mas a tela dele só pode perder itens: sem saber quanto ele ocupa, não há como dizer que outro cabe.

**`Snapshot::compose()` é o único caminho de volta** ao formato do iPhone. Ele recusa um layout que perca, repita ou invente itens. Só pastas são criadas ou renomeadas. Há duas adaptações nos valores: o núcleo tira as frações de segundo das datas, que não existem em XML, e `crates/device` repete a escolha de um widget no campo onde o iPhone a procura ao receber as telas.

**A ordem segue a do iPhone.** O iPhone dá um lugar a cada item e depois os lista por linha e coluna. `GridSpec::arrange()` imita essa regra, com os limites que o próprio aparelho informa, e `order::as_listed()` põe todo layout nessa ordem. Assim, dois layouts são iguais exatamente quando as telas parecem iguais.

## Do arrasto à gravação

### Mudar o desenho

O `Draft`, chamado de rascunho em [API.md](API.md), é o desenho em que a pessoa trabalha. Ele começa como o iPhone estava na leitura e guarda os passos para desfazer e refazer.

Enquanto a pessoa arrasta, a interface pede `preview` e recebe como as telas ficariam. Ao soltar, ela pede `edit` com um `Edit`: mover itens ou pastas, criar, renomear ou desfazer uma pasta, ou mover uma tela. Pelo teclado, um `Edit` próprio (`nudge`) leva o item alguns lugares adiante, e é o Rust que acha o próximo lugar que muda a ordem. Uma mudança que não cabe é recusada e o desenho fica como estava. Se a pessoa escolher "Abrir espaço", o que sobra vai para a próxima tela com lugar. Desfazer uma pasta abre espaço sem perguntar.

Nada disso chega ao iPhone.

### Propor e aprovar

`Proposal::new()` recusa um desenho sem mudanças ou com algo que não cabe. A proposta tem um `fingerprint`, um resumo calculado sobre as telas de antes e as de depois. A interface mostra o que muda, o que o iPhone vai trazer de volta e como as telas devem ficar.

O sim da pessoa volta com o mesmo `fingerprint`. Com outro, `approve()` recusa. Isso impede que se grave algo diferente do que estava na revisão. Qualquer mudança no desenho descarta a proposta.

### Gravar e conferir

`write::write()` segue sempre esta ordem:

1. Lê as telas de novo e confere se os itens são os mesmos. Se algum entrou ou saiu desde o sim da pessoa, nada é gravado (`IphoneChanged`). Um ícone que só mudou de lugar no iPhone não atrapalha, nem um widget a menos em uma pilha, que conta como um item só.
2. Guarda uma cópia dessas telas e a relê do disco. Se a cópia mais nova já é igual, ela serve. Sem cópia, nada é gravado.
3. Monta as telas novas com `compose()`.
4. Compara os valores de antes e de depois por um caminho independente, que não confia no resto do núcleo. Se algo se perdeu, mudou ou se repetiu, nada é gravado (`LostItems`).
5. Cria o `ApprovedWrite` e envia, uma vez só.
6. Lê até o iPhone mostrar o que foi pedido em duas leituras iguais seguidas, ou até acabar o limite de `Patience` (nos ajustes).
7. Compara a última leitura com o que foi pedido.

Um erro de conexão no passo 5 não quer dizer que a gravação falhou, porque ela pode ter chegado. Nesse caso o núcleo segue para as leituras. Se nem elas forem possíveis, o resultado é `Unconfirmed`, que leva junto a cópia. A interface então só lê e compara: ou mostra que o desenho chegou, ou volta à revisão. Gravar de novo pede outro sim.

O `WriteReport` traz a leitura de antes, a cópia para onde voltar, a leitura final e o `Outcome`, que diz o que mudou e o que o iPhone fez por conta própria. Quem decide é `compare::answer()`:

| `outcome` | Significado |
|---|---|
| `None` | As telas lidas são as de antes da gravação |
| `is_as_asked()` | As telas estão como pedido, salvo talvez o lugar de um widget entre os ícones |
| Os outros | Algo entre os dois casos, com a lista de diferenças |

O que falta continua no desenho, para a pessoa comparar e tentar de novo.

Quando ninguém viu o fim da gravação e o iPhone volta a ser lido, quem responde é `compare::arrived()`. Assim o que já chegou deixa de ser pedido, e o que o iPhone fez por conta própria não fica sem aviso (`crates/service/src/work.rs`). A diferença está no widget que continua no lugar de antes. Logo depois de gravar, foi o iPhone que o devolveu, e não adianta pedir de novo. Mais tarde, isso só vale se algo mais mostrar que a gravação chegou, como um ícone em outro lugar ou um app de volta da Biblioteca.

## Remoção de apps

A remoção segue a mesma ideia, com mais cuidado, porque os dados do app vão junto e não há volta. O código está em `crates/core/src/removal.rs`.

1. `RemovalPlan::new()` confere cada app escolhido. Um app do iOS ou que não está instalado é recusado. Um app protegido (`protect.rs`) só passa se também vier em `warned`, a lista dos que a pessoa incluiu por conta própria. A última pergunta, antes do sim, cita cada um deles pelo nome.
2. O sim volta com o `fingerprint` da lista e vale uma vez.
3. O núcleo guarda uma cópia das telas. Sem ela, nada é removido.
4. Os apps saem um por vez, cada um com o seu `ApprovedRemoval`. Uma recusa do iPhone vale só para aquele app. Qualquer outro erro interrompe a lista, porque não se sabe o que o iPhone está fazendo.
5. A pessoa pode parar. O pedido conta desde que a lista foi preparada: o app da vez termina e os outros ficam.
6. No fim, o núcleo lista os apps de novo e diz o destino (`Fate`) de cada um: removido, ainda lá, não tentado ou desconhecido. Um app cuja remoção pode ter chegado sem confirmação é desconhecido, nunca "ainda lá".

A cópia guarda as telas, não os apps nem os dados deles.

## O que o iPhone muda por conta própria

O iPhone não aplica as telas ao pé da letra. O núcleo conhece esses casos para não acusar falha onde não houve e para avisar a pessoa.

- **Apps que estavam só na Biblioteca de Apps voltam.** Toda gravação os põe no fim da última tela. `Snapshot::only_in_library()` diz antes quais são, e `came_back` diz depois quais voltaram. Apps do próprio iOS também podem voltar, sem que dê para saber quais.
- **Widgets mudam de lugar.** Se os ícones ficaram na ordem pedida, a tela entra em `adjusted`, que não é uma diferença.
- **Um widget pode voltar ao padrão** e esquecer o que a pessoa escolheu, como a cidade da previsão do tempo. `crates/device` devolve a escolha no campo onde o iPhone a procura, e desde então nenhuma gravação em um iPhone real a perdeu. Se ainda assim algum voltar ao padrão, ele entra em `reset`, para a pessoa escolher de novo.
- **Identificadores podem ser renovados.** No iPhone medido os dos widgets voltaram iguais, mas o núcleo não conta com isso. Um item é reconhecido primeiro pelo identificador e depois pelo que ele é (`signature()`). O que pode ser trocado entre si, como dois widgets iguais, é ligado pelo que a pessoa escolheu nele e pelo lugar em que cada um deve estar: o de antes ou, depois de uma gravação, o que foi pedido.
- **Uma pilha pode virar um widget.** É o que o iPhone faz quando sobra só um widget nela, e o identificador continua o mesmo. O desenho mantém o lugar, e a pilha entra em `missing` (ou em `gone`, em uma cópia), porque o resto dela saiu. Uma pilha que ainda tem dois ou mais é a mesma pilha, e o que ela perdeu também entra em `missing`.
- **Pastas não têm identificador que dure.** De uma leitura para outra, a pasta é reconhecida pelo conteúdo e, na falta dele, pelo nome.
- **Espaços vazios se fecham.** A leitura não mostra os buracos entre os ícones, então nem o desenho nem a cópia os guardam. O núcleo só percebe um buraco quando ele empurra um widget para baixo.

## Widgets

Um widget do mesmo app e do mesmo tamanho pode mostrar outra coisa. `crates/core/src/widget.rs` separa três perguntas: qual é a instância, de que tipo ela é e o que a pessoa escolheu nela. A escolha não sai do núcleo: a interface só recebe se ela continua a mesma.

- **Achar o widget novo.** O Claude cria o widget dentro do próprio app, e quem o põe na tela é a pessoa. `mark_widgets` guarda a leitura de antes, `find_widgets` lê de novo e compara. Quem chegou é `new`, e quem mudou de conteúdo é `changed`. O desenho em andamento continua.
- **Dizer de que tipo é.** `crates/core/data/widgets.json` tem o identificador do app do Claude e duas listas, a dos widgets criados em conversa e a dos atalhos. As duas estão vazias, porque nenhuma amostra real foi vista, e até lá o widget aparece como "tipo não identificado". Nada disso é adivinhado.
- **Conferir depois de gravar.** `widget::check()` diz, para cada widget e para cada membro de uma pilha, se ele está no lugar, se mudou de lugar e se o que a pessoa escolheu continua. O que o iPhone não informa aparece como não confirmado, nunca como certo.
- **Recusar o que mudou.** Se um widget passou a mostrar outra coisa depois do sim, a gravação para com `write.iphoneChanged`.
- **Apelidos.** `nickname.rs` guarda o nome e resumos que reconhecem o widget. Quando dois servem, o Griddo pergunta em vez de escolher.

### Pilhas e cópias, em teste

`crates/core/src/stack.rs` empilha, reordena, separa e duplica widgets. É a única parte que cria valores em vez de só mover os que vieram do iPhone, por isso fica à parte: cada mudança é de uma lista curta, tem um plano e um sim próprios, passa por uma segunda conferência e pela mesma cópia de antes. Ela não entra no desenho das telas nem é misturada a ele. Só o iPhone que diz `takes_widget_changes()` a aceita, e hoje é só o simulado.

## Fotos

`crates/media` trabalha só quando a pessoa pede.

1. **Analisar.** A lista vem do iPhone, e cada arquivo é reconhecido pelo conteúdo, não pelo nome. São lidos poucos pedaços de cada um: tipo, data, duração, miniatura e o que liga as partes de uma Live Photo ou de uma edição.
2. **Comparar.** Só arquivos do mesmo tamanho são lidos inteiros, e são idênticos quando o SHA-256 é o mesmo. Fotos parecidas não contam.
3. **Exportar.** Cada original vai para um arquivo provisório na pasta escolhida, em `ano/ano-mês`, ou em uma à parte quando não há data. Depois de gravado, ele é lido do disco e comparado, e o iPhone é consultado outra vez para saber se o original mudou. Só então ganha o nome. Um nome ocupado recebe um número, e as partes que andam juntas recebem o mesmo. Nada é escrito por cima.

Parar, o cabo que sai e o disco cheio deixam o que já foi conferido e apagam só o arquivo provisório. A lista opcional na pasta evita copiar de novo, mas não é aceita às cegas: a cópia é lida outra vez.

## Saúde

`crates/core/src/health.rs` compara duas medições do iPhone. Ela fala do aparelho, e nada vem do app Saúde do iOS. Bateria e espaço vêm primeiro, e os dados dos apps chegam aos poucos, em grupos. O que falhou ou não foi informado fica assim, nunca vira zero. Uma medição interrompida não entra no histórico, para não parecer que um app encolheu.

Sem a escolha da pessoa, as medições somem ao fechar o programa. Com o histórico ligado, há um arquivo por iPhone, só com o espaço de cada data e a última medição completa.

## Restaurar uma cópia

Restaurar não é um caminho à parte. `carry::carry_over()` refaz o layout da cópia com os itens que o iPhone tem hoje: o que já saiu fica de fora (`gone`), e o que é novo (`added`) vai para o fim, a não ser um widget, que fica na tela onde está. O resultado vira um passo do desenho e segue a mesma revisão e a mesma gravação.

Uma cópia pode ser igual às telas de agora, menos por um espaço vazio que a pessoa deixou no iPhone. Como ela pediu aquelas telas, fechar o espaço conta como mudança (`Draft::ask_for`), e a cópia pode ser gravada. Em uma mudança comum isso não conta, para o Griddo não propor uma gravação que ninguém pediu.

O formato e o lugar dos arquivos estão em [DATA_DICTIONARY.md](DATA_DICTIONARY.md).

## Sugestões

Uma sugestão entra no desenho como um passo, que dá para desfazer. Quem decide gravar é sempre a pessoa.

**Por regras** (`crates/core/src/organize.rs`), sem internet. O que a pessoa abre todo dia fica à vista, e o resto vai para pastas por assunto. Os assuntos vêm de `crates/core/data/topics.json`. O `Style` escolhe entre rotina, assunto e poucas telas. Os widgets ficam na tela em que estão, e os ícones ocupam os lugares de ícones dela, em volta deles. Com menos ícones antes dele, um widget pode subir. Quando sobram menos telas, os widgets das que saíram vão para a última, ou para uma nova se não couberem. Por isso repetir a organização não muda mais nada.

**Por IA** (`crates/ai/src/organize.rs`), com a chave da pessoa. Cada item recebe um número, e a IA responde com números: a barra, as telas em ordem e um resumo do que fez. Ela não recebe ferramentas nem fala com o iPhone, e nada do que vai identifica o aparelho.

A resposta da IA não vira layout direto. Ela passa por duas etapas:

1. O leitor da resposta ignora números que não existem e repetições.
2. `repair::repair()` completa o layout. Um widget esquecido volta para a tela em que está, e o resto do que foi esquecido vai para o fim. O que não cabe vai para a próxima tela com lugar, e widgets saem de pastas e da barra. No fim ele confere se todos os itens estão lá uma única vez e se tudo cabe. Se não couber, devolve erro em vez de um layout incompleto.

Por isso a pior resposta possível dá um desenho ruim, não um item perdido. Até uma resposta vazia devolve todos os itens. A interface diz o que a IA esqueceu. O mesmo `repair()` cuida das regras simples e das cópias. "Abrir espaço" usa a mesma função com o que a pessoa moveu: isso fica onde ela pôs, os widgets da tela também, e os últimos ícones seguem para a próxima tela com lugar.

O que é enviado, os provedores e as chaves estão em [INTEGRATIONS.md](INTEGRATIONS.md) e em [SECURITY.md](SECURITY.md).

## Contatos

`crates/contacts` aplica aos contatos a mesma ideia das telas: o que não se conhece é preservado, e nada muda sem o sim da pessoa. O que falta está em [ROADMAP.md](ROADMAP.md#contatos).

- **O cartão é guardado como veio.** `Card` guarda as linhas do vCard. Um conserto troca só as linhas dele, e o resto, como a foto e os campos que só a Apple conhece, volta igual, byte por byte. Montar o cartão de novo a partir dos campos mudaria linhas em que ninguém mexeu.
- **Sugerir não muda nada.** `suggestions()` devolve o antes, o depois e o motivo. `Card::accept()` aplica uma sugestão e a recusa se o cartão já não for o que ela descreve. O que é palpite vem marcado (`is_guess`).
- **Telefones do Brasil têm regras próprias** (`phone.rs`, com os números em `data/brazil.json`): o país, o nono dígito e o DDD que faltam. Serviços como 190, 0800 e 4004 ficam como estão, e o que não está claro, como um ramal, também. Para os outros países, quem diz se um número é válido é a biblioteca `rlibphonenumber`.
- **A empresa escrita no nome** (`company.rs`, com as palavras em `data/companies.json`) é achada por uma palavra que só empresa tem, por um traço ou parênteses, ou por outro contato que já é dela. A sugestão diz qual foi a pista (`Clue`). Um nome que só a pessoa, ou a IA, reconheceria não vira sugestão.
- **Editar é por campos** (`fields.rs`). `Fields` é o contato inteiro em forma de formulário, e cada telefone ou endereço lembra a linha de onde veio (`line`). `Card::with_fields()` troca, tira e acrescenta só as linhas do que mudou, com o rótulo e o que mais depende delas. No fim ele lê o resultado de volta: se o cartão não diz exatamente o que foi pedido, ou se algo a mais mudou, devolve erro.
- **Repetidos são só apontados.** `repeated()` junta quem tem em comum um telefone, um e-mail ou o nome, e diz qual deles. Nada é unido nem apagado.
- **`Diagnosis` são só números.** É o que se pode mostrar ou contar a alguém sem expor ninguém.

### Gravar um contato

O caminho repete o das telas. O trait `ContactAccount` (`account.rs`) é o contrato com uma conta: ler, ler alguns e gravar um cartão. Não há pedido para criar nem para apagar. `crates/contacts-icloud` o implementa, e como é a conversa está em [INTEGRATIONS.md](INTEGRATIONS.md#contatos-do-icloud).

1. **Plano.** `ChangePlan::new()` aplica em cópias dos cartões as sugestões aceitas ou o que a pessoa preencheu (`Wanted`). Ele recusa uma lista, um cartão sem identidade (`UID`), que não teria como voltar, e qualquer linha que mude além das pedidas.
2. **Revisão.** Cada `Change` diz o antes e o depois. `approve()` exige o `fingerprint` do plano que a pessoa viu e devolve `ApprovedChanges`, a única coisa que `write()` aceita.
3. **Conferência e cópia.** `write()` lê os cartões de novo e deixa de fora os que mudaram ou sumiram. Os outros vão para um arquivo (`copies.rs`, com o formato em [DATA_DICTIONARY.md](DATA_DICTIONARY.md#cópia-dos-contatos)). Sem a cópia, nada é gravado.
4. **Gravação.** Um cartão por vez, uma vez só, e só por cima da versão que a pessoa viu. Uma recusa que fala de um cartão não para os outros. Qualquer outro problema para tudo.
5. **Leitura.** Os cartões são lidos de novo, com a paciência de `Patience`, porque a conta pode demorar a mostrar. Quem decide o resultado é o que a conta mostra, não o que ela respondeu.

| Resultado (`Fate`) | O que quer dizer |
|---|---|
| `Changed` | A conta mostra o que foi aprovado |
| `Adjusted` | Gravou, e a conta guardou algo diferente, que vem junto |
| `Unchanged` | A conta recusou, e o cartão está como antes |
| `Overtaken` | O cartão mudou em outro lugar, e o Griddo não gravou por cima |
| `Gone` | O cartão não está mais na conta |
| `NotTried` | O trabalho parou antes da vez dele |
| `Unknown` | Não dá para saber. O Griddo não tenta de novo |

- **Comparar é pelo que o cartão diz.** Uma conta pode escrever o cartão de outro jeito: outra ordem, outras dobras, outra data. `compare.rs` ignora isso e aponta o que uma pessoa notaria, como uma foto que sumiu.
- **Desfazer é outro plano.** `ChangePlan::restore()` parte de uma cópia e segue o mesmo caminho, com revisão e com uma cópia nova. Um contato apagado não é criado de novo: o plano diz quantos são.

### A conta aberta

`crates/service/src/agenda.rs` guarda a conta aberta e as escolhas da pessoa, só na memória. `contacts.rs` responde aos pedidos.

- **A escolha sobrevive a uma leitura nova.** O que a pessoa marcou ou desmarcou continua valendo onde a sugestão ainda existe. O que ela editou só continua enquanto o contato na conta diz o mesmo. Se ele mudou, a edição cai e a resposta diz de quem era (`lostEdits`).
- **A edição toma o lugar das sugestões** daquele contato, porque já parte delas.
- **Qualquer mudança nas escolhas derruba o plano** que esperava o sim.
- **Uma tranca só dela.** Mexer nos contatos não espera o iPhone. A janela não fecha no meio de uma gravação de contatos, como nas do iPhone.
- **A IA passa por duas portas.** O serviço monta a pergunta com nome, sobrenome e cargo de quem não tem empresa. `crates/ai` recusa um modelo que se sabe que guarda o que recebe, ao escolhê-lo e de novo ao enviar. Da resposta só vale um pedaço do nome que existe, letra por letra, e ele vira um palpite desmarcado.

## Serviço

`crates/service` responde a tudo o que a interface pede. Os pedidos são o enum `Request`, e cada variante chama um método de `Service`. A resposta é o valor pedido ou um `Failure { code, detail }`: o `code` escolhe o texto que a pessoa lê, e o `detail` é técnico e não vai para o log, porque pode citar apps e pastas. A lista está em [API.md](API.md).

- **Uma tranca sobre o iPhone aberto.** `Work` guarda a conexão, a leitura, o desenho, a proposta e a lista de remoção, atrás de um `Mutex`. Uma gravação e uma remoção nunca correm juntas. Ícones, bateria e retrato usam só a conexão, sem essa tranca. A IA e a medição de dados soltam a tranca enquanto esperam, porque podem demorar.
- **O desenho sobrevive ao cabo.** Quando o mesmo iPhone volta, `connect` traz o desenho para a leitura nova. Se as telas não mudaram, até os passos de desfazer ficam. O desenho mora na memória: ele se perde ao fechar o programa ou abrir outro iPhone.
- **`Steady` refaz a conexão.** Uma conexão acaba de vez quando o cabo sai. `Steady` abre outra e repete uma vez o que só lê. Gravação e remoção passam direto, sem repetição. Quando os ajustes do cabo mudam, o próximo pedido ao iPhone aberto já sai por uma conexão nova.
- **Um só `DeviceGateway`.** O gateway real impede que duas mudanças aconteçam ao mesmo tempo, mas só conhece as próprias sessões. Por isso há um por programa, e trocá-lo nos ajustes do cabo espera a mudança em curso terminar.
- **Os prints chegam por comparação de listas.** `Work` guarda os nomes que já estavam nas Fotos quando a interface começou a procurar, e só o que não está ali pode ser lido. O relógio do iPhone e o do computador não batem, então a hora não serve. A interface pergunta de tempos em tempos (`state/arriving.ts`), porque o iPhone não avisa.
- **Um trabalho longo por vez.** As fotos e a saúde têm um `Job` cada. Ele não segura a tranca do iPhone aberto, então o desenho continua livre. Um segundo pedido igual recebe `service.busy`, e o trabalho para se outro iPhone for aberto.
- **Eventos** (`Event`) contam o andamento de uma gravação ou remoção. Quem se atrasa perde os mais antigos, sem prejuízo: o resultado vem na resposta do pedido.

## Interface

A interface está em `apps/desktop/src`, em React e TypeScript.

- **Estado.** Um estado em zustand (`state/store.ts`), com os ícones em outro à parte (`state/icons.ts`). As funções de `state/` fazem os pedidos e mudam o estado, e os componentes leem dele com `useApp`. As mudanças do desenho vão em fila, na ordem em que a pessoa as fez.
- **Duas pontes.** `service/bridge.ts` define como se fala com o serviço. `service/tauri.ts` fala com a janela e `service/browser.ts` fala com o `dev-server`. O resto da interface não sabe qual está em uso.
- **Contatos à parte.** As telas ficam em `contacts/`, o estado em `state/contacts.ts` e a edição em `state/contact-fields.ts`, que compara os campos para mostrar o que muda. Quem decide se dá para gravar é o Rust.
- **Fotos e Saúde à parte.** As duas abrem logo depois de conectar, sem passar pela limpeza, e trocar de seção não mexe no desenho. As telas ficam em `steps/`, o estado em `state/photos.ts`, `state/health.ts` e `state/widgets.ts`, e os modelos de pedido ao Claude em `widgets/models.ts`.
- **Nenhum cálculo de layout em TypeScript.** O Rust devolve o layout e a célula de cada item, e o CSS desenha. A interface traduz a posição do ponteiro em um `Place` (`board/aim.ts`) e, para pôr uma tela em ordem de uso, diz a ordem dos itens (`sortScreen`, em `state/draft.ts`). Onde cada um cabe é o Rust que decide. Com a regra escrita duas vezes, o que se vê e o que se grava poderiam divergir.
- **Tipos gerados.** `src/bindings` sai dos tipos do Rust, pela biblioteca `ts-rs`. Ninguém edita essa pasta: `scripts/check-bindings.sh` a refaz e falha se ela estava velha.
- **Textos.** `i18n/pt-BR.json` e `i18n/en-US.json` têm as mesmas chaves. Um `code` de falha vira a chave `fail.<code>`. Os testes conferem se todo código do Rust tem texto e se todo texto é usado.
- **Estilos.** CSS comum em `styles/`: `tokens.css` tem cores, medidas e movimento, `app.css` tem a aparência das peças, `griddo.css` tem o que só o programa precisa e `font.css` tem a letra. Claro e escuro saem do mesmo token, com `light-dark()`.
- **Teclado.** Quando o código muda o foco de lugar, usa `giveFocus` (`parts/keyboard.ts`). Depois de um clique, o WebKit do Linux e do macOS só mostra onde está o foco se alguém pedir.
- **Clique duplo.** O segundo clique só vale na mesma coisa que recebeu o primeiro (`frame/clicks.ts`), porque entre um e outro a tela pode ter mudado debaixo do ponteiro.

As cores têm significado:

- **Laranja (`--cable`) é só do cabo**: a marca, a conexão e os botões que levam ao iPhone.
- **Botão vermelho é só do que não tem volta**, como remover um app. Fora dos botões, o vermelho (`--danger`) também marca falhas e o que não cabe.
- **Planejar é neutro**, porque mexer no desenho não muda nada no iPhone.

## Janela

`apps/desktop/src-tauri` abre a janela e leva os pedidos da página ao serviço. Não há regras ali.

- **Sete comandos.** `call` leva um `Request`. Os outros abrem a pasta das cópias das telas, a das cópias dos contatos, o site de chaves de um provedor, a página da Apple em que se cria a senha de app, a página do Claude e a janela do sistema em que a pessoa escolhe a pasta da exportação. Neles, a página não manda caminho nem endereço, para que ela não possa abrir outra coisa. O que não está em `build.rs` e em `capabilities/main.json` é recusado.
- **Dois eventos.** `service-event` leva os eventos do serviço e `close-refused` diz que a janela ficou aberta.
- **Não fecha durante uma mudança**, para nada ficar no meio do caminho. Se o sistema encerrar o programa mesmo assim, ele espera a gravação, o app ou o contato da vez terminar.
- **Um só programa aberto por vez.** Abrir de novo traz para a frente a janela que já existe. Dois programas abertos usariam os mesmos arquivos.
- **Página fechada em si.** A política de conteúdo (CSP) só deixa a página falar com a janela. Quem fala com a IA é o Rust.
- **Sem as teclas nem o menu de um navegador.** "Recarregar" começaria a página de novo, e a pessoa perderia o lugar em que estava. As teclas são desligadas no Windows, o único sistema em que a janela as traz. O menu do botão direito só abre onde há texto para copiar ou colar.
- **Log pequeno.** Dois arquivos de até 1 MB. As outras bibliotecas só escrevem avisos e erros, porque a `idevice` põe chaves de pareamento nos registros de `debug`.

## Servidor de desenvolvimento

`crates/dev-server` oferece `Request` por HTTP e `Event` em `/api/{desk}/`. Cada nome em `{desk}` é um computador à parte, com iPhones, contatos, desenho e ajustes próprios, para os testes rodarem ao mesmo tempo. Ele só conhece iPhones e contatos inventados, esquece tudo ao parar e só responde quando o `Host` é `localhost` ou um endereço numérico. Como usar está em [DEPLOYMENT.md](DEPLOYMENT.md).

## Decisões de projeto

| Decisão | Motivo | Custo |
|---|---|---|
| Rust com Tauri 2 | O mesmo código nos três sistemas, com o cabo e as regras em uma só linguagem | A página roda no motor de cada sistema, que não é o mesmo |
| Núcleo sem cabo, janela ou rede | As regras são testadas sem aparelho | Tudo o que vem de fora passa por um trait |
| Só o núcleo cria `ApprovedWrite` e `ApprovedRemoval` | O compilador impede gravar sem conferência | Quem implementa o contrato precisa de `test-support` nos testes |
| Aprovação por `fingerprint` | O sim vale para o que a pessoa viu, não para o que houver na hora | Qualquer mudança pede outra revisão |
| Ler e comparar depois de gravar | O iPhone ignora pedidos em silêncio | A gravação demora mais para terminar |
| Um enum de pedidos no serviço | Janela e navegador usam o mesmo caminho, e os tipos da interface saem dele | Todo pedido novo passa pelo `Request` |
| Uma tranca por iPhone aberto | Duas mudanças nunca se cruzam | Mexer no desenho espera uma gravação terminar |
| Pilhas e cópias de widgets fora do desenho | O que não foi provado em um iPhone não atrapalha o que já foi | Um caminho a mais no núcleo |
| Exportar por arquivo provisório, lido de volta | Uma cópia só conta quando é igual à que está no iPhone | Cada arquivo é lido duas vezes |
| iPhone simulado dentro do produto | Demonstração, testes e desenvolvimento sem aparelho | O simulador precisa acompanhar o que se aprende no aparelho real |
| Cópias em XML, sem apagar nenhuma | O arquivo pode ser lido fora do Griddo, e nenhuma cópia antiga se perde | A pasta só cresce |
| Sem cálculo de layout em TypeScript | O que se vê é o que se grava | Cada passo do arrasto pergunta ao Rust |
| Tipos do TypeScript gerados do Rust | Uma mudança incompatível aparece ao compilar a interface | É preciso refazer `src/bindings` |
| CSS comum, com tokens | Nenhuma biblioteca de estilos para manter | Os nomes das classes valem para a interface inteira |
| Contatos fora das etapas do cabo | Eles vão pela conta do iCloud, sem iPhone no computador, e o laranja continua só do cabo | Dois caminhos parecidos para aprender |
| Só `contacts` cria `ApprovedCard` | O compilador impede que a conversa com a conta grave o que não foi aprovado | Quem implementa o contrato precisa de `test-support` nos testes |
| Gravar só por cima da versão vista (`If-Match`) | O que a pessoa mudou no iPhone nesse meio tempo não se perde | Um contato que mudou pede outra revisão |
| Um leitor de vCard próprio, que guarda as linhas | As bibliotecas montam o cartão de novo e mudam linhas em que ninguém mexeu | O formato é cuidado aqui |
| `idevice` com versão exata, presa em `crates/device` | A API dela ainda muda | Atualizar é um trabalho manual |
