# Planejamento

O estado de cada parte em 25 de dezembro de 2026, o que falta para deixar de ser uma versão de teste e o que pode vir depois. O que já mudou está em [CHANGELOG.md](CHANGELOG.md).

## Estado por parte

| Parte | Estado | O que falta |
|---|---|---|
| Regras das telas, da limpeza e das cópias (`crates/core`) | Pronta | |
| iPhone no cabo (`crates/device`) | Lê, grava e restaura em um iPhone com iOS 27.3, no Windows 11 | Provar em um iPhone a remoção de apps e o primeiro "Confiar neste computador?" |
| iPhone simulado (`crates/simulator`) | Pronta | |
| IA (`crates/ai`) | Cinco provedores e qualquer outro que fale o mesmo protocolo, testados contra servidores que os imitam. Com o ChatGPT (OpenAI), uma pessoa leu prints e recebeu uma sugestão de telas | Uma conversa de verdade com os outros provedores |
| Serviço (`crates/service`) | Pronta | |
| Interface (`apps/desktop/src`) | As seis etapas, as cópias, os ajustes e a ajuda, em dois idiomas | Uso por uma pessoa com um leitor de tela |
| Janela (`apps/desktop/src-tauri`) | Passa nos testes nos três sistemas. No Windows, no macOS e no Linux, um roteiro automático percorreu o caminho inteiro, com o iPhone simulado. Uma pessoa a instalou e usou no Windows 11, com um iPhone real | Uso por uma pessoa no Linux e no macOS |
| Contatos (`crates/contacts`, `crates/contacts-icloud`) | Leitura, consertos e gravação com cópia, revisão e volta, provados com cartões inventados e um servidor que imita o iCloud. Conectar, contar, ler, gravar e desfazer também funcionou com uma conta de verdade, em um contato inventado. O programa instalado ainda não os usa | Gravar muitos contatos seguidos e as telas. A ordem está em [Contatos](#contatos) |
| Instaladores | Montados no GitHub para Windows, Linux e macOS (Intel e Apple). O programa instalado abre em cada um, sem iPhone | Assinatura |

## Antes de deixar de ser uma versão de teste

1. Conversar com cada provedor de IA usando uma chave de verdade. Com o ChatGPT já foi feito.
2. Remover um app em um iPhone de testes, com apps que ninguém usa.
3. Fazer o primeiro "Confiar neste computador?" pelo próprio Griddo, em um iPhone que ainda não confia no computador.
4. Usar o programa instalado no Linux e no macOS, com um iPhone. No Windows já foi feito.
5. Assinar os instaladores, ou decidir que ficam sem assinatura. Sem ela, o Windows e o macOS avisam que a origem é desconhecida.

## Contatos

Arrumar os contatos da pessoa com a mesma ideia das telas: o Griddo sugere, a pessoa confere e só então algo muda. O caminho escolhido é a conta do iCloud, que leva a mudança ao iPhone sozinha. A ordem é esta:

1. **Conectar, contar e ler**, com uma conta de verdade, sem mostrar nomes. Já foi feito, com o teste de [DEPLOYMENT.md](DEPLOYMENT.md#testar-a-conexão-com-os-contatos).
2. **Gravar com segurança**: cópia antes, revisão, uma mudança por vez e leitura depois, como nas telas. Está pronto, contra um servidor que imita o iCloud.
3. **Gravar em uma conta de verdade**: mudar um contato inventado, com foto e em uma lista, desfazer e conferir no iPhone. Já foi feito, com o [teste de gravação](DEPLOYMENT.md#testar-a-gravação).
4. **Telas na interface**, em português e em inglês.
5. **IA opcional**, desligada no começo, só com nome, empresa e cargo.
6. **Outras contas**, como a do Google.

## Depois

- **Ajustar uma sugestão com um clique**, como "menos pastas" ou "trabalho na primeira tela".
- **Ler os prints no próprio computador**, sem IA e sem internet.
- **Comparar um print depois de gravar.** Hoje o programa mostra a primeira tela como o iPhone a desenha.
- **Trazer de volta a escolha de um widget**, como a cidade da previsão do tempo, a partir de uma cópia.
- **Criar widgets ao gravar.** O iPhone aceita, e isso já foi visto com um widget e com uma pilha. Falta o caminho no núcleo, que hoje recusa um item que não estava nas telas, e na interface.
- **Escolher a pasta das cópias.**
- **Esquecer as chaves de IA de endereços antigos** em um só lugar. Hoje elas saem pelo cofre de senhas do sistema.
- **Barra de título própria**, com o desenho do programa.

## Limites conhecidos

- O iPhone não diz ao computador quando um app foi usado, e não mostra os espaços vazios entre os ícones.
- Só os prints em PNG chegam pelo cabo. Se o iPhone estiver ajustado para guardar a captura de tela em HDR, ela pode sair em outro formato, que nem o Griddo nem a IA leem. Isso ainda não foi visto em um iPhone.
- Ao gravar, o iPhone põe no fim da última tela os apps que estavam só na Biblioteca de Apps. O programa avisa antes quais são, menos os do próprio iOS, que o computador não tem como saber.
- Um widget pode voltar ao padrão ao gravar, sem a cidade ou a lista que a pessoa escolheu nele. O programa devolve a escolha junto com as telas, e desde então isso não foi mais visto em um iPhone real. Mesmo assim ele avisa antes e mostra depois se algum voltou.
- A biblioteca que fala com o iPhone traz uma falha conhecida, ainda sem correção, e uma dependência sem manutenção. As duas estão explicadas em [SECURITY.md](SECURITY.md#o-que-protege-o-programa).
