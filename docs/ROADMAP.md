# Planejamento

O estado de cada parte em 31 de dezembro de 2026, o que falta para deixar de ser uma versão de teste e o que pode vir depois. O que já mudou está em [CHANGELOG.md](CHANGELOG.md).

## Estado por parte

| Parte | Estado | O que falta |
|---|---|---|
| Regras das telas, da limpeza e das cópias (`crates/core`) | Pronta | |
| iPhone no cabo (`crates/device`) | Lê, grava e restaura em um iPhone com iOS 27.3, no Windows 11 | Provar em um iPhone a remoção de apps e o primeiro "Confiar neste computador?" |
| iPhone simulado (`crates/simulator`) | Pronta | |
| IA (`crates/ai`) | Cinco provedores e qualquer outro que fale o mesmo protocolo, testados contra servidores que os imitam. Com o ChatGPT (OpenAI), uma pessoa leu prints e recebeu uma sugestão de telas | Uma conversa de verdade com os outros provedores |
| Serviço (`crates/service`) | Pronta | |
| Widgets do Claude (`crates/core`) | Texto do pedido, achar o widget novo, apelidos e conferência depois de gravar, com o iPhone simulado | Ver um widget do Claude em um iPhone real: até lá, o tipo dele aparece como não identificado |
| Pilhas e cópias de widgets (`crates/core/src/stack.rs`) | Só no iPhone simulado, e fechadas nos outros | Medir em um iPhone de testes o que acontece com o que foi escolhido em cada widget |
| Fotos (`crates/media`) | Análise, filtros, idênticos, prévias e exportação conferida, com fotos inventadas | Um iPhone real, com HEIC, Live Photos e vídeos grandes |
| Saúde (`crates/core/src/health.rs`) | Painel, histórico opcional e o que mais cresceu, com o iPhone simulado | Comparar com os Ajustes de um iPhone real e decidir se ciclos, temperatura e capacidade podem aparecer |
| Interface (`apps/desktop/src`) | As seis etapas, os widgets, as fotos, a saúde, os contatos, as cópias, os ajustes e a ajuda, em dois idiomas | Uso por uma pessoa com um leitor de tela |
| Janela (`apps/desktop/src-tauri`) | Passa nos testes nos três sistemas. No Windows, no macOS e no Linux, um roteiro automático percorreu o caminho inteiro, com o iPhone simulado. Uma pessoa a instalou e usou no Windows 11, com um iPhone real | Uso por uma pessoa no Linux e no macOS |
| Contatos (`crates/contacts`, `crates/contacts-icloud`) | Leitura, sugestões, edição de todos os campos, IA opcional e gravação com cópia, revisão e volta, do núcleo às telas, com uma conta simulada e um servidor que imita o iCloud. Em uma conta de verdade, uma pessoa leu tudo e, pelo terminal, gravou e desfez um contato inventado com um de cada campo | Em uma conta de verdade: usar as telas, gravar muitos contatos seguidos e um que mudou no meio. O resto está em [Contatos](#contatos) |
| Instaladores | Montados no GitHub para Windows, Linux e macOS (Intel e Apple). O programa instalado abre em cada um, sem iPhone | Assinatura |

## Antes de deixar de ser uma versão de teste

1. Conversar com cada provedor de IA usando uma chave de verdade. Com o ChatGPT já foi feito.
2. Remover um app em um iPhone de testes, com apps que ninguém usa.
3. Fazer o primeiro "Confiar neste computador?" pelo próprio Griddo, em um iPhone que ainda não confia no computador.
4. Usar o programa instalado no Linux e no macOS, com um iPhone. No Windows já foi feito.
5. Gravar pela janela em uma conta do iCloud de testes: todos os campos de um contato, muitos contatos seguidos e um que mudou no meio.
6. Assinar os instaladores, ou decidir que ficam sem assinatura. Sem ela, o Windows e o macOS avisam que a origem é desconhecida.

## Widgets, Fotos e Saúde: o que falta conferir

Nada disto foi feito em um iPhone real. O roteiro pede um iPhone de testes com backup completo. As leituras vêm primeiro, e cada gravação precisa do sim de quem é dono dele.

| Módulo | O que fazer | O que anotar |
|---|---|---|
| Widgets do Claude | Criar dois widgets do mesmo tamanho com conteúdos diferentes, achar cada um pelo Griddo, mover e gravar | O identificador do tipo de widget, para `crates/core/data/widgets.json`, se a escolha vem na leitura e se o conteúdo continua depois de gravar e depois de reiniciar o iPhone |
| Pilhas | Com o iPhone de testes: empilhar, reordenar e separar dois widgets, primeiro com o dedo e depois por um teste próprio | Como o iPhone descreve cada passo, se a escolha de cada widget continua e o que acontece com mais de dez |
| Fotos | Analisar e exportar HEIC, JPEG, Live Photo, foto editada, vídeo de mais de 4 GB e foto que só está no iCloud. Tirar o cabo no meio | Se as partes são reconhecidas, a velocidade, o que o iPhone mostra de um item que só está no iCloud e se nada mudou nas Fotos |
| Saúde | Comparar bateria, espaço e tamanho dos apps com os Ajustes. Rodar `tells_about_its_battery` e comparar ciclos e capacidade | O modelo, a versão do iOS e a diferença de unidade ou de sentido em cada valor |

O teste da bateria só lê, e quem o roda é a pessoa:

```sh
cargo test -p griddo-device --test real_iphone -- --ignored --nocapture tells_about_its_battery
```

## Contatos

Arrumar os contatos da pessoa com a mesma ideia das telas: o Griddo sugere, a pessoa confere e só então algo muda. O caminho escolhido é a conta do iCloud, que leva a mudança ao iPhone sozinha. A ordem é esta:

1. **Conectar, contar e ler**, com uma conta de verdade, sem mostrar nomes. Já foi feito, com o teste de [DEPLOYMENT.md](DEPLOYMENT.md#testar-a-conexão-com-os-contatos).
2. **Gravar com segurança**: cópia antes, revisão, uma mudança por vez e leitura depois, como nas telas. Está pronto, contra um servidor que imita o iCloud.
3. **Gravar em uma conta de verdade**: mudar um contato inventado, com foto e em uma lista, desfazer e conferir no iPhone. Já foi feito, com o [teste de gravação](DEPLOYMENT.md#testar-a-gravação).
4. **Editar um contato inteiro**, no núcleo. Está pronto, contra o mesmo servidor. O `write-test` preenche um de cada campo, e uma pessoa já o rodou em uma conta de verdade, com a volta no fim.
5. **Telas na interface**, em português e em inglês. Estão prontas, com uma conta simulada.
6. **IA opcional**, só quando a pessoa pede, com nome, sobrenome e cargo, para achar empresas nos nomes. Está pronta, e falta usá-la com um provedor de verdade.
7. **Outras contas**, como a do Google.

O que pode vir depois disso, sem decisão ainda: não sugerir de novo o que a pessoa recusou, juntar repetidos campo a campo, listas por empresa e endereço pelo CEP.

## Depois

- **Ajustar uma sugestão com um clique**, como "menos pastas" ou "trabalho na primeira tela".
- **Ler os prints no próprio computador**, sem IA e sem internet.
- **Comparar um print depois de gravar.** Hoje o programa mostra a primeira tela como o iPhone a desenha.
- **Trazer de volta a escolha de um widget**, como a cidade da previsão do tempo, a partir de uma cópia.
- **Pilhas e cópias de widgets em um iPhone real.** O caminho está pronto e fechado: `takes_widget_changes()` só responde sim no simulador, até o roteiro acima ser feito.
- **Mostrar fotos parecidas**, além das idênticas.
- **Escolher a pasta das cópias.**
- **Esquecer as chaves de IA de endereços antigos** em um só lugar. Hoje elas saem pelo cofre de senhas do sistema.
- **Barra de título própria**, com o desenho do programa.

## Limites conhecidos

- O iPhone não diz ao computador quando um app foi usado, e não mostra os espaços vazios entre os ícones.
- Só os prints em PNG chegam pelo cabo. Se o iPhone estiver ajustado para guardar a captura de tela em HDR, ela pode sair em outro formato, que nem o Griddo nem a IA leem. Isso ainda não foi visto em um iPhone.
- Ao gravar, o iPhone põe no fim da última tela os apps que estavam só na Biblioteca de Apps. O programa avisa antes quais são, menos os do próprio iOS, que o computador não tem como saber.
- Um widget pode voltar ao padrão ao gravar, sem a cidade ou a lista que a pessoa escolheu nele. O programa devolve a escolha junto com as telas, e desde então isso não foi mais visto em um iPhone real. Mesmo assim ele avisa antes e mostra depois se algum voltou.
- A biblioteca que fala com o iPhone traz uma falha conhecida, ainda sem correção, e uma dependência sem manutenção. As duas estão explicadas em [SECURITY.md](SECURITY.md#o-que-protege-o-programa).
