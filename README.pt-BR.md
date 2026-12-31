<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo-dark.svg">
  <img src="docs/images/logo-light.svg" alt="Griddo" width="264">
</picture>

<br>

**Organize as telas do iPhone pelo computador, com o cabo USB.<br>Grátis, de código aberto, e nada muda sem o seu sim.**

[![CI](https://github.com/jarbas-martinho/griddo/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/jarbas-martinho/griddo/actions/workflows/ci.yml)
[![MIT](https://img.shields.io/badge/license-MIT-0b7a75)](LICENSE)
![Windows, Linux, macOS](https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS-555)
[![Rust](https://img.shields.io/badge/Rust-b7410e?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Tauri 2](https://img.shields.io/badge/Tauri%202-24c8d8?logo=tauri&logoColor=white)](https://v2.tauri.app)
[![PRs](https://img.shields.io/badge/PRs-welcome-f25c05)](CONTRIBUTING.md)

[English](README.md) · **Português (Brasil)**

[Recursos](#recursos) · [Baixar](#baixar) · [Experimentar](#experimentar-sem-iphone) · [O que já foi testado](#o-que-já-foi-testado) · [Privacidade](#privacidade) · [Contribuir](#contribuir)

<img src="docs/images/pt-BR/demo.webp" alt="O Griddo em uso com um iPhone inventado: um ícone é arrastado para outro lugar, uma sugestão junta os apps em pastas, as mudanças são revisadas e depois gravadas" width="880">

</div>

> [!NOTE]
> O Griddo é uma versão de teste. Você pode [baixar](#baixar) e usar o seu iPhone, ou [experimentar no navegador](#experimentar-sem-iphone), com um iPhone inventado. Antes de começar, veja [o que já foi testado](#o-que-já-foi-testado).

Mover dezenas de ícones com um dedo, uma tela por vez, é demorado. O Griddo põe todas as telas do iPhone lado a lado em um monitor grande. Arraste cada coisa para o lugar que quiser, ou peça uma sugestão e ajuste. Depois, revise o resultado e grave pelo cabo.

## Recursos

- **Todas as telas de uma vez.** Arraste e solte entre telas, pastas e a barra de baixo, com desfazer, refazer e tudo também pelo teclado.
- **Sugestões, com ou sem IA.** Três estilos prontos, feitos por regras simples no seu computador. Ou use a sua chave do Claude, ChatGPT, Gemini, OpenRouter, um modelo local pelo Ollama ou outro serviço compatível.
- **Ache o que você não usa mais.** Veja os apps parados, com tamanho e último uso, e escolha o que sai.
- **Uma cópia antes de cada mudança.** O Griddo guarda as telas em um arquivo, nunca escreve por cima de uma cópia antiga e traz qualquer uma de volta.
- **Revisado, gravado, conferido.** Você vê antes tudo o que muda. Depois de gravar, o Griddo lê o iPhone de novo e compara.
- **Arrume os contatos do iCloud.** Complete os telefones, acerte as letras dos nomes e passe para o campo certo a empresa escrita no nome. Edite um contato inteiro, revise tudo e volte atrás se mudar de ideia. Esta parte fala com o iCloud, e não com o cabo, e é bem nova: veja [o que já foi testado](#o-que-já-foi-testado).
- **Widgets feitos com o Claude.** O Griddo ajuda a escrever o pedido, encontra o widget depois que você o põe no iPhone e o confere depois de gravar. Quem cola o pedido na conversa é você, e nada é enviado no seu lugar.
- **Fotos no computador.** Ache arquivos idênticos, vídeos grandes e prints, e exporte os originais com cada cópia conferida. Nada no iPhone é apagado nem mudado.
- **Saúde do iPhone.** Bateria, espaço e quais apps cresceram desde a última vez, com um histórico que só existe se você ligar.
- **Feito para todos.** Português do Brasil e inglês, claro e escuro, menos movimento, alto contraste e textos para leitores de tela.

### Um desenho novo em um clique

Por rotina, por assunto ou com o mínimo de telas. A sugestão é só um rascunho: use, mude ou descarte.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/pt-BR/suggestion-dark.webp">
  <img src="docs/images/pt-BR/suggestion-light.webp" alt="A prévia da sugestão, com uma tela de pastas por assunto e o resumo de cada tela ao lado" width="880">
</picture>

### Limpe os apps parados

O iPhone não conta ao computador quando cada app foi aberto. O Griddo descobre isso nos seus prints de Armazenamento do iPhone, que aparecem na janela conforme você os tira e são lidos pela IA que você escolher, ou nas suas respostas. Apps que ele reconhece como de banco, senha, documento, saúde, mensagem, foto, vídeo ou nota nunca são sugeridos, e você pode proteger outros.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/pt-BR/cleanup-dark.webp">
  <img src="docs/images/pt-BR/cleanup-light.webp" alt="Uma lista de apps parados, com tamanho e último uso, e quanto espaço eles liberam" width="880">
</picture>

### Veja tudo antes de acontecer

As telas de hoje e as novas, lado a lado, com a lista do que muda. O iPhone só muda depois que você aperta o botão.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/pt-BR/review-dark.webp">
  <img src="docs/images/pt-BR/review-light.webp" alt="A revisão, com as telas de hoje, como elas vão ficar e a lista do que muda" width="880">
</picture>

## Baixar

Pegue o instalador na [página de versões](https://github.com/jarbas-martinho/Griddo/releases). **Antes, faça um backup completo do iPhone.**

| Sistema | Arquivo | O que mais é preciso |
|---|---|---|
| Windows (x64) | `.exe` ou `.msi` | O app "Dispositivos Apple", da Microsoft Store, aberto ao menos uma vez |
| Linux (x64) | `.deb`, `.rpm` ou `.AppImage` | `usbmuxd`, que o `.deb` e o `.rpm` já trazem |
| macOS 13.3 ou mais novo | `.dmg`, um para Apple Silicon e outro para Intel | Nada |

Os instaladores ainda não são assinados, então o Windows e o macOS avisam que a origem é desconhecida. Cada versão traz um `SHA256SUMS.txt` para conferir o arquivo. Os detalhes estão em [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md).

## Experimentar sem iPhone

Você só precisa do [Docker](https://docs.docker.com/get-started/get-docker/):

```sh
git clone https://github.com/jarbas-martinho/griddo.git
cd griddo
docker compose up --build
```

Abra http://127.0.0.1:5173. Os iPhones e os contatos dali são inventados: pode mover, remover e quebrar à vontade.

Para montar o programa por conta própria, siga [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md).

## O que já foi testado

O Griddo mexe em um aparelho real, por isso dizemos até onde cada parte foi provada.

| Parte | Onde foi testada |
|---|---|
| Ler, gravar e restaurar as telas | Um iPhone real com iOS 27.3, no Windows 11 |
| Pegar os prints novos pelo cabo | O mesmo iPhone e o mesmo sistema, na janela do programa |
| A janela do programa, do conectar ao restaurar | Windows, Linux e macOS, por um roteiro automático e com o iPhone simulado. Também usada por uma pessoa no Windows 11, com um iPhone real |
| Remover apps e o primeiro "Confiar neste computador?" | Só no iPhone simulado |
| Widgets do Claude, fotos e saúde do iPhone | Só no iPhone simulado |
| Contatos do iCloud | Ler uma conta inteira e mudar e desfazer um contato inventado com um de cada campo, por uma pessoa no terminal, com uma conta real. As telas, muitos contatos seguidos e a busca com IA, só com uma conta inventada ou com servidores que imitam os de verdade |
| Sugestão e leitura de prints por IA | ChatGPT (OpenAI), por uma pessoa com a própria chave. Os outros provedores, só com servidores que os imitam |

O [planejamento](docs/ROADMAP.md) mostra o que falta para ele deixar de ser uma versão de teste.

## Bom saber

- **Remover um app apaga também os dados dele, e isso não tem volta.** A cópia guarda as telas, não os apps nem os dados deles.
- Ao gravar, o iOS devolve à última tela os apps que estavam só na Biblioteca de Apps. O Griddo avisa antes quais são, menos alguns da própria Apple.
- Um widget pode voltar ao ajuste padrão. O Griddo tenta manter o que você escolheu e avisa se algum voltou.
- O Griddo não troca o papel de parede, não cria widgets e não muda ajustes do iPhone.

## Privacidade

O Griddo não tem servidor nem coleta estatísticas. O que ele lê do iPhone fica no seu computador.

Os contatos também são opcionais. O Griddo só entra na sua conta do iCloud se você der uma senha de app, que pode cancelar quando quiser, e nada é gravado sem o seu sim. Antes, os contatos que vão mudar são guardados em um arquivo comum no seu computador.

A IA é opcional e fica desligada até você configurar uma. Quando você a usa, os nomes dos apps, a arrumação das telas e os prints que você mandar ler vão para o provedor escolhido. A busca de empresas nos contatos envia nome, sobrenome e cargo, e nunca telefones, e-mails ou endereços. Dá para ler o texto inteiro dos dois pedidos antes de enviar. Os detalhes estão em [docs/SECURITY.md](docs/SECURITY.md).

## Como funciona

```mermaid
flowchart LR
    ui[Interface em React] --> service[Serviço em Rust]
    service --> core[Núcleo: telas e regras de segurança]
    service --> ai[IA, opcional]
    service --> contacts[Contatos do iCloud, opcional]
    core --> device[iPhone no cabo USB]
    core --> simulator[iPhone simulado]
```

Só o núcleo libera uma mudança no iPhone, e só depois das conferências e do seu sim. O iPhone simulado responde e falha como um de verdade, então quase tudo pode ser feito e testado sem um aparelho.

Feito com [Rust](https://www.rust-lang.org), [Tauri 2](https://v2.tauri.app), [React](https://react.dev) e [idevice](https://github.com/jkcoxson/idevice), a biblioteca que conversa com o iPhone. Saiba mais em [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Contribuir

O Griddo melhora a cada iPhone, sistema e idioma que conhece. Não é preciso saber Rust para ajudar:

| Você tem | Você pode |
|---|---|
| Dez minutos | Experimentar a demonstração e [contar o que confundiu](https://github.com/jarbas-martinho/griddo/issues/new/choose) |
| Um iPhone e um cabo | Rodar o [teste que só lê](CONTRIBUTING.md#test-with-your-iphone) e contar o modelo e a versão do iOS |
| Uma chave de IA | Contar como foi uma sugestão com o seu provedor |
| Um leitor de tela, ou Linux com Wayland | Percorrer o programa e relatar o que atrapalha |
| React ou Rust | Escolher algo do [planejamento](docs/ROADMAP.md) e abrir um pull request |

Comece pelo [CONTRIBUTING.md](CONTRIBUTING.md) (em inglês). Relatos e pull requests podem ser em português ou em inglês. Se gostou da ideia, uma estrela ajuda outras pessoas a encontrar o projeto.

## Autor

Criado e mantido por **Jarbas Martinho** ([@jarbas-martinho](https://github.com/jarbas-martinho)), com a ajuda de [quem contribui](https://github.com/jarbas-martinho/griddo/graphs/contributors).

## Licença

[MIT](LICENSE). As bibliotecas, a fonte e os ícones seguem as próprias licenças, que o programa mostra em **Ajustes**.

O Griddo é um projeto independente, sem ligação com a Apple nem aprovação dela. iPhone, iOS e macOS são marcas da Apple Inc.
