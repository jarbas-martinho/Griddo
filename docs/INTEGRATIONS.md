# Integrações

O Griddo fala com até quatro coisas fora dele: o iPhone, pelo serviço USB do sistema, o cofre de senhas do sistema e, se a pessoa quiser, um provedor de IA e os contatos do iCloud. Este documento diz como cada conversa funciona e como acrescentar um provedor. O que cada uma leva de dados pessoais está em [SECURITY.md](SECURITY.md).

## iPhone

O programa não abre o cabo diretamente. Ele fala com o serviço `usbmuxd`, que cada sistema oferece de um jeito.

| Sistema | De onde vem o serviço | Endereço usual |
|---|---|---|
| Windows | App "Dispositivos Apple", da Microsoft Store | `127.0.0.1:27015` |
| Linux | Pacote `usbmuxd` | `/var/run/usbmuxd` |
| macOS | Já vem com o sistema | `/var/run/usbmuxd` |

Para usar outro endereço, preencha "Endereço do serviço USB", na parte "Avançado" dos ajustes, ou defina a variável `USBMUXD_SOCKET_ADDRESS`. O ajuste vale mais que a variável.

Pelo serviço, o Griddo usa estas partes do iPhone:

| Parte | Para que serve |
|---|---|
| `lockdown` | Nome, modelo, versão, bateria, armazenamento, tela bloqueada e confiança |
| `springboardservices` | Ler e gravar as telas, ler os ícones e o retrato da primeira tela |
| `installation_proxy` | Listar os apps, medir os dados deles e remover um app |
| `afc` | Listar as Fotos, ler os prints novos e ler as mídias que a pessoa mandar analisar ou exportar, sem gravar nada |
| `diagnostics_relay` | Só no teste que a pessoa roda à mão: ler os dados da bateria. O programa ainda não o usa |

O registro de confiança é do serviço USB do sistema. No Windows e no macOS, esse serviço é o da Apple, e o app dela usa o mesmo registro. Por isso um computador em que o iPhone já confia não pergunta de novo.

Quem implementa a conversa é `crates/device`, sobre a biblioteca `idevice`. O comportamento do iPhone, os tempos medidos e os limites conhecidos estão em [crates/device/README.md](../crates/device/README.md).

## Provedores de IA

A IA é opcional. A pessoa usa a própria chave, e o pedido vai direto do computador para o provedor.

| Nome | Protocolo | Endereço | Chave | Modelo inicial |
|---|---|---|---|---|
| Claude | Anthropic | `https://api.anthropic.com` | Sim | `claude-opus-5-6` |
| ChatGPT | OpenAI | `https://api.openai.com/v1` | Sim | A pessoa escolhe |
| Gemini | OpenAI | `https://generativelanguage.googleapis.com/v1beta/openai` | Sim | A pessoa escolhe |
| OpenRouter | OpenAI | `https://openrouter.ai/api/v1` | Sim | A pessoa escolhe |
| Ollama | OpenAI | `http://localhost:11434/v1` | Não | A pessoa escolhe |
| "Outro endereço" | OpenAI | O que a pessoa digitar | Se o servidor pedir | A pessoa escolhe |

A lista está em `crates/ai/data/providers.json`. "OpenAI" quer dizer o formato de conversa `chat/completions`, que muitos serviços aceitam.

O endereço precisa ser `https`. O `http` só vale para este computador e para a rede local (`localhost`, nomes `.local` e endereços IP privados), porque em outra rede alguém no caminho leria a chave. Os pedidos seguem o proxy do sistema, menos os que vão para este computador ou para a rede local. Redirecionamentos não são seguidos.

### Como um pedido é feito

Os três usos da IA são sugerir as telas (`crates/ai/src/organize.rs`), ler os prints de uso (`crates/ai/src/usage.rs`) e achar empresas nos nomes dos contatos (`crates/ai/src/companies.rs`). Todos mandam instruções, um texto e o formato JSON esperado na resposta. A leitura dos prints manda também as imagens. As instruções ficam em `crates/ai/prompts/`.

**Claude.** Usa a biblioteca oficial, `anthropic`. Antes de cada pedido, o Griddo pergunta à API o que o modelo sabe fazer: ver imagens, seguir um formato e aceitar um nível de esforço. A troca em caso de recusa (`fallbacks`) fica ligada nos modelos que a oferecem: se um modelo se nega a responder, a própria API tenta outro. O modelo inicial exige que a conta permita guardar dados por 30 dias. Em uma conta sem retenção, escolha outro modelo.

**Os demais.** O pedido é um `POST` em `{endereço}/chat/completions`, com três campos que nem todo servidor ou modelo aceita:

| Campo | O que leva | Se for recusado |
|---|---|---|
| `response_format` | O formato da resposta | O formato vai escrito nas instruções |
| `reasoning_effort` | O ajuste "Quanto a IA pensa" | Vale o padrão do modelo |
| `max_completion_tokens` | O ajuste "Tamanho máximo" | Vale o limite do modelo |

Quando a recusa fala de um desses campos, o Griddo pergunta de novo sem ele. Se o provedor diz que a resposta chegou ao tamanho máximo, não há outra pergunta: esse limite é quanto a pessoa aceita gastar. São no máximo quatro pedidos, e a espera escolhida nos ajustes vale para todos juntos.

O botão "Testar e salvar" pede a lista de modelos, o que confere a chave sem gerar texto.

### Perguntas sobre pessoas

Nomes de contatos são dados de outras pessoas. Por isso a busca de empresas tem um modelo próprio ("Modelo para nomes de pessoas", nos ajustes) e três campos em `providers.json`:

| Campo | O que faz |
|---|---|
| `modelForPeople` | O modelo inicial destas perguntas, quando o de sempre guarda o que recebe |
| `keepers` | Os modelos que se sabe que guardam o que recebem, ou que o levam a outro servidor. O `*` vale por qualquer texto. Eles saem da lista e são recusados com `ai.keepsData` |
| `promise` | O que vai junto no pedido para ninguém guardar. No OpenRouter, só servem os provedores que aceitam não reter (`zdr`) nem usar os dados (`data_collection`) |

Hoje `keepers` tem os modelos do Claude que exigem retenção de 30 dias e os do Ollama que rodam na nuvem. Para os outros, o Griddo não tem como saber: vale a regra de cada empresa, e a janela diz isso antes do envio.

### Limites

A espera pela resposta, o tamanho máximo, os prints por vez e o maior lado de cada imagem ficam em "Avançado", nos ajustes. Os valores e as faixas estão em [DATA_DICTIONARY.md](DATA_DICTIONARY.md#ajustes).

No Claude, a biblioteca oficial repete sozinha até duas vezes um pedido que falhou por um motivo passageiro. A espera vale para o total, com as repetições. A pessoa pode parar um pedido a qualquer momento.

### Erros

Os códigos são os mesmos para todos os provedores. Os números são os do HTTP. Quando um provedor usa outro número para falta de crédito, chave errada ou texto longo demais, o Griddo reconhece as mensagens mais comuns. O texto que a pessoa lê fica nas chaves `fail.ai.*` de `apps/desktop/src/i18n/`.

| Código | Quando aparece |
|---|---|
| `ai.noKey`, `ai.noModel`, `ai.unknownProvider` | Falta uma escolha nos ajustes |
| `ai.badAddress` | O endereço não é válido, ou não há lista de modelos nele |
| `ai.insecureAddress` | O endereço usa `http` e não é deste computador nem da rede local |
| `ai.wrongKey` | 401 |
| `ai.noCredit` | 402 |
| `ai.notAllowed` | 403 |
| `ai.unknownModel` | 404 em um pedido |
| `ai.tooLong` | 413, ou resposta cortada no limite |
| `ai.busy` | 429, 502, 503 ou 529 |
| `ai.timedOut` | 408, 504 ou fim da espera |
| `ai.unreachable` | Não houve conexão |
| `ai.pictureFormat` | A imagem não é PNG, JPEG nem WebP |
| `ai.cannotSee` | O modelo não lê imagens |
| `ai.refused` | O modelo se negou a responder |
| `ai.badAnswer` | A resposta não segue o formato |
| `ai.keepsData` | O modelo guarda o que recebe, e a pergunta é sobre pessoas. Nada é enviado |
| `ai.cancelled` | A pessoa parou o pedido, ou outro iPhone ou outra conta foi aberta durante a espera |
| `ai.failed` | Qualquer outro erro do provedor |

### Como acrescentar um provedor

Se ele fala um dos dois protocolos, basta uma entrada em `crates/ai/data/providers.json`:

```json
{
  "id": "exemplo",
  "name": "Exemplo",
  "company": "Empresa Exemplo",
  "protocol": "openAi",
  "address": "https://api.example.com/v1",
  "keyPage": "https://example.com/keys",
  "needsKey": true
}
```

O campo `keyPage` é a página aberta por "Onde consigo uma chave?". O campo `model` é opcional e define um modelo inicial. Os de [perguntas sobre pessoas](#perguntas-sobre-pessoas) também são opcionais. O teste `every_provider_has_what_the_settings_need`, em `crates/ai/tests/provider.rs`, confere a lista.

Um protocolo novo pede mais três passos:

1. Uma variante em `Protocol`.
2. Uma implementação do trait `Assistant`, com testes como os de `crates/ai/tests/compatible.rs`.
3. A escolha dela em `connect`, em `crates/ai/src/provider.rs`.

Depois, rode `scripts/check-bindings.sh`, que gera de novo os tipos da interface.

## Contatos do iCloud

Quem conversa com a conta é `crates/contacts-icloud`, usado pelo programa e pelo [teste de conexão](DEPLOYMENT.md#testar-a-conexão-com-os-contatos). Os seis passos abaixo já funcionaram com uma conta de verdade, pelo teste. As falhas só foram provadas contra um servidor que imita o iCloud.

O iCloud oferece os contatos por CardDAV (RFC 6352). A pessoa entra com o e-mail da conta Apple e uma senha específica de app, que ela cria em [account.apple.com](https://account.apple.com) e pode cancelar quando quiser. A conta precisa da autenticação de dois fatores.

| Passo | Pedido | O que traz |
|---|---|---|
| 1 | `PROPFIND` em `https://contacts.icloud.com/` | O endereço da conta |
| 2 | `PROPFIND` na conta | Onde ficam as agendas, em um servidor próprio da conta |
| 3 | `PROPFIND` nesse lugar | Quais são as agendas |
| 4 | `PROPFIND` em cada agenda | O endereço e a versão de cada cartão, sem o conteúdo. É o que basta para contar |
| 5 | `REPORT` em cada agenda | Os cartões, 50 por vez (ajuste "Contatos lidos por vez") |
| 6 | `PUT` no endereço de um cartão, com `If-Match` | Nada: é o que grava um cartão aprovado |

- **Outro servidor.** Em "Avançado", "Servidor dos contatos" aceita outro endereço que fale CardDAV e use `https`. A senha é guardada por servidor e nunca vai de um para outro. O formato de senha de app só é exigido no da Apple.
- **Só `PUT` muda a conta**, e só leva um `ApprovedCard`, que nasce depois da revisão e da cópia. As regras estão em [ARCHITECTURE.md](ARCHITECTURE.md#gravar-um-contato).
- **Nunca por cima do que mudou.** O `If-Match` diz qual versão a pessoa viu. Se o cartão já é outro, a Apple recusa. Uma versão que não serve para essa comparação é recusada antes de sair.
- **Nunca cria nem apaga.** Com `If-Match`, um `PUT` em um endereço vazio falha. Não há `DELETE` no código.
- **A senha só vai para a Apple.** Os endereços vêm nas respostas do servidor, e o Griddo só segue os que são `https` e de `icloud.com`. Redirecionamentos não são seguidos.
- **A senha principal da conta não sai do computador.** O que não tem o formato de uma senha de app é recusado antes de qualquer pedido.
- **Uma parte nunca passa pelo todo.** Se o servidor corta a lista ou não responde sobre um cartão que listou, a leitura falha.
- **Nada é repetido sozinho.** Quando a Apple pede para esperar, a falha traz por quanto tempo, se ela disser.

| Código | Quando aparece |
|---|---|
| `account.wrongPassword` | 401 |
| `account.notAllowed` | 403 |
| `account.busy` | 429 ou 503 |
| `account.timedOut` | Fim da espera |
| `account.unreachable` | Não houve conexão |
| `account.strangeAddress` | O servidor apontou para um endereço que não é dele |
| `account.badAddress` | O endereço escolhido não é válido ou não usa `https` |
| `account.noAddressBook` | A conta não mostrou uma agenda |
| `account.incomplete` | 507 ao ler, ou uma resposta sem tudo o que foi pedido |
| `account.badAnswer` | A resposta não é a do protocolo |
| `account.changed` | 404, 410 ou 412 ao gravar: o cartão não é mais o que foi aprovado |
| `account.noVersion` | A conta não diz com certeza qual versão do cartão ela tem |
| `account.refused` | 400, 409, 413, 415 ou 422 ao gravar: a conta não aceita este cartão |
| `account.full` | 507 ao gravar |
| `account.failed` | Qualquer outro número |

O que se viu no iCloud de verdade, com o [teste de gravação](DEPLOYMENT.md#testar-a-gravação), em um só contato inventado, primeiro só com o nome e o telefone e depois com um de cada campo: ele aceitou o `PUT` por cima da versão lida, mostrou o que foi aprovado na leitura seguinte e fez o mesmo ao desfazer. No iPhone, a foto e a lista do contato continuaram lá, o que foi olhado na primeira vez.

O que ainda não se sabe: como ele responde a muitos contatos seguidos e a um cartão que mudou no meio do caminho.

## Cofre de senhas

As chaves de IA e a senha de app dos contatos passam pela biblioteca `keyring`.

| Sistema | Onde a chave fica |
|---|---|
| Windows | Gerenciador de Credenciais |
| macOS | Chaves |
| Linux | Secret Service, oferecido por programas como GNOME Keyring e KWallet |

Se nenhum responde, a chave ou a senha vale até o programa fechar.

## GitHub

O GitHub Actions confere o código e monta os instaladores. O Dependabot propõe versões novas das bibliotecas uma vez por semana. O programa instalado não fala com o GitHub. As rotinas estão em [DEPLOYMENT.md](DEPLOYMENT.md#conferência-automática).

## Claude, na página dele

"Criar com Claude" monta um texto, e a pessoa o copia e cola em uma conversa. O botão abre `https://claude.ai/new`, sem nada no endereço. O Claude não oferece um endereço que abra uma conversa comum com o texto pronto, nem um jeito de outro programa criar o widget. Por isso o Griddo não entra na conta da pessoa, não vê a conversa e não promete que o widget foi criado: ele só o encontra depois que ela o põe na tela do iPhone.

A tela cita o que a Anthropic pede: plano Pro, Max ou Ultra, iOS 26.4 ou mais novo, o app do Claude atualizado e uma conversa que não seja anônima. O recurso está em teste e pode mudar. A página de ajuda é [support.claude.com/en/articles/18999074](https://support.claude.com/en/articles/18999074).

## Cloudflare

Guarda e entrega o [site](DEPLOYMENT.md#site) que apresenta o Griddo. O programa instalado não fala com ele. O site não tem cookies nem contador de visitas, e não carrega nada de outros endereços.

## Com o que ele não fala

- **Servidor do projeto.** Não existe.
- **Estatísticas de uso ou envio de erros.** Não há nenhum. O log fica no computador.
- **Atualização automática.** Não há. Uma versão nova é baixada e instalada pela pessoa.
- **App Store e o resto da conta Apple.** O Griddo só entra nos [contatos do iCloud](#contatos-do-icloud), e só se a pessoa quiser, com uma senha de app. Sobre o iPhone, ele só usa o que o próprio iPhone informa, pelo cabo ou pelo Wi-Fi, quando o serviço USB do sistema o mostra assim.

Uma ressalva: em um Windows sem o WebView2, o componente que desenha a janela, o instalador o baixa da Microsoft.
