# Griddo

Organiza as telas do iPhone pelo computador, com o cabo USB. O Griddo lê as telas, guarda uma cópia, ajuda a tirar os apps sem uso, monta um desenho novo e só grava no iPhone depois do seu sim. É feito para Windows, Linux e macOS, em português e em inglês.

> Em desenvolvimento. Ainda não há instalador publicado. A versão e o que ela faz estão no [registro de mudanças](docs/CHANGELOG.md).

*[In English](#in-english)*

![A etapa Telas, com duas telas de um iPhone inventado, a barra de baixo e as formas de pedir uma sugestão](docs/images/telas.webp)

## O que ele faz

1. **Conectar.** Encontra o iPhone no cabo e diz o que falta: plugar, desbloquear ou confiar no computador.
2. **Copiar.** Guarda as telas em um arquivo antes de qualquer mudança, sem nunca escrever por cima de uma cópia antiga.
3. **Entender o uso.** O iPhone não conta ao computador quando cada app foi aberto. O Griddo lê isso nos seus prints de "Armazenamento do iPhone", com IA, ou nas suas respostas, sem ela.
4. **Limpar.** Mostra os apps parados, com tamanho e último uso. Apps que ele reconhece como de banco, senha, documento, saúde, mensagem, foto, vídeo ou nota não são sugeridos, e você pode proteger outros.
5. **Organizar.** Arraste e solte entre telas, pastas e a barra de baixo. Ou peça uma sugestão: por regras, no próprio computador, ou por IA, com a sua chave.
6. **Gravar.** Mostra tudo o que vai mudar, espera o seu sim, grava, lê de novo e compara.
7. **Restaurar.** Traz uma cópia de volta, pelo mesmo caminho e com a mesma revisão.

## O que ele não faz

- Não troca o papel de parede, não cria widgets, não muda ajustes do iPhone e não apaga dados de dentro dos apps. A ajuda do programa mostra como fazer cada um no iPhone.
- Não traz um app de volta. Remover um app apaga também os dados dele, e isso não tem volta: a cópia guarda as telas, não os apps nem os dados deles. Antes de remover apps, faça um backup do iPhone.

## Os seus dados

Sem a IA, tudo o que o Griddo lê fica no seu computador. O projeto não tem servidor e não coleta nada. A IA é opcional: você escolhe o provedor e usa a sua chave. Quando você a usa, os nomes dos apps, a arrumação das telas e os prints que você escolher vão para esse provedor. Antes de pedir uma sugestão, dá para ler o texto inteiro que será enviado. Os detalhes estão em [docs/SECURITY.md](docs/SECURITY.md).

## Experimentar sem iPhone

Com o Docker, sem instalar mais nada:

```sh
docker compose up --build
```

Abra http://127.0.0.1:5173. Os iPhones são inventados e nada sai do lugar no seu.

Para abrir a janela de verdade, com o iPhone no cabo, veja [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md).

## O que já foi testado

| Parte | Onde |
|---|---|
| Ler, gravar e restaurar as telas | iPhone com iOS 27.3, no Windows 11, sem a janela do programa |
| A janela do programa | No Linux e no Windows, do conectar ao restaurar, por um roteiro automático e com o iPhone simulado. No macOS, só se sabe que o programa instalado abre |
| Remover apps e o primeiro "Confiar neste computador?" | Só no iPhone simulado |
| Sugestão e leitura de prints por IA | Só com servidores que imitam os provedores |

O que falta está em [docs/ROADMAP.md](docs/ROADMAP.md).

## Para quem desenvolve

O programa é feito em Rust, com uma janela Tauri 2 e uma interface em React. Comece pelo [índice dos documentos](docs/README.md). As regras para mudar o código estão em [CLAUDE.md](CLAUDE.md), que vale para pessoas e para assistentes.

## Licença

[MIT](LICENSE): qualquer pessoa pode usar, mudar e distribuir o Griddo, desde que mantenha o aviso de autoria e a licença. As bibliotecas, a fonte e os ícones que ele usa seguem as próprias licenças, que o programa mostra em **Ajustes > Licenças das bibliotecas**.

## In English

Griddo organizes your iPhone home screens from a computer, over USB. It reads the screens, saves a copy, helps you find unused apps, builds a new layout (by hand, by simple rules or with your own AI key) and writes it only after you approve every change. It is built for Windows, Linux and macOS, in English and Brazilian Portuguese.

It is under development and has no release yet. To try it with a made-up iPhone, run `docker compose up --build` and open http://127.0.0.1:5173. The documents are in Portuguese. Code, comments and commits are in English. The license is [MIT](LICENSE).
