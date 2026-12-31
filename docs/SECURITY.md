# Segurança e dados pessoais

Tudo o que o Griddo lê do iPhone fica no computador da pessoa. O projeto não tem servidor, não coleta estatísticas e não recebe nenhum dado. Há duas saídas, as duas opcionais: a IA, com o provedor que a pessoa escolheu e só quando ela pede, e a conta do iCloud, se ela entrar para arrumar os [contatos](#contatos).

Para contar uma falha de segurança, vá direto a [Como relatar uma falha](#como-relatar-uma-falha).

## O que o Griddo lê e guarda

| Dado | Para que serve | Onde fica | Até quando |
|---|---|---|---|
| Nome, modelo e versão do iPhone | Mostrar qual aparelho está no cabo | Memória e ficha de cada cópia | A pessoa apagar a cópia |
| Identificador do iPhone (UDID) | Conferir que é o mesmo aparelho e separar as cópias | Memória. Na pasta do Griddo, só um resumo, no nome da pasta das cópias. O serviço USB do sistema guarda o identificador inteiro, no registro de confiança | A pessoa apagar a pasta e desfazer a confiança |
| Chaves de pareamento, criadas no primeiro "Confiar neste computador?" | Provar ao iPhone que ele confia neste computador | Registro de confiança, no serviço USB do sistema | A pessoa desfazer a confiança |
| Bateria, espaço e se a tela está bloqueada | Mostrar o estado do aparelho | Memória | Fechar o programa |
| Telas, pastas e widgets | Organizar, comparar e restaurar | Memória e cópias | A pessoa apagar a cópia |
| Apps instalados, versões, tamanhos e gênero | Sugerir limpeza e assuntos | Memória | Fechar o programa |
| Ícones | Desenhar as telas | Memória | Fechar o programa |
| Último uso de cada app | Sugerir a limpeza | Memória | Fechar o programa |
| Prints da tela "Armazenamento do iPhone" | Ler o último uso com a IA | Memória | Fechar o programa |
| Nomes dos arquivos PNG das Fotos | Saber quais prints são novos | Memória | Fechar o programa |
| Retrato da primeira tela | Comparar o resultado depois de gravar | Memória | Sair do resultado |
| Nomes, datas, tipos, tamanhos e miniaturas das fotos e dos vídeos | Mostrar, filtrar e achar os idênticos | Memória | Abrir outro iPhone ou fechar o programa |
| Originais exportados | Levar cópias para o computador | A pasta que a pessoa escolheu | A pessoa apagar |
| O que a pessoa escolheu nos widgets | Conferir se continua depois de gravar | Memória e cópias das telas. Nunca chega à interface | A pessoa apagar a cópia |
| Apelidos dos widgets | Reconhecer dois parecidos | `widgets/`, com o apelido e resumos | A pessoa tirar o apelido |
| Espaço e tamanho dos apps em cada data | Mostrar o que cresceu | Memória ou, se a pessoa ligar, `health/` | Fechar o programa, ou o prazo escolhido |
| O que a pessoa escreve para a IA | Montar a sugestão | Memória | Fechar o programa |
| Ajustes, com os apps e as palavras que a pessoa protegeu | Repetir as escolhas dela | `settings.json` | A pessoa apagar |
| Chaves de IA | Falar com o provedor | Cofre de senhas do sistema ou memória | A pessoa remover a chave |
| Contatos do iCloud | Sugerir, editar e comparar | Memória | A pessoa sair da conta ou fechar o programa |
| Contatos que iam mudar, como estavam | Desfazer | Cópias em `contacts/`, sem senha | A pessoa apagar a cópia |
| E-mail e senha de app dos contatos | Entrar na conta | Cofre de senhas do sistema ou memória | A pessoa sair da conta |

O que fica na memória sobre um iPhone também some quando outro é aberto.

Com a etapa "Uso" aberta, o Griddo olha a lista das Fotos do iPhone para pegar os prints novos. Os arquivos que já estavam lá não são abertos. Dos que chegam depois, ele abre só os PNG e descarta o que não for um print. Nada nas Fotos é criado, mudado ou apagado. A seção "Fotos" é outra coisa, e só lê quando a pessoa aperta "Analisar mídias disponíveis pelo cabo". Um print pego assim fica na memória, aparece na tela para a pessoa tirar se quiser, e só vai para a IA com o clique em "Ler". Um ajuste em "Avançado" desliga isso, e a demonstração não procura nada.

As cópias não são cifradas. Elas têm o nome do iPhone, os apps e os sites das telas e o que foi escolhido em alguns widgets. O Griddo nunca apaga nem substitui nenhuma. No Linux e no macOS, só a conta da pessoa abre a pasta e os arquivos. No Windows, vale a permissão da pasta de dados da conta. Em uma empresa, nem a pasta nem a chave de IA vão junto quando a pessoa entra em outro computador. A demonstração também deixa cópias ali, de um iPhone inventado. O caminho em cada sistema está em [DEPLOYMENT.md](DEPLOYMENT.md#pastas-e-arquivos).

O campo `iTunesMetadata`, que o iPhone manda com cada app, traz também dados da conta Apple. O núcleo lê só os números de gênero e descarta o resto na leitura.

## O que vai para a IA

Nada é enviado sem um clique: "Montar sugestão", "Ler", na leitura dos prints, ou "Enviar", na busca de empresas nos contatos. O teste da chave só pergunta ao provedor quais modelos existem. Com "Regras simples", nada sai do computador.

| Pedido | O que vai |
|---|---|
| Sugestão das telas | Nome, tipo e assunto de cada item, os nomes das pastas, como as telas estão, os limites do aparelho, as escolhas de como organizar, os itens da barra, os de todo dia e os do trabalho, e o que a pessoa escreveu no pedido e em "Com o que você trabalha?" |
| Leitura dos prints | Os prints, os nomes dos apps instalados e a data de hoje |
| "Criar com Claude" | Nada sai pelo Griddo. A pessoa copia o texto e cola na conversa dela, em claude.ai. O texto só tem o que ela escolheu e escreveu ali |
| Empresas nos nomes dos contatos | Nome, sobrenome e cargo de quem não tem empresa nem uma sugestão dela. O que está em [Contatos](#contatos) |

Nunca vão fotos, vídeos nem os dados deles, as medições da saúde, os widgets e os apelidos, os identificadores dos apps (`bundle id`), as datas de último uso já lidas, o UDID, o nome do iPhone, a conta Apple nem o retrato da primeira tela. Quando o iPhone não informa o nome de um app, vai no lugar só o fim do identificador, como `tradutor` em `com.example.tradutor`. Um print mostra o que a pessoa fotografou: datas, tamanhos e o que mais estiver na imagem.

Antes de pedir uma sugestão, "O que é enviado?" e depois "Ler o texto inteiro" mostram as instruções e tudo o que vai sobre o iPhone, sem enviar nada. Só ficam de fora os detalhes técnicos do pedido, como o formato da resposta e o sistema operacional. Na leitura dos prints não há essa prévia, mas a tela avisa que os nomes dos apps vão junto. Os prints são redesenhados antes de sair, no máximo do tamanho escolhido nos ajustes, o que também tira os metadados da imagem.

O provedor pode guardar o que recebe, pelas regras dele. O modelo inicial do Claude exige retenção de 30 dias. Para nada sair do computador, use as regras simples ou um modelo local. Os provedores e os endereços estão em [INTEGRATIONS.md](INTEGRATIONS.md#provedores-de-ia).

A resposta da IA só muda o desenho na tela do computador, traz datas de último uso, que a pessoa confere antes de o Griddo usá-las na limpeza, ou aponta empresas em nomes, que chegam desmarcadas. Ela não grava nem remove nada.

## Contatos

Contatos são dados de outras pessoas, que não escolheram estar ali. Por isso o cuidado é maior. Nada disto acontece se a pessoa não entrar em uma conta.

**A senha**

- É uma senha de app, que a pessoa cria em [account.apple.com](https://account.apple.com) só para o Griddo e cancela quando quiser. O que não tem o formato de uma, como a senha principal da conta Apple, é recusado antes de sair do computador.
- Ela só vai para os servidores do iCloud, ou para o servidor que a pessoa escreveu nos ajustes, sempre por `https`.
- Com "Lembrar neste computador", ela e o e-mail ficam juntos no cofre de senhas do sistema, e só depois de a conta a aceitar. Sem isso, valem até o programa fechar. "Sair da conta" apaga os dois.

**Os contatos**

- Ficam na memória enquanto a conta está aberta. As sugestões são feitas no próprio computador.
- Nada é gravado sem a revisão e o sim da pessoa. O Griddo não cria, não junta e não apaga contatos, não muda foto nem listas e não grava por cima do que mudou em outro lugar.
- Toda gravação vem depois de uma cópia dos contatos que vão mudar. **Essa cópia é um arquivo comum, sem senha**, com nomes, telefones e o que mais o contato tiver. Só o usuário do computador a abre no Linux e no macOS. No Windows valem as permissões da pasta. O nome da pasta não mostra o e-mail da conta, e o Griddo nunca apaga uma cópia.

**A IA**

- Só entra se a pessoa apertar "Procurar mais com IA" e depois "Enviar". Antes do envio, a janela mostra todos os nomes que vão e o pedido inteiro.
- Vão o nome, o sobrenome e o cargo dos contatos sem empresa em que as regras também não acharam uma, e uma lista de nomes é um dado pessoal. Não vão telefones, e-mails, endereços, anotações, fotos nem os dados da conta. O contato da própria pessoa, se não tiver empresa, vai como os outros.
- Os modelos que se sabe que guardam o que recebem são recusados. No OpenRouter, o pedido exige um provedor que não retenha nem use os dados. Nos outros, vale a regra de cada empresa, que pode guardar o pedido por algum tempo. Um modelo local não envia nada para fora.

**O que não vaza por engano**

- Os tipos que levam cartões, e-mail e senha não mostram o conteúdo em uma mensagem de erro nem no log.
- Arquivos `.vcf` ficam fora do repositório e das imagens do Docker, menos o de contatos inventados do simulador.

Os [testes no terminal](DEPLOYMENT.md#testar-a-conexão-com-os-contatos) seguem as mesmas regras. Os comuns não gravam nada e só mostram quantidades. `write-test` só mexe em um contato inventado, chamado "griddo teste", e foi feito para uma conta de testes. Depois deles, cancele a senha de app.

## Chaves de IA

- Com "Guardar a chave neste computador", a chave fica no cofre de senhas do sistema: Gerenciador de Credenciais (Windows), Chaves (macOS) ou Secret Service (Linux).
- Sem essa opção, ou quando o cofre não responde, a chave fica na memória até o programa fechar.
- A chave não é escrita nos ajustes, no log nem em mensagens de erro. A interface só fica sabendo se há uma.
- A chave de "Outro endereço" pertence ao endereço em que foi digitada. Um endereço novo começa sem chave, para que ela não vá parar em outro servidor.
- Um endereço sem `https` só é aceito neste computador ou na rede local. Redirecionamentos não são seguidos, porque levariam o pedido a um lugar que ninguém escolheu.

## Log

O log ajuda a entender um erro. São no máximo dois arquivos de até 1 MB, o atual e o anterior.

| Tem | Não tem |
|---|---|
| Versão do Griddo e sistema | Identificador ou nome do iPhone, contatos, e-mail ou senha |
| Nome dos pedidos que falharam e a hora em que a busca por iPhones deu um resultado diferente | Nomes de apps |
| Códigos de erro e avisos | Chaves, conteúdo das telas e o que foi escolhido nos widgets |
| | Nomes, pastas e conteúdo de fotos, a pasta da exportação e o texto do pedido ao Claude |

Só as partes do próprio Griddo escrevem mensagens comuns. As bibliotecas escrevem apenas avisos e erros, porque a `idevice` põe as chaves de pareamento nos registros de `debug`. Da parte dela que lista os apps entram só os erros: ela dá um aviso no fim de cada resposta, mesmo quando tudo deu certo. O teste `apps/desktop/src-tauri/tests/logs.rs` confere essa regra.

## O que protege o iPhone

**Gravação.** Só o núcleo (`crates/core`) cria a autorização que o cabo aceita.

1. A pessoa aprova uma proposta identificada por uma impressão digital do antes e do depois. Se o desenho muda, a aprovação deixa de valer.
2. O Griddo lê o iPhone de novo. Se um app entrou ou saiu, ele para.
3. Uma cópia das telas é guardada. Sem ela, nada é gravado.
4. O pedido é enviado uma única vez. Ele pode ter chegado mesmo sem resposta, então nada é repetido às cegas.
5. O Griddo lê outra vez, compara e mostra o que ficou diferente.

**Remoção.** Remover um app apaga os dados dele, e não há volta. Por isso:

- só entram apps que a pessoa instalou, nunca os do iOS;
- apps de banco, senha, documento, saúde, mensagem, foto, vídeo e nota nunca são sugeridos, e essa proteção não pode ser desligada. O Griddo os reconhece pelo identificador, pelo nome ou pelo gênero na App Store. Ficam de fora os jogos e alguns apps conhecidos que guardam o conteúdo na internet, como Instagram, YouTube e Facebook. Um app que ele não reconhece também pode aparecer na lista, por isso a pessoa confere cada um. Ela pode proteger outros nos ajustes, ou incluir um protegido por conta própria: a última pergunta, antes do sim, cita cada protegido pelo nome;
- a lista aprovada vale uma vez, e uma cópia das telas é guardada antes;
- os apps saem um por vez. Se o iPhone recusa um, os outros seguem. Qualquer outro erro para tudo;
- no fim, a lista de apps é lida de novo. O que não pôde ser confirmado aparece como desconhecido.

A cópia guarda as telas, não os apps nem os dados deles. A remoção só foi testada no iPhone simulado. As etapas completas estão em [ARCHITECTURE.md](ARCHITECTURE.md#do-arrasto-à-gravação).

**Fotos.** O Griddo só lê. A conversa com o iPhone não tem um pedido que grave ou apague nas Fotos, e a tela não oferece exclusão. Caminhos fora da lista e atalhos são recusados. Na exportação, nada no computador é trocado: um arquivo com o mesmo nome faz a cópia ganhar um número, e uma cópia só conta depois de ser lida do disco e comparada com o original.

**Pilhas e cópias de widgets.** São um teste, só no iPhone simulado. Um iPhone real responde que não aceita, e isso é decidido no Rust, não na tela.

**Diagnóstico da bateria.** O serviço do iPhone que informa ciclos e temperatura também sabe reiniciar e desligar o aparelho. O Griddo só tem a pergunta sobre a bateria, em um teste que a pessoa roda, e não mostra a resposta enquanto ninguém a comparou com os Ajustes.

## O que protege o programa

**Janela.** A página não acessa a internet: a política de conteúdo (CSP) só a deixa falar com o próprio programa. Ela tem sete comandos, e nenhum recebe um caminho ou um endereço para abrir. A pasta da exportação é escolhida na janela do sistema, e a página só fica sabendo qual foi. Só uma cópia do Griddo roda por vez.

**Arquivos trazidos pela pessoa.** Uma cópia vinda de fora precisa ser uma lista de propriedades em XML de poucos megabytes. As binárias são recusadas.

**Servidor de desenvolvimento.** Ele só conhece iPhones e contatos inventados e, no uso comum, só atende este computador. Também recusa pedidos em que o `Host` não é `localhost` nem um endereço numérico. Sem isso, um site aberto no navegador poderia alcançá-lo por um nome que aponta para o computador (DNS rebinding).

**Dependências.** `cargo audit` e `npm audit` rodam toda semana. Dois avisos conhecidos são aceitos em `.cargo/audit.toml`: uma falha ainda sem correção e uma biblioteca sem manutenção. Os dois vêm da `idevice`, a biblioteca que fala com o iPhone:

| Aviso | O que é | Por que é aceito |
|---|---|---|
| `RUSTSEC-2023-0071` | O tempo de uma operação da `rsa` 0.9 pode revelar a chave privada | A `rsa` só cria e assina as chaves de pareamento, no próprio computador. Não há correção na versão que a `idevice` usa |
| `RUSTSEC-2026-0543` | A `chrono` não tem mais manutenção | O próprio Griddo usa a biblioteca `time` |

**Instaladores.** Nenhum tem assinatura de um editor reconhecido. O arquivo `SHA256SUMS.txt` de cada versão mostra se o download chegou inteiro, mas não prova quem o fez: ele fica no mesmo lugar que os instaladores. Baixe só da página de versões do projeto no GitHub.

## Os direitos da pessoa

A LGPD dá à pessoa o direito de ver, corrigir, levar e apagar os próprios dados. Aqui ela faz isso sozinha, porque tudo está no computador dela. As cópias são arquivos de texto e abrem fora do Griddo. Sobre o que já foi enviado a uma IA, o pedido deve ser feito ao provedor.

Para apagar tudo:

1. Em "Ajustes", na parte "Sugestão por IA", abra a janela da chave com "Trocar" ou "Adicionar chave". Escolha nela cada provedor que você usou e aperte "Remover chave". O botão remove a chave do endereço atual. Se você usou "Outro endereço" com mais de um, apague as outras no cofre de senhas:
   - **Windows:** o nome da entrada termina em `.Griddo`, como `ai:other@https://ia.example.com.Griddo`.
   - **macOS:** procure o serviço `Griddo`.
   - **Linux:** ela costuma aparecer como `keyring:ai:other@https://ia.example.com@Griddo`.

   Desinstalar o programa não apaga as chaves.
2. Em "Contatos", aperte "Sair da conta", que apaga a senha de app deste computador, e cancele essa senha em [account.apple.com](https://account.apple.com). No cofre, a entrada dela começa com `contacts:`.
3. Feche o Griddo e apague as [pastas de dados e de log](DEPLOYMENT.md#pastas-e-arquivos). As cópias das telas e as dos contatos, os apelidos dos widgets e o histórico da saúde vão junto. O histórico também se apaga sozinho, na seção "Saúde". Os originais exportados ficam na pasta que você escolheu.
4. Se quiser, desfaça a confiança entre o iPhone e o computador. Esse registro é do serviço USB do sistema. No Windows e no macOS, esse serviço é o da Apple, e o app dela usa o mesmo registro: sem ele, o iPhone volta a perguntar "Confiar neste computador?" também para esse app. O Griddo não o apaga.

## Como relatar uma falha

No repositório do GitHub, abra a aba "Security" e escolha "Report a vulnerability". O relato fica privado. Se o botão não aparecer, abra uma issue que diga só que há uma falha e peça um contato, sem contar como ela funciona.

Diga a versão do Griddo, o sistema e os passos para repetir o problema. Não ponha dados de um iPhone em uma issue pública: cópias, prints, lista de apps e identificadores são dados pessoais. O [iPhone simulado](DEPLOYMENT.md#no-navegador-com-docker) costuma bastar para mostrar uma falha.
