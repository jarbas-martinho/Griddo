# Integrações

O Griddo fala com três coisas fora dele: o iPhone, pelo serviço USB do sistema, o cofre de senhas do sistema e, se a pessoa quiser, um provedor de IA. Este documento diz como cada conversa funciona e como acrescentar um provedor. O que cada uma leva de dados pessoais está em [SECURITY.md](SECURITY.md).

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
| `afc` | Listar as Fotos e ler os prints novos, sem gravar nada |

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

Os dois usos da IA são sugerir as telas (`crates/ai/src/organize.rs`) e ler os prints de uso (`crates/ai/src/usage.rs`). Os dois mandam instruções, um texto e o formato JSON esperado na resposta. O segundo manda também as imagens. As instruções ficam em `crates/ai/prompts/`.

**Claude.** Usa a biblioteca oficial, `anthropic`. Antes de cada pedido, o Griddo pergunta à API o que o modelo sabe fazer: ver imagens, seguir um formato e aceitar um nível de esforço. A troca em caso de recusa (`fallbacks`) fica ligada nos modelos que a oferecem: se um modelo se nega a responder, a própria API tenta outro. O modelo inicial exige que a conta permita guardar dados por 30 dias. Em uma conta sem retenção, escolha outro modelo.

**Os demais.** O pedido é um `POST` em `{endereço}/chat/completions`, com três campos que nem todo servidor ou modelo aceita:

| Campo | O que leva | Se for recusado |
|---|---|---|
| `response_format` | O formato da resposta | O formato vai escrito nas instruções |
| `reasoning_effort` | O ajuste "Quanto a IA pensa" | Vale o padrão do modelo |
| `max_completion_tokens` | O ajuste "Tamanho máximo" | Vale o limite do modelo |

Quando a recusa fala de um desses campos, o Griddo pergunta de novo sem ele. Se o provedor diz que a resposta chegou ao tamanho máximo, não há outra pergunta: esse limite é quanto a pessoa aceita gastar. São no máximo quatro pedidos, e a espera escolhida nos ajustes vale para todos juntos.

O botão "Testar e salvar" pede a lista de modelos, o que confere a chave sem gerar texto.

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
| `ai.cancelled` | A pessoa parou o pedido, ou outro iPhone foi aberto durante a espera |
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

O campo `keyPage` é a página aberta por "Onde consigo uma chave?". O campo `model` é opcional e define um modelo inicial. O teste `every_provider_has_what_the_settings_need`, em `crates/ai/tests/provider.rs`, confere a lista.

Um protocolo novo pede mais três passos:

1. Uma variante em `Protocol`.
2. Uma implementação do trait `Assistant`, com testes como os de `crates/ai/tests/compatible.rs`.
3. A escolha dela em `connect`, em `crates/ai/src/provider.rs`.

Depois, rode `scripts/check-bindings.sh`, que gera de novo os tipos da interface.

## Cofre de senhas

As chaves de IA passam pela biblioteca `keyring`.

| Sistema | Onde a chave fica |
|---|---|
| Windows | Gerenciador de Credenciais |
| macOS | Chaves |
| Linux | Secret Service, oferecido por programas como GNOME Keyring e KWallet |

Se nenhum responde, a chave vale até o programa fechar.

## GitHub

O GitHub Actions confere o código e monta os instaladores. O Dependabot propõe versões novas das bibliotecas uma vez por semana. O programa instalado não fala com o GitHub. As rotinas estão em [DEPLOYMENT.md](DEPLOYMENT.md#conferência-automática).

## Com o que ele não fala

- **Servidor do projeto.** Não existe.
- **Estatísticas de uso ou envio de erros.** Não há nenhum. O log fica no computador.
- **Atualização automática.** Não há. Uma versão nova é baixada e instalada pela pessoa.
- **App Store e conta Apple.** O Griddo só usa o que o próprio iPhone informa, pelo cabo ou pelo Wi-Fi, quando o serviço USB do sistema o mostra assim.

Uma ressalva: em um Windows sem o WebView2, o componente que desenha a janela, o instalador o baixa da Microsoft.
