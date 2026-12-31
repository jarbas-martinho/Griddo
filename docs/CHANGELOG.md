# Registro de mudanças

As versões seguem o [versionamento semântico](https://semver.org/lang/pt-BR/). O número é escrito uma vez, em `Cargo.toml`: a janela, os instaladores e a tela de ajustes mostram o mesmo valor. `node scripts/check-versions.mjs` confere se ele é o mais novo desta lista.

## [Próxima versão]

### O que ela faz

- **Widgets do Claude.** Em "Telas", "Criar com Claude" monta o texto do pedido, com modelos prontos, e a pessoa o cola na conversa dela. Depois que ela põe o widget no iPhone, o Griddo o encontra e o destaca, sem perder o que já estava no desenho.
- **Widgets um por um.** Uma lista mostra todos, com os que estão em pilhas, e cada um pode ter um apelido, que fica só no computador. Depois de gravar, o Griddo diz o que aconteceu com cada um, e o que ele não consegue confirmar aparece assim.
- **Fotos.** Uma seção nova lê as fotos e os vídeos quando a pessoa pede: filtros, arquivos idênticos, vídeos grandes, prints e prévias. Os originais escolhidos vão para uma pasta, e cada cópia é lida de volta e comparada. Nada é apagado nem gravado no iPhone.
- **Saúde.** Outra seção mostra bateria, espaço e quanto cada app ocupa, e compara com a última vez. O histórico no computador começa desligado, e a pessoa pode apagá-lo.
- **Ajustes novos** para as fotos e para a saúde.
- **Pilha que perde um widget.** A conferência depois de gravar agora avisa também quando uma pilha de três ou mais perde um.
- **Widget que mudou depois do sim.** Se um widget passa a mostrar outra coisa depois que a pessoa aprovou, a gravação para e pede outra revisão.

### O que ainda não foi provado

- Os widgets do Claude, as fotos e a saúde só foram testados com o iPhone simulado. O [planejamento](ROADMAP.md#widgets-fotos-e-saúde-o-que-falta-conferir) diz o que conferir em um de verdade.
- Empilhar, reordenar, separar e duplicar widgets só funciona no iPhone inventado.
- Ciclos, temperatura e capacidade da bateria aparecem como não validados em um iPhone real.

### Para quem desenvolve

- **Partes novas:** `crates/media`, para as fotos, e em `crates/core` os arquivos `widget.rs`, `nickname.rs`, `stack.rs` e `health.rs`.
- O teste da gravação que aceitava uma pilha menor depois do sim deu lugar a um que exige a recusa.
- **Um site para apresentar o Griddo**, em `site`, em português e inglês, com uma demonstração que se arrasta, o vídeo, a parte de contatos e os instaladores de cada sistema. Fica no Cloudflare. Os textos, os endereços e a versão dos instaladores ficam em arquivos próprios.

## [0.2.0] - 2026-12-26

Os contatos do iCloud chegam ao programa. Ela ainda é uma versão de teste, e o que já se fazia com as telas do iPhone continua igual.

### O que ela faz

- **Contatos.** Um lugar novo, à parte das etapas do cabo, arruma os contatos do iCloud. A pessoa entra com uma senha de app, que pode ficar no cofre do sistema, e o iPhone recebe a mudança pela própria conta.
- **Sugestões de contatos.** O Griddo aponta o código do país, o nono dígito e o DDD que faltam, letras e espaços fora do lugar e a empresa escrita no nome ou no sobrenome. Os grupos começam fechados, e os palpites, desmarcados. Quem pode estar repetido é só mostrado, lado a lado.
- **Editar um contato inteiro.** Nome, empresa, telefones, e-mails, endereços, páginas, datas, pessoas próximas, redes sociais, mensagens e anotações, com o que muda sempre à vista. Um clique passa o que está no nome para a empresa. Vários contatos podem receber a mesma empresa de uma vez.
- **Empresas com IA.** Só quando a pessoa pede, e depois de ver a lista do que vai. Vão nome, sobrenome e cargo, e mais nada. Um modelo que se sabe que guarda o que recebe é recusado. A IA só dá palpites.
- **Gravar e desfazer contatos.** Depois do sim e de uma cópia, os contatos vão um por vez, nunca por cima do que mudou no iPhone. O Griddo lê a conta de novo e diz o que aconteceu com cada um. Qualquer cópia pode voltar.
- **Ajustes dos contatos.** País e DDD dos telefones, modelo para nomes de pessoas e, em "Avançado", outro servidor, esperas e quantos contatos ler por vez.

### Para quem desenvolve

- **Partes novas.** `crates/contacts` tem as regras dos cartões, `crates/contacts-icloud` conversa com a conta e `crates/service` oferece os pedidos. O `simulator` tem uma conta inventada, com defeitos à escolha, usada nos testes e no servidor de desenvolvimento.
- O teste `write-test`, no terminal, faz o caminho inteiro em um contato inventado. Agora ele preenche um de cada campo.
- O `diagnosis` separa os telefones que só não têm o +55 dos que não têm o nono dígito.
- Um teste de conexão com o iCloud, no terminal, que só mostra quantidades: `docker compose run --rm --build contacts`. Uma pessoa o usou com a própria conta: ele conectou, contou e leu os cartões, sem encontrar um que não entendesse.

### O que ainda não foi provado

- Uma pessoa gravou e desfez, no iCloud de verdade e pelo terminal, um contato inventado com um de cada campo. As telas dos contatos só foram testadas com uma conta simulada.
- Falta gravar muitos contatos seguidos em uma conta de verdade, e ver o que ela responde quando um contato muda no meio.
- A busca de empresas com IA só foi testada com um servidor que imita um provedor.
- O que faltava provar na [0.1.0](#010---2026-12-25) continua faltando, inclusive a remoção de apps em um iPhone real.

## [0.1.0] - 2026-12-25

Primeira versão, publicada como teste. Os instaladores estão na [página de versões](https://github.com/jarbas-martinho/Griddo/releases).

### O que ela faz

- **Conectar.** Encontra o iPhone no cabo, diz o que falta (plugar, desbloquear, confiar) e lê telas, apps, bateria e espaço livre. Se o cabo sai e volta, continua de onde estava, avisa antes que outro iPhone tome o lugar do que já foi feito e, em qualquer etapa, diz o que falta no iPhone do cabo. Sem iPhone, há um de demonstração.
- **Cópia.** Guarda as telas em um arquivo quando as lê e elas estão diferentes da última cópia: ao conectar, ao gravar e ao remover apps. Nunca escreve por cima de uma cópia antiga. Também recebe cópias feitas por outros programas, em `.plist` de texto (XML) de até 4 MB.
- **Uso.** Lê os prints da tela Armazenamento do iPhone com a IA de cada pessoa, ou recebe as respostas sem print. Os prints tirados com essa etapa aberta aparecem sozinhos, pelo cabo, e também dá para soltar ou escolher arquivos. O que a pessoa responde vale mais que o print, e dá para corrigir depois.
- **Limpeza.** Mostra os apps parados com nome, tamanho e último uso. Apps reconhecidos como de banco, senha, documento, saúde, mensagem, foto, vídeo ou nota nunca são sugeridos. Um app sem data, ou que a pessoa disse usar, começa desmarcado, e o que tem widget nas telas vem assinalado. Diz quando falta medir os dados de algum app, porque o total pode ser maior. Só remove com confirmação, um por vez, e diz no fim o que saiu, o que ficou e por quê.
- **Telas.** Arrastar e soltar entre telas, pastas e barra de baixo, com desfazer e refazer. Um lugar que não aceita o app diz por quê. Se algo muda no iPhone no meio do caminho, o desenho continua, até o lugar de uma pilha que ficou com um widget só. Três sugestões prontas (rotina, assunto e poucas telas) feitas por regras no próprio computador, ou pela IA com a chave de cada pessoa.
- **Gravar.** Mostra tudo o que muda, guarda uma cópia se a última não for igual, grava, lê de novo e compara. Avisa o que o iPhone fez por conta própria: apps que voltaram da Biblioteca, widgets que mudaram de lugar ou perderam os ajustes. Se ele não aceita as telas novas, o desenho continua como estava, com o desfazer. Se a conexão cai no meio, só lê e compara, e o aviso do que o iPhone fez vem do mesmo jeito. Gravar de novo pede outro sim. Um widget que sumiu das telas é dito pelo nome, com o caminho para pôr de volta no iPhone.
- **Restaurar.** Leva uma cópia para o desenho, sem os apps que já saíram do iPhone, e passa pela mesma revisão antes de gravar. Diz antes o que a cópia não traz de volta.
- **Ajustes e ajuda.** Português do Brasil e inglês dos Estados Unidos, claro e escuro, menos movimento, o que proteger, quanto esperar pelo iPhone, qual IA usar e quanto ela pensa. Um ajuste do cabo já vale para o iPhone aberto, e as sugestões por regras podem manter as pastas do desenho. Uma chave nova só fica no lugar da antiga se passar no teste.
- **Acessibilidade.** Tudo o que se faz com o mouse também se faz pelo teclado, com o lugar dele sempre à vista, e as setas para cima e para baixo andam uma linha, mesmo com widgets na tela. A interface segue o alto contraste e o menos movimento do sistema, e diz a quem usa leitor de tela o que muda e o que saiu de cada espera. Um clique duplo vale por um.

### Para quem desenvolve

- iPhone simulado que responde e falha como um de verdade, usado nos testes, na demonstração e no servidor de desenvolvimento.
- Interface no navegador com `docker compose up --build`, sem instalar Rust nem Node.
- Conferência automática em Windows, Linux e macOS, que também percorre a interface no Chromium e no WebKit e instala e abre o programa em cada sistema. No Windows e no macOS, percorre também a janela instalada, do conectar ao restaurar. Uma tag `v*` cria o rascunho da versão, com os instaladores.
- README em inglês e em português, guia para contribuir e formulários para relatar um defeito, uma ideia ou um teste.
- Licença MIT. As das bibliotecas, da fonte e dos ícones vão dentro do programa, juntadas a cada montagem, e aparecem no fim dos ajustes. O `.AppImage` leva também as das bibliotecas do sistema que carrega.
- Os testes da interface acusam um texto ou um estilo que nada usa.

### O que ainda não foi provado

- A leitura, a gravação e a restauração foram testadas em um iPhone com iOS 27.3 no Windows 11. Nele, a etapa "Uso" também mostrou sozinha os prints novos, e nenhum antigo. A remoção de apps e o primeiro "Confiar neste computador?" feito pelo próprio Griddo só foram testados no iPhone simulado.
- Com o ChatGPT (OpenAI), uma pessoa usou a própria chave: a IA leu os prints e sugeriu as telas. Os outros provedores só foram testados com servidores que os imitam.
- Nada está assinado: o Windows e o macOS avisam que o programa é de origem desconhecida.
- Ninguém usou o programa com um leitor de tela. O alto contraste só foi visto no Chromium, que imita o do Windows.
- Uma pessoa usou a janela, no Windows 11 e com um iPhone real. No Linux e no macOS, só um roteiro automático percorreu o caminho inteiro, com o iPhone simulado.
