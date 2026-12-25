# Registro de mudanças

As versões seguem o [versionamento semântico](https://semver.org/lang/pt-BR/). O número é escrito uma vez, em `Cargo.toml`: a janela, os instaladores e a tela de ajustes mostram o mesmo valor. `node scripts/check-versions.mjs` confere se ele é o mais novo desta lista.

## [0.1.0] - 2026-12-24

Primeira versão. Ainda não há instalador publicado.

### O que ela faz

- **Conectar.** Encontra o iPhone no cabo, diz o que falta (plugar, desbloquear, confiar) e lê telas, apps, bateria e espaço livre. Se o cabo sai e volta, continua de onde estava. Sem iPhone, há um de demonstração.
- **Cópia.** Guarda as telas em um arquivo quando as lê e elas estão diferentes da última cópia: ao conectar, ao gravar e ao remover apps. Nunca escreve por cima de uma cópia antiga. Também recebe cópias feitas por outros programas, em `.plist` de texto (XML) de até 4 MB.
- **Uso.** Lê os prints da tela Armazenamento do iPhone com a IA de cada pessoa, ou recebe as respostas sem print.
- **Limpeza.** Mostra os apps parados com nome, tamanho e último uso. Apps reconhecidos como de banco, senha, documento, saúde, mensagem, foto, vídeo ou nota nunca são sugeridos. Só remove com confirmação, um por vez, e confere no fim o que saiu.
- **Telas.** Arrastar e soltar entre telas, pastas e barra de baixo, com desfazer e refazer. Três sugestões prontas (rotina, assunto e poucas telas) feitas por regras no próprio computador, ou pela IA com a chave de cada pessoa.
- **Gravar.** Mostra tudo o que muda, guarda uma cópia se a última não for igual, grava, lê de novo e compara. Avisa o que o iPhone fez por conta própria: apps que voltaram da Biblioteca, widgets que mudaram de lugar ou perderam os ajustes.
- **Restaurar.** Leva uma cópia para o desenho, sem os apps que já saíram do iPhone, e passa pela mesma revisão antes de gravar.
- **Ajustes e ajuda.** Português do Brasil e inglês dos Estados Unidos, claro e escuro, menos movimento, o que proteger, quanto esperar pelo iPhone e qual IA usar.

### Para quem desenvolve

- iPhone simulado que responde e falha como um de verdade, usado nos testes, na demonstração e no servidor de desenvolvimento.
- Interface no navegador com `docker compose up --build`, sem instalar Rust nem Node.
- Conferência automática em Windows, Linux e macOS, que também percorre a interface no Chromium e no WebKit e instala e abre o programa em cada sistema. Uma tag `v*` cria o rascunho da versão, com os instaladores.
- As licenças das bibliotecas, da fonte e dos ícones vão dentro do programa, juntadas a cada montagem.

### O que ainda não foi provado

- A leitura e a gravação foram testadas em um iPhone com iOS 27.3 no Windows 11. A remoção de apps e o primeiro "Confiar neste computador?" feito pelo próprio Griddo só foram testados no iPhone simulado.
- A IA só foi testada com servidores que imitam os provedores. Falta uma conversa de verdade com cada um.
- Nada está assinado: o Windows e o macOS avisam que o programa é de origem desconhecida.
- Ninguém usou a janela no Windows nem no macOS. Sabe-se só que o programa instalado abre nos dois, em computadores do GitHub e sem iPhone.
