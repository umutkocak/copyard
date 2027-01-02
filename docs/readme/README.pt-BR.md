<div align="center">

<img src="../../crates/copyard/assets/app/copyard-256.png" width="112" alt="O logotipo do Copyard, um bolso jeans com clipes dentro">

# Copyard

**Gerenciador de área de transferência para o seu computador e o seu celular, com IA local, um servidor MCP e capturas de tela.**<br>
Gratuito e de código aberto, para Windows, macOS, Linux e Android.

<!-- badges -->
[![Versão](https://img.shields.io/github/v/release/umutkocak/copyard?style=for-the-badge&logo=github&label=version&color=2B5FD4)](https://github.com/umutkocak/copyard/releases/latest)
[![Licença](https://img.shields.io/github/license/umutkocak/copyard?style=for-the-badge&logo=opensourceinitiative&logoColor=white&color=5B9A1F)](../../LICENSE)
[![Testes](https://img.shields.io/github/actions/workflow/status/umutkocak/copyard/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=tests)](https://github.com/umutkocak/copyard/actions/workflows/ci.yml)
[![Site](https://img.shields.io/badge/website-copyard-1E3F9A?style=for-the-badge&logo=googlechrome&logoColor=white)](https://umutkocak.github.io/copyard/)
[![Pull requests são bem-vindos](https://img.shields.io/badge/PRs-welcome-F8694A?style=for-the-badge&logo=github)](../../CONTRIBUTING.md)

![Claude](https://img.shields.io/badge/Claude-F0D9B5?logo=claude&logoColor=D97757)
![Codex](https://img.shields.io/badge/Codex-10A37F)
![Cursor](https://img.shields.io/badge/Cursor-111111?logo=cursor&logoColor=white)
![MCP](https://img.shields.io/badge/MCP-5A4FCF?logo=modelcontextprotocol&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-B7410E?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-0078D4?logo=data:image/svg%2Bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCIgZmlsbD0iI2ZmZiI%2BPHBhdGggZD0iTTEgMWgxMC40djEwLjRIMXpNMTIuNiAxSDIzdjEwLjRIMTIuNnpNMSAxMi42aDEwLjRWMjNIMXpNMTIuNiAxMi42SDIzVjIzSDEyLjZ6Ii8%2BPC9zdmc%2B)
![macOS](https://img.shields.io/badge/macOS-555555?logo=apple&logoColor=white)
![Linux](https://img.shields.io/badge/Linux-F0B000?logo=linux&logoColor=black)
![Android](https://img.shields.io/badge/Android-3DDC84?logo=android&logoColor=black)
<!-- /badges -->

[<img src="../../docs/images/get-windows.svg" height="48" alt="Baixar para Windows">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe)
[<img src="../../docs/images/get-macos.svg" height="48" alt="Baixar para macOS">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg)
[<img src="../../docs/images/get-linux.svg" height="48" alt="Baixar para Linux">](#download)
[<img src="../../docs/images/get-android.svg" height="48" alt="Baixar para Android">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk)

🌐 [Site](https://umutkocak.github.io/copyard/) · 📦 [Todos os downloads](#download) · ✨ [Novidades](../../CHANGELOG.md) · 🔒 [Privacidade](../../docs/privacy.md)

<!-- languages -->
[English](../../README.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · **Português** · [Türkçe](README.tr.md) · [简体中文](README.zh-CN.md)
<!-- /languages -->

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/tour-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark.webp">
  <img src="../../docs/images/tour-light.webp" width="900" alt="O painel do Copyard. Um clique move uma receita copiada para a pasta que o Copyard sugere. Depois alguém digita “links from yesterday” (links de ontem), e a lista mostra dois links.">
</picture>

</div>

O Copyard é um gerenciador de área de transferência e uma ferramenta de captura de tela, gratuito e de código aberto,
para Windows, macOS, Linux e Android. Ele guarda tudo o que você copia e encontra de novo quando você descreve o que procura.
Uma pequena IA no seu próprio computador sugere pastas para novos clipes, e Claude, Codex e Cursor podem buscar nos
seus clipes via MCP, se você permitir. Não há conta nem nuvem. O que você copia em um aparelho está nos outros um instante depois.

Copie como você sempre faz. Pressione <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd>, ou
<kbd>⌘</kbd>+<kbd>⇧</kbd>+<kbd>V</kbd> em um Mac, escolha um clipe, e o Copyard o cola no app em que você estava. O
painel aparece cerca de 12 milissegundos depois do atalho, mesmo com 100.000 clipes
([como isso foi medido](#velocidade)). O Copyard é escrito em Rust e desenha suas janelas na placa de vídeo, sem uma
web view.

## Os mesmos clipes em todos os seus dispositivos

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/devices-dark.webp">
    <img src="../../docs/images/devices-light.webp" width="900" alt="Os clipes de um computador e de um celular lado a lado. São os mesmos: um link, um código, uma cor verde, a imagem de um pôr do sol e uma mensagem.">
  </picture>
</p>

- **Copie em um, cole no outro.** Conecte seus computadores e seu telefone Android uma vez, com um código para ler ou um
  número para comparar. O que você copia em um está nos outros logo depois, com pasta, fixação e nome.
- **Direto e criptografado.** Os dispositivos conversam sem conta, e ninguém no caminho consegue ler um clipe. Eles se
  encontram na sua rede. Com “Em todo lugar”, servidores do projeto [iroh](https://www.iroh.computer) ajudam quando você
  está fora; eles também não veem os clipes.
- Senhas, chaves e arquivos copiados ficam onde estão. O que você exclui é excluído em todos.

## Um aplicativo e um teclado para Android

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/cards-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark.webp">
    <img src="../../docs/images/cards-light.webp" width="410" alt="Os clipes no celular, primeiro como cartões, depois como lista, com um clipe em cada linha.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/swipe-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark.webp">
    <img src="../../docs/images/swipe-light.webp" width="410" alt="Alguém escreve “Sounds great see you at eight” deslizando o dedo pelas letras do teclado.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/translate-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark.webp">
    <img src="../../docs/images/translate-light.webp" width="410" alt="Alguém escreve “We are at the station” em inglês, e a conversa recebe em espanhol.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/looks-dark.webp">
    <img src="../../docs/images/looks-light.webp" width="410" alt="O teclado com quatro aparências, cada uma com outras cores.">
  </picture>
</p>

- **Seus clipes de relance,** como cartões ou como lista. Salve de qualquer lugar com Compartilhar ou selecionando
  texto. Capturas de tela viram clipes sozinhas, se você ativar isso.
- **Um teclado com os seus clipes dentro.** Um toque coloca um clipe em qualquer app, e vários preenchem um formulário
  um a um. O que você acabou de copiar espera acima das teclas.
- **Ele também escreve.** Deslize pelas letras, deixe que ele termine as suas palavras ou fale. Ele conhece seis
  idiomas, dois ao mesmo tempo, e aprende as palavras que você usa.
- **Ele traduz enquanto você digita,** para 19 idiomas e sem internet.
- **Com a aparência que você quiser:** as cores do seu papel de parede, uma cor, um degradê ou uma imagem sua. A
  altura, a fileira de números e o lugar são com você.
- **GIFs e figurinhas** vêm da [KLIPY](https://klipy.com), com uma chave sua e gratuita.
- **O que você digita fica no celular.** Também há um widget e um bloqueio com o seu dedo ou o seu rosto.
- O Android só mostra a área de transferência ao app que está na frente e ao teclado escolhido. Por isso, outras
  cópias chegam quando você abre o Copyard ou o teclado dele.

## Encontre um clipe descrevendo-o

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/ask-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark.webp">
    <img src="../../docs/images/ask-light.webp" width="410" alt="“links from yesterday” (links de ontem) deixa dois links na lista, e “pictures from Chrome” (imagens do Chrome), a única imagem do Chrome.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/meaning-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark.webp">
    <img src="../../docs/images/meaning-light.webp" width="410" alt="Nenhum clipe tem a palavra “vacation” (viagem), mas a busca encontra um que diz “Holiday in Lisbon” (férias em Lisboa).">
  </picture>
</p>

- **Diga o que você lembra:** “links from yesterday”, “screenshots from Chrome last week”, “code from 3 days
  ago”. O Copyard entende inglês e turco, e a lista acompanha enquanto você digita.
- **Busque pelo significado:** “vacation” (viagem) encontra a nota sobre as férias (“holiday”), e “car” (carro)
  encontra uma nota sobre um veículo (“vehicle”). Isso funciona sem internet, com uma lista de palavras que você
  baixa nas configurações (10 MB).
- **Busque em imagens:** o texto de uma imagem também é encontrado, no Windows e no macOS.
- Acentos, maiúsculas e erros de digitação não atrapalham.
- <kbd>Alt</kbd>+<kbd>Enter</kbd> mostra o que mais você copiou na mesma hora.
- `type:image in:work since:7d` diz isso com exatidão.

## Pastas que aprendem, com IA no seu computador

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/folders-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark.webp">
    <img src="../../docs/images/folders-light.webp" width="410" alt="Dois clipes vão para a pasta “Lisbon” (Lisboa). O próximo clipe que combina vem com uma sugestão para essa pasta, e um clique a aceita.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/island-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/island-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/island-dark.webp">
    <img src="../../docs/images/island-light.webp" width="410" alt="Depois de uma cópia, um pequeno aviso no topo da tela oferece a pasta “Lisbon” (Lisboa), e um clique coloca o clipe nela. Mais tarde, o aviso mostra qual clipe será colado em seguida.">
  </picture>
</p>

- **Os grupos se formam sozinhos.** Desde a primeira cópia, o Copyard percebe o assunto de um clipe e lista os grupos
  no painel: código, prompts de IA, compras, dinheiro, viagens, receitas e mais. Você não precisa fazer nada. Um clipe
  que não se encaixa bem em nenhum deles fica onde está.
- **Ele aprende com você.** Coloque alguns clipes em uma pasta, e o Copyard oferece essa pasta para o próximo que
  combinar: na lista ou em um pequeno aviso no topo da tela. Um clique aceita.
- **Tudo fica com você.** A escolha se baseia nas palavras de um clipe, no app e no site de onde ele veio. Não é um
  chatbot nem um grande modelo de linguagem, e nada sai do seu computador para isso.
- **Regras** organizam sem perguntar: tudo de um app, de um site ou com uma certa palavra.
- Pastas podem conter pastas. Clipes fixados, nomes e notas mantêm o que é importante à mão, e você pode desfazer o
  que excluiu, moveu ou fixou.

## Cole do seu jeito

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/form-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/form-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/form-dark.webp">
    <img src="../../docs/images/form-light.webp" width="410" alt="Um clipe com um nome, um endereço de e-mail e um número de telefone preenche um formulário. Cada Ctrl+V cola a próxima linha no próximo campo.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/stack-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark.webp">
    <img src="../../docs/images/stack-light.webp" width="410" alt="Três linhas são copiadas uma após a outra. Depois Ctrl+V as cola em uma nota na mesma ordem.">
  </picture>
</p>

- **Preencha um formulário com uma só cópia.** Pressione <kbd>Ctrl</kbd>+<kbd>Enter</kbd> em um clipe com várias linhas
  ou células, e cada <kbd>Ctrl</kbd>+<kbd>V</kbd> cola a próxima.
- **Reúna e depois cole.** Copie várias coisas sem ficar indo e voltando, e cole na mesma ordem.
- **Transforme ao colar:** sem formatação, em maiúsculas, com linhas ordenadas, como JSON organizado, ou um link sem os
  códigos de rastreamento.
- Arraste clipes para outros apps ou deixe o Copyard digitá-los onde não é permitido colar (Windows).

Prefere algo menor? Além do painel largo, há um menu que abre junto ao ponteiro. Um número cola um clipe, e as pastas
abrem ao lado. <kbd>Ctrl</kbd>+<kbd>B</kbd> alterna entre os dois.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/menu-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark.webp">
    <img src="../../docs/images/menu-light.webp" width="640" alt="O pequeno menu do Copyard: nove clipes com números e, abaixo deles, as pastas. Uma imagem copiada aparece grande, depois a pasta “Work” (Trabalho) abre ao lado do menu.">
  </picture>
</p>

## Capturas de tela e as palavras nelas

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/screenshot-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark.webp">
    <img src="../../docs/images/screenshot-light.webp" width="830" alt="Alguém escolhe uma parte da tela, desfoca o número de um cartão, desenha uma seta até um código de reserva e escreve “Needed at the gate” (necessário no portão) ao lado.">
  </picture>
</p>

- **Escolha uma janela ou uma parte da tela**, desenhe setas, quadros, texto e números nela e desfoque o que ninguém
  deve ver. Depois copie ou salve. Isso funciona no Windows e no Linux com X11.
- **Copie palavras que você não consegue selecionar** (OCR): desenhe um quadro em volta delas, em um vídeo, uma foto ou
  uma página digitalizada (Windows).
- **Deixe à vista:** uma captura de tela ou um clipe pode ficar na tela, acima de todas as janelas, enquanto você
  trabalha com ele.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/words-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/words-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/words-dark.webp">
    <img src="../../docs/images/words-light.webp" width="410" alt="Alguém desenha um quadro em volta de uma placa de rua em um vídeo, e o Copyard lê as palavras nela.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/keep-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark.webp">
    <img src="../../docs/images/keep-light.webp" width="410" alt="Um código de reserva copiado fica acima das outras janelas como um pequeno cartão enquanto alguém o digita em um formulário.">
  </picture>
</p>

## Um servidor MCP para Claude, Codex e Cursor

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/assistants-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark.webp">
    <img src="../../docs/images/assistants-light.webp" width="410" alt="Perguntam a um assistente “When do we land, and where do I sit?” (Quando pousamos e qual é o meu assento?). Ele consulta a pasta “Lisbon” (Lisboa), a única que pode ler, e responde.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/terminal-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark.webp">
    <img src="../../docs/images/terminal-light.webp" width="410" alt="Em um terminal, “copyard search lisbon” lista três clipes, e “copyard copy 18” coloca um deles de volta na área de transferência.">
  </picture>
</p>

O Copyard fala o [Model Context Protocol](https://modelcontextprotocol.io), então um assistente pode consultar algo nos
seus clipes ou salvar um novo. Peça ao Claude “o endereço que copiei na segunda-feira”.

- Fica desativado até você permitir, e você escolhe quais pastas os assistentes veem.
- Eles nunca recebem senhas, chaves nem clipes de apps que você excluiu.
- As configurações listam o que cada assistente buscou e leu. Lembre-se de que um assistente geralmente envia o que lê
  à empresa responsável por ele.

As configurações têm as linhas que conectam Claude Code, Claude Desktop, Codex e Cursor. Em um terminal,
`copyard mcp --setup claude-code` mostra essas linhas.

## Um histórico da área de transferência para o terminal

```sh
copyard search links from yesterday
copyard search in:work type:link --json
git diff | copyard add
copyard copy 42
```

Cada comando mostra texto simples para você ou JSON para um script. `copyard help` explica todos eles, e
`copyard guide` mostra o que o app sabe fazer.

## Feito para a sua tela

<p align="center">
  <img src="../../docs/images/glass.webp" width="830" alt="O painel do Copyard sobre duas janelas. Nas bordas do vidro, o texto de trás se curva e se inverte.">
</p>

- **No notch.** Em um MacBook, depois de copiar algo, um pequeno sinal sai do notch: o app à esquerda da câmera e um bolso
  à direita. Em todas as outras telas, ele sai da borda superior.
- **Liquid Glass.** No macOS 26 e posteriores, é o vidro do próprio sistema. No Windows, o Copyard curva a luz nas bordas
  do painel por conta própria, se você ativar isso nas configurações.

## Privado desde o início

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/passwords-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark.webp">
    <img src="../../docs/images/passwords-light.webp" width="410" alt="Uma senha copiada vira pontos na lista. Um dia depois ela sumiu, e os outros clipes continuam lá.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/unseen-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark.webp">
    <img src="../../docs/images/unseen-light.webp" width="410" alt="Duas telas durante uma chamada de vídeo. O painel do Copyard abre na sua, e os outros não o veem.">
  </picture>
</p>

- O Copyard não tem conta nem telemetria. Ele acessa a internet para buscar novas versões, se você quiser, para baixar
  listas de palavras e idiomas quando você pedir, e para chegar aos seus outros aparelhos depois que você os conectar.
- O que um gerenciador de senhas marca como privado não é registrado. Texto que parece uma senha fica oculto na lista e,
  se você ativar isso, é apagado um dia depois do último uso.
- Uma opção oculta o painel dos outros quando você compartilha a tela (Windows).
- Você pode deixar apps de fora e pausar o registro.

[O que o Copyard armazena, e onde](../../docs/privacy.md)

## Download

| Sistema | Arquivo | |
| --- | --- | --- |
| **Windows** 10 e 11 | [**Instalador (.exe)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe) | Para a maioria das pessoas. Não precisa de direitos de administrador. |
| | [Pacote (.msi)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64.msi) | Para instalar para todos os usuários de um computador, ou em muitos computadores. |
| | [Portátil (.zip)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-portable.zip) | Funciona em qualquer pasta e pode guardar os clipes nela. |
| **macOS** 13 ou mais recente | [**Imagem de disco (.dmg)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg) | Para Apple silicon e Intel. |
| **Linux** (x86-64) | [**AppImage**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.AppImage) | Um só arquivo para a maioria das distribuições. |
| | [.deb](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.deb) | Debian, Ubuntu, Mint e outras. |
| | [.rpm](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.rpm) | Fedora, openSUSE e outras. |
| | [.tar.gz](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.tar.gz) | Só os arquivos. |
| **Android** 10 ou mais recente | [**Aplicativo (.apk)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk) | Para celulares e tablets com processador ARM de 64 bits, ou seja, quase todos. |

Cada [versão](https://github.com/umutkocak/copyard/releases) lista suas mudanças e traz as somas de verificação dos
arquivos. No Windows, o instalador pergunta se o Copyard pode se manter atualizado e iniciar com o Windows. As duas
opções também estão nas configurações.

O Copyard fala English, Deutsch, Español, Français, Português (Brasil), Türkçe e 简体中文, e começa com o idioma do seu
sistema. [Outro idioma](../../CONTRIBUTING.md#translate-copyard) é um só arquivo.

<details>
<summary><b>Seu sistema vai mostrar um aviso. Veja por quê e o que fazer.</b></summary>

<br>

O Copyard ainda não é assinado, porque os certificados custam um dinheiro que um projeto novo não tem. Por isso, os
sistemas dizem que não sabem quem o fez.

- **Windows:** quando aparecer “O Windows protegeu o computador”, escolha **Mais informações** e depois **Executar
  assim mesmo**.
- **macOS:** abra o Copyard uma vez e clique em **Concluído** no aviso. Depois abra **Ajustes do Sistema**,
  **Privacidade e Segurança**, role para baixo e escolha **Abrir Mesmo Assim**.
- **Linux:** marque o AppImage como executável, nas propriedades dele ou com `chmod +x`.
- **Android:** permita que o navegador ou o gerenciador de arquivos instale apps quando o celular perguntar. Se o Play Protect não
  conhecer o Copyard, escolha **Instalar mesmo assim**.

Para ter certeza de que um arquivo vem deste repositório e não foi alterado no caminho, execute
`gh attestation verify <file> --repo umutkocak/copyard` com a [GitHub CLI](https://cli.github.com).

</details>

Na primeira vez que você o abre, o Copyard coloca na lista alguns clipes que mostram como tudo funciona. Se outro app já
usa o atalho, o Copyard avisa e usa um parecido até ele ficar livre. Nem tudo funciona em todos os sistemas:
[esta tabela](../../docs/architecture.md#what-differs-between-systems) mostra as diferenças.

## Comparação com outros gerenciadores de área de transferência

| | Copyard 0.3 | [Ditto](https://github.com/sabrogden/Ditto) 3.25 | [CopyQ](https://github.com/hluk/CopyQ) 17.0 | [Maccy](https://github.com/p0deje/Maccy) 2.8 | [EcoPaste](https://github.com/ayangweb/EcoPaste) 2.4 | [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 2.1 |
| --- | --- | --- | --- | --- | --- | --- |
| Sistemas | Windows, macOS, Linux, Android | Windows | Windows, macOS, Linux | macOS | Windows, macOS, Linux | Windows, macOS |
| Aprende a que pasta um clipe pertence | **Sim** | Não | Não | Não | Não | Não |
| Pastas dentro de pastas | **Sim** | **Sim** | **Sim** | Não | Não | Não |
| Busca pelo significado, sem internet | **Sim**, como opção | Não | Não | Não | Não | Não |
| A busca perdoa erros de digitação | **Sim** | Não | Não | **Sim**, como opção | Não | Não |
| A busca encontra as palavras em imagens | Windows, macOS | Não | Não | **Sim** | Não | Com uma extensão |
| Reunir cópias e colar na ordem | **Sim** | Não | Com um script | Não | Não | Não |
| Colar uma parte de um clipe, como um telefone | **Sim** | Copiar da prévia | Copiar da prévia | Não | Copiar da prévia | **Sim** |
| Transformar o texto, por exemplo em maiúsculas | **Sim** | **Sim** | Com um script | Não | Não | Em parte |
| Oculta senhas e chaves que reconhece | **Sim** | Só padrões próprios | Com um script | Só padrões próprios | **Sim** | **Sim** |
| Ignora o que gerenciadores de senhas marcam | **Sim** | Só a marca antiga | **Sim** | **Sim** | Não | **Sim** |
| Capturas de tela com setas, texto e desfoque | Windows, Linux (X11) | Não | Não | Não | Não | Com uma extensão |
| Servidor MCP para assistentes de IA | **Sim** | Não | Não | Não | Não | Não |
| Buscar e adicionar clipes em um terminal | **Sim** | Só colar um | **Sim** | Não | Não | Não |
| Scripts ou plug-ins próprios | Não | **Sim** | **Sim** | Atalhos da Apple | Não | Não |
| Sincronização entre computadores | **Sim**, direta | Rede local | Pasta compartilhada | Não | Não | **Sim** |
| Idiomas do app | 7 | 29 | 35 | 33 | 2 | 2 |
| Instaladores assinados para o sistema | Não | **Sim** | Não | **Sim** | Não | Não |

Verificado em 26 de dezembro de 2026 no código-fonte e nos documentos dessas versões. “Não” significa que o próprio app
não traz isso. Se algo estiver errado ou desatualizado,
[abra uma issue](https://github.com/umutkocak/copyard/issues/new/choose).

O Copyard é novo, enquanto as pessoas confiam no Ditto, no CopyQ e no Maccy há anos. Se você precisa de scripts próprios, um dos outros é a melhor escolha hoje.

## Vindo de outro app

- **Ditto, CopyQ, Maccy, EcoPaste ou KwikPaste:** seus clipes antigos podem vir junto. Abra **Importar e exportar** nas
  configurações ou execute `copyard import ditto`.
- **O histórico da área de transferência do Windows** (<kbd>Win</kbd>+<kbd>V</kbd>): a mesma página importa o que o
  Windows ainda lembra.
- **Flameshot, ShareX ou Greenshot:** o Copyard pode ocupar o lugar deles quando você marca e compartilha partes da
  tela. Ele não grava vídeos nem captura páginas inteiras com rolagem.
- **ClipClip:** o histórico dele é criptografado, então só os clipes que você salvou podem vir junto. Escolha a pasta em
  que eles estão em **Importar e exportar**.

## Teclas

| Teclas | O que fazem |
| --- | --- |
| <kbd>Enter</kbd> | Colar |
| <kbd>Shift</kbd>+<kbd>Enter</kbd> | Colar sem formatação |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Colar linhas ou células uma a uma |
| <kbd>1</kbd> a <kbd>9</kbd> | Colar o clipe com este número. No painel largo, com <kbd>Ctrl</kbd> |
| <kbd>Espaço</kbd> | Mostrar o clipe inteiro |
| <kbd>Tab</kbd> | Transformar em filtro as palavras que você digitou ou ir para a próxima pasta |
| <kbd>Alt</kbd>+<kbd>Enter</kbd> | Mostrar o que você copiou na mesma hora |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Fixar |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Manter na tela |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> | Mover para uma pasta |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | Editar |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Tudo o mais que você pode fazer com um clipe |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | Alternar entre o painel e o menu |

Em um Mac, use <kbd>⌘</kbd> onde esta tabela diz <kbd>Ctrl</kbd>. As configurações listam todas as teclas.

## Velocidade

Medido em 26 de dezembro de 2026 com uma compilação de lançamento no Windows 11, com um Ryzen 9 7900X3D, uma Radeon RX
7800 XT e um monitor 4K. O tempo conta do momento em que o Copyard recebe o atalho até o painel aparecer com tudo
dentro.

| | Tempo |
| --- | --- |
| O painel abre | 12 ms (mediana de 19 aberturas) |
| O painel abre com 100.000 clipes | 11 a 14 ms (5 aberturas) |
| O mesmo depois de uma pausa | 19 a 20 ms (2 aberturas) |
| O Copyard inicia | 0,2 s |

Alguns segundos depois que você fecha o painel, o Copyard devolve memória, por isso a primeira abertura depois de uma
pausa demora um pouco mais. Enquanto espera, ele ocupa cerca de 2 MB de RAM, tem cerca de 50 MB reservados e usa no máximo 16 ms de processador a
cada dez segundos, ou cerca de 40 ms quando está conectado a outros aparelhos. As configurações mostram os números do seu próprio computador em “Sobre”.

## Perguntas

**O Copyard é gratuito?** Sim. Não há versão paga, e o código é aberto sob a Licença Apache 2.0.

**A IA envia meus clipes para algum lugar?** Não. Os grupos, as sugestões de pastas, a busca pelo significado e a
leitura de imagens acontecem no seu computador e funcionam sem internet. Só um assistente que você mesmo conecta tira
clipes do Copyard.

**Que IA é essa?** Três coisas pequenas. Uma conhece palavras, sites e apps que indicam um assunto, em sete idiomas, e
forma os grupos. Outra aprende com os clipes que você põe em pastas, como um filtro de spam aprende com seus e-mails. A
terceira é uma lista que sabe quais palavras são próximas umas das outras, em inglês e turco.

**Ele sincroniza meus clipes entre computadores?** Sim, e com um telefone Android. Conecte-os nos ajustes, em
“Dispositivos”. Sem isso, nada é enviado a lugar nenhum.

**O teclado envia o que eu digito?** Não. Ele adivinha, aprende e traduz no celular. Só o que você busca entre os GIFs vai para a
KLIPY, e o que você fala vai para o reconhecimento de voz do seu celular.

**Existe um app para o iPhone?** Ainda não.

**Funciona com o Wayland?** Em grande parte. O Copyard mostra o histórico nele, mas o Wayland não deixa os apps
pressionarem teclas por você, então você cola um clipe escolhido com <kbd>Ctrl</kbd>+<kbd>V</kbd>.

## Participe

Relatos de bugs, ideias e pull requests são bem-vindos. [CONTRIBUTING.md](../../CONTRIBUTING.md) explica como compilar e
testar o Copyard, e [docs/architecture.md](../../docs/architecture.md), como ele funciona por dentro. O Copyard é desenvolvido
no Windows 11. Se você usa um Mac ou Linux, um dia com o Copyard e um relato do que falha ajudam mais do que a maior
parte do código.

Uma estrela ajuda outras pessoas a encontrar o Copyard.

## Licença

O Copyard é feito por [Umut Koçak](https://github.com/umutkocak) e por todos os que
[participam](https://github.com/umutkocak/copyard/graphs/contributors). É software livre sob a
[Licença Apache 2.0](../../LICENSE).
