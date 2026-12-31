# griddo-device

Conversa com o iPhone pelo cabo USB. É o único crate do Griddo que sabe alcançar um aparelho real: implementa o contrato de `griddo_core::device` sobre a biblioteca [`idevice`](https://github.com/jkcoxson/idevice) (licença MIT) e só transporta dados. As regras sobre o que pode ser gravado ou removido ficam no núcleo, que entrega a este crate uma `ApprovedWrite` ou uma `ApprovedRemoval`.

```rust
use griddo_core::device::DeviceGateway;
use griddo_device::{UsbConfig, UsbGateway};

let gateway = UsbGateway::new(UsbConfig::default());
for device in gateway.devices().await? {
    println!("{:?}", device.readiness);
}
```

## O que o computador precisa ter

| Sistema | Serviço que fala com o iPhone |
|---|---|
| Windows | App Dispositivos Apple, da Microsoft Store, aberto ao menos uma vez |
| Linux | `usbmuxd` |
| macOS | Nada, já vem com o sistema |

Sem o serviço, `devices()` devolve `DeviceError::ServiceUnavailable`. No Windows isso demora 2 segundos, que é quanto o sistema insiste antes de dizer que ninguém responde. Em muitas distribuições Linux o `usbmuxd` só é iniciado quando um iPhone é conectado, então lá esse erro também pode querer dizer que falta plugar o cabo.

`UsbConfig` guarda o endereço do serviço, o nome com que o Griddo se apresenta ao iPhone e os limites de tempo. Sem endereço na configuração, vale a variável `USBMUXD_SOCKET_ADDRESS` e, na falta dela, o endereço comum do sistema.

## Como ele se comporta

- **Procurar não incomoda.** `devices()` não faz o iPhone perguntar nada. Quem mostra "Confiar neste computador?" é `connect()`, que devolve `NeedsTrust` até a pessoa responder. Cada chamada cria chaves novas, por isso repita só depois de uma ação dela.
- **Um registro por iPhone.** O mesmo aparelho aparece no serviço pelo cabo e pelo Wi-Fi. Vale o cabo.
- **Toda conexão confere quem respondeu.** O caminho até o iPhone é um número dado pelo serviço USB, que recomeça do 1 quando o serviço reinicia e pode levar a outro aparelho. Por isso o crate pergunta o identificador ao próprio iPhone. Se não for o escolhido, devolve `Disconnected` sem ler, gravar nem remover nada.
- **Só guarda chaves que funcionam.** O registro de confiança é o mesmo que o app da Apple usa. As chaves novas só tomam o lugar dele depois de abrirem uma conversa com o iPhone. Um registro que não pode ser lido vale como falta de confiança.
- **Toda espera tem limite.** A biblioteca não tem limites de tempo, este crate põe um em cada pedido.
- **Uma conexão por serviço.** Ela fica aberta entre pedidos, que esperam a vez. Se o iPhone a fechou, a leitura é refeita uma vez em outra.
- **Gravação e remoção nunca se repetem sozinhas.** Se a conexão cair no meio, o erro sobe, menos quando a gravação já saiu: aí a falta de resposta não é erro, e `write_icon_state` devolve `Ok`. Nos dois casos quem decide é o núcleo, depois de ler de novo. As duas também nunca acontecem ao mesmo tempo, nem em sessões diferentes do mesmo `UsbGateway`.
- **Tela bloqueada não recebe gravação.** O crate confere antes e devolve `Locked` sem enviar nada.
- **As Fotos, só para ler.** `media()` lista os caminhos em `/DCIM`, `media_file()` dá o tamanho e a data de um deles e `read_media()` lê um pedaço. Os três recusam um caminho fora dali e um atalho. Não há pedido que crie, mude ou apague. Até agora, só o aparelho de mentira e o simulador os testaram. `screenshots()` lista nomes, sem abrir nada. `screenshot_png()` abre um dos PNG de `/DCIM` e recusa qualquer outro caminho e a imagem que não for um print. A leitura não usa o `FileDescriptor` da `idevice`: interrompido por um limite de tempo, ele para o programa ou escreve o nome do arquivo no terminal.
- **`condition()` não adivinha.** Bateria e armazenamento vêm do lockdown. O que o iPhone não informar volta como `None`, sem erro. Se a conexão cair, o erro sobe. O espaço livre é o que está vazio na hora da leitura.
- **`apps()` traz só o que a pessoa instalou**, inclusive os apps que o iOS descarregou. O que está nas telas e não vem na lista é do próprio iOS.

## O que o iPhone faz e não avisa

Observado no iOS 27.3.

- **Gravar traz apps de volta para as telas.** Os apps que estão só na Biblioteca de Apps não aparecem na leitura. Ao receber telas novas, o iPhone põe no fim da última todo app que elas não citam, e gravar o estado anterior não os tira de lá. Só a pessoa consegue, no próprio iPhone. Vale avisar antes de gravar e não tratar esses ícones como falha na conferência.
- **Gravar fecha os espaços vazios.** A pessoa pode deixar buracos entre os ícones, mas a leitura traz os itens em sequência, sem nada no lugar do buraco. Gravar junta os ícones, mesmo quando a arrumação enviada é igual à lida, e a releitura não acusa a diferença. Um backup também não guarda os buracos. Vale avisar antes de gravar.
- **O iPhone encaixa os widgets do jeito dele.** Ele não guarda a ordem que recebe: dá um lugar a cada item e, na leitura seguinte, lista tudo por linha e depois por coluna. Um ícone, de app ou de pasta, ocupa a primeira vaga, mesmo que ela fique antes de um widget que veio antes dele. Um widget só começa nas linhas 1, 3 e 5, e o pequeno só nas colunas 1 e 3. Ele vai para o primeiro começo livre. Se isso deixasse uma linha inteira vazia acima dele, ou se não houver começo livre, ele vai para o começo anterior, e os ícones que estavam ali passam para as vagas seguintes. A regra acerta as 152 ordens gravadas em um aparelho com telas de 4 por 6, 78 delas previstas antes de gravar, com widgets pequenos, médios e grandes, pilhas médias, pastas e telas cheias. Nada mudou de tela, e os ícones mantiveram a ordem entre si. O núcleo segue essa regra em `GridSpec::arrange`. Comparar com a ordem enviada acusa falha onde não houve.
- **Widgets sobrevivem à gravação.** Eles são itens da tela com `gridSize`, `iconType` igual a `custom` e um UUID em `displayIdentifier`. Uma pilha traz os seus em `elements`. Todos têm um `iconLists` vazio, o campo que nas pastas guarda os apps, então ele sozinho não quer dizer pasta. Voltam com os mesmos identificadores. Logo depois da gravação, algum pode aparecer em branco por vários segundos.
- **Um widget que não vai na gravação some das telas.** Com os apps é diferente: eles voltam no fim da última tela. Na direção contrária, um widget com um UUID novo em `displayIdentifier` nasce na gravação, sem nada escolhido nele. Dois widgets não podem ter o mesmo `uniqueIdentifier`, nem com um deles dentro de uma pilha: o que veio depois sumiu.
- **Uma pilha que perde widgets continua no mesmo lugar.** Com dois ou mais, ela segue sendo uma pilha, com o mesmo `displayIdentifier`. Quando fica com um só, o iPhone a transforma nesse widget: o `displayIdentifier` continua o da pilha, `elements` sai, e os campos do widget passam para o item. Foi assim ao tirar os widgets com o dedo e ao gravar a pilha com um a menos. O que sobrou veio sem `uniqueIdentifier` e sem `userSelectedElementIdentifier`, mas ninguém tinha escolhido nada nele. Falta ver o que acontece com uma escolha, e com a pilha quando o app de um dos widgets é removido.
- **Um widget devolvido como veio esquece o que a pessoa escolheu nele.** A leitura traz a escolha, como a cidade de um widget de previsão do tempo, em `userSelectedElementIdentifier`. Ao receber telas novas, o iPhone a procura em `uniqueIdentifier` e, se não achar, volta o widget ao padrão sem avisar. Por isso `write_icon_state` repete o valor no segundo campo. As pilhas ficam como vieram: nelas o primeiro campo diz qual widget está por cima, e cada widget de dentro já traz a sua escolha no segundo. As duas coisas continuaram depois de gravações repetidas. Outro projeto relata leituras em que a escolha não vem, e aí gravar a perderia. Aqui, em cerca de 100 leituras, ela sempre veio.
- **O papel de parede não vem limpo.** `getWallpaperPreviewImage` traz um retrato da primeira tela, com ícones, nomes, números de avisos e o que os widgets mostram. É ele que `first_screen_png()` devolve, para a pessoa comparar com o que pediu. Se a resposta vier sem imagem, o resultado é `None`. Leva cerca de 0,7 s e, pedido logo depois de uma gravação, já mostra a arrumação nova. O retrato é pessoal: não vai para arquivo, para log nem para uma IA. `getHomeScreenWallpaperPNGData` trouxe uma foto que não era a da tela inicial, então o crate não oferece o papel de parede.
- **O espaço livre não é o mesmo dos Ajustes.** Os Ajustes mostram mais, e o número deles não vem pelo cabo. O lockdown informa o que está vazio agora (`AmountDataAvailable`) e um valor bem maior (`TotalDataAvailable`), que parece contar tudo o que o iOS poderia apagar sozinho. O crate usa o primeiro.
- **Sucesso ao gravar só diz que o pedido saiu e que nenhuma recusa voltou.** A resposta pode ser vazia ou nem vir. Há relatos de que ele ignora em silêncio o pedido quando a tela está bloqueada ou quando uma data traz frações de segundo. É preciso ler de novo para saber.
- **Um print novo aparece inteiro nas Fotos.** Ele entra sozinho em `/DCIM`, na pasta mais nova, cerca de 1,5 s depois de tirado, mesmo que a pessoa não toque no ✓ da prévia. Chega como `IMG_####.PNG`, do tamanho exato da tela, com 16 bits por canal, e traz a palavra `Screenshot` nos metadados, antes da imagem. Nos prints medidos, o arquivo já estava completo quando apareceu na lista. Mesmo assim `screenshot_png()` só aceita um PNG com começo e fim, e devolve `None` enquanto ele não estiver inteiro. Com a tela bloqueada, as Fotos continuaram a ser listadas: por 17 minutos seguidos pela ligação já aberta, e 10 minutos depois do bloqueio por uma nova. Um print novo também foi lido, até 3 minutos depois do bloqueio. O relógio do iPhone não bate com o do computador, então o que é novo se descobre comparando listas.
- **Só o formato 2 serve.** Nos outros valores de `formatVersion` a leitura vem sem as pastas.
- **Medir os dados dos apps é lento.** Uma centena de apps leva cerca de 30 segundos, e alguns gastam 5 segundos para não responder. Por isso `data_sizes()` recebe um grupo pequeno por vez.
- **`iTunesMetadata` traz dados da conta Apple.** O núcleo lê só os números de gênero. O dicionário inteiro nunca vai para log nem para mensagem de erro.

Ordem de grandeza dos tempos, em um iPhone com muitos apps, pelo cabo, no Windows 11:

| Pedido | Tempo |
|---|---|
| Encontrar o iPhone e conectar | 60 ms |
| Ler as telas | 15 ms |
| Gravar as telas | 0,75 s |
| Ver a mudança na leitura, depois de gravar | até 0,12 s |
| Listar os apps | 0,3 s |
| Medir os dados de dez apps | de 0,3 a 5 s |
| Ler cem ícones | 1 s |
| Fotografar a primeira tela | 0,7 s |
| Listar as Fotos | 50 ms na primeira vez, depois menos de 10 ms |
| Ler um print | de 20 a 45 ms |

## Registro em log

O app precisa limitar o alvo `idevice` ao nível `warn`. Em `debug`, a biblioteca escreve as mensagens inteiras, com as chaves de pareamento e o identificador do iPhone. Este crate não registra nada, e o `Debug` dos seus tipos mostra só o fim do identificador.

## Testes

Os testes comuns rodam sem iPhone. Eles usam um aparelho de mentira (`tests/common`) que fala o protocolo real por TCP e TLS, com conteúdo fictício, e a biblioteca roda como rodaria com o cabo.

```text
cargo test -p griddo-device
```

Há também um teste que só lê um iPhone de verdade. Ele precisa do aparelho no cabo, desbloqueado e confiando no computador, e mostra tempos, quantidades, a versão do iOS, o modelo, a bateria e o armazenamento, mas nenhum nome:

```text
cargo test -p griddo-device --test real_iphone -- --ignored --nocapture reads_everything
```

Outro espera a pessoa tirar um print e o lê, sem guardá-lo:

```text
cargo test -p griddo-device --test real_iphone -- --ignored --nocapture new_screenshot
```

O que lê a bateria só mostra números, para a pessoa comparar com Ajustes, Bateria:

```text
cargo test -p griddo-device --test real_iphone -- --ignored --nocapture tells_about_its_battery
```

Nunca inclua no repositório dados de um aparelho real, como backup, lista de apps ou identificador.

## Limites conhecidos

- A API da `idevice` ainda muda, por isso a versão é exata (`=0.1.68`) e nenhum tipo dela sai deste crate.
- A biblioteca não confere o certificado do iPhone ao abrir a conexão segura.
- Ao parear, a versão 0.1.68 cria certificados que valem por milhares de anos, em vez de cerca de dez. A correção já está na versão em desenvolvimento.
- Um verificador de dependências aponta dois avisos, ambos trazidos pela `idevice`: `rsa` 0.9 (RUSTSEC-2023-0071) e `chrono` (sem manutenção). Aqui o `rsa` só cria e assina as chaves do pareamento, no próprio computador, e o ataque do aviso depende de alguém medir à distância o tempo das operações com a chave.
- O pareamento feito pelo próprio Griddo e a remoção de apps só foram testados com o aparelho de mentira.
- Telas ocultas, telas que não sejam de 4 por 6 e pilhas pequenas ou grandes ainda não foram vistas em um aparelho real.
- A análise e a exportação das fotos não foram medidas em um aparelho real: nem a velocidade, nem o que o iPhone mostra de uma foto que só está no iCloud.
- `diagnostics()` não responde em um iPhone real. `probe_battery()` lê ciclos, capacidade e temperatura, mas ninguém comparou esses valores com os Ajustes.
- Os widgets do Claude ainda não foram vistos em um aparelho real, então não se sabe como a leitura diz o tipo de cada um.
- O que acontece com a escolha dentro de um widget ao empilhar, separar ou duplicar não foi medido. Por isso `takes_widget_changes()` responde não.
