<div align="center">

<img src="../../crates/copyard/assets/app/copyard-256.png" width="112" alt="Le logo de Copyard : une poche en jean avec des clips dedans">

# Copyard

**Gestionnaire de presse-papiers pour votre ordinateur et votre téléphone, avec une IA locale, un serveur MCP et des captures d’écran.**<br>
Gratuit et open source, pour Windows, macOS, Linux et Android.

<!-- badges -->
[![Version](https://img.shields.io/github/v/release/umutkocak/copyard?style=for-the-badge&logo=github&label=version&color=2B5FD4)](https://github.com/umutkocak/copyard/releases/latest)
[![License](https://img.shields.io/github/license/umutkocak/copyard?style=for-the-badge&logo=opensourceinitiative&logoColor=white&color=5B9A1F)](../../LICENSE)
[![Tests](https://img.shields.io/github/actions/workflow/status/umutkocak/copyard/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=tests)](https://github.com/umutkocak/copyard/actions/workflows/ci.yml)
[![Website](https://img.shields.io/badge/website-copyard-1E3F9A?style=for-the-badge&logo=googlechrome&logoColor=white)](https://umutkocak.github.io/copyard/)
[![Pull requests are welcome](https://img.shields.io/badge/PRs-welcome-F8694A?style=for-the-badge&logo=github)](../../CONTRIBUTING.md)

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

[<img src="../../docs/images/get-windows.svg" height="48" alt="Télécharger pour Windows">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe)
[<img src="../../docs/images/get-macos.svg" height="48" alt="Télécharger pour macOS">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg)
[<img src="../../docs/images/get-linux.svg" height="48" alt="Télécharger pour Linux">](#download)
[<img src="../../docs/images/get-android.svg" height="48" alt="Télécharger pour Android">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk)

🌐 [Site web](https://umutkocak.github.io/copyard/) · 📦 [Tous les téléchargements](#download) · ✨ [Nouveautés](../../CHANGELOG.md) · 🔒 [Confidentialité](../../docs/privacy.md)

<!-- languages -->
[English](../../README.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **Français** · [Português](README.pt-BR.md) · [Türkçe](README.tr.md) · [简体中文](README.zh-CN.md)
<!-- /languages -->

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/tour-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark.webp">
  <img src="../../docs/images/tour-light.webp" width="900" alt="Le panneau de Copyard. Un clic range une recette copiée dans le dossier que Copyard suggère. Ensuite, quelqu’un tape « links from yesterday » (les liens d’hier), et la liste montre deux liens.">
</picture>

</div>

Copyard est un gestionnaire de presse-papiers et un outil de capture d’écran, gratuit et open source, pour Windows,
macOS, Linux et Android. Il garde tout ce que vous copiez et le retrouve quand vous le décrivez. Une petite IA, sur votre
propre ordinateur, suggère des dossiers pour les nouveaux clips. Claude, Codex et Cursor peuvent chercher dans vos
clips par MCP, si vous le permettez. Il n’y a ni compte ni cloud. Ce que vous copiez sur un appareil est sur les autres un instant plus tard.

Copiez comme vous l’avez toujours fait. Appuyez sur <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>V</kbd>, ou
<kbd>⌘</kbd>+<kbd>⇧</kbd>+<kbd>V</kbd> sur un Mac, choisissez un clip, et Copyard le colle dans l’app d’où vous
venez. Le panneau est là environ 12 millisecondes après le raccourci, même avec 100 000 clips
([comment cela a été mesuré](#speed)). Copyard est écrit en Rust et dessine ses fenêtres sur la carte graphique,
sans vue web.

## Les mêmes clips sur tous vos appareils

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/devices-dark.webp">
    <img src="../../docs/images/devices-light.webp" width="900" alt="Les clips d’un ordinateur et d’un téléphone côte à côte. Ce sont les mêmes : un lien, du code, une couleur verte, l’image d’un coucher de soleil et un message.">
  </picture>
</p>

- **Copiez sur l’un, collez sur l’autre.** Connectez une fois vos ordinateurs et votre téléphone Android, avec un code à
  scanner ou un nombre à comparer. Ce que vous copiez sur l’un est sur les autres un instant plus tard, avec son dossier,
  son épingle et son nom.
- **Directement et chiffré.** Les appareils se parlent sans compte, et personne entre eux ne peut lire un clip. Ils se
  trouvent sur votre réseau. Avec « Partout », des serveurs du projet [iroh](https://www.iroh.computer) les aident quand
  vous êtes ailleurs ; eux non plus ne voient pas les clips.
- Les mots de passe, les clés et les fichiers copiés restent où ils sont. Ce que vous supprimez l’est partout.

## Une application et un clavier pour Android

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/cards-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark.webp">
    <img src="../../docs/images/cards-light.webp" width="410" alt="Les clips sur le téléphone, d’abord en cartes, puis en liste avec un clip par ligne.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/swipe-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark.webp">
    <img src="../../docs/images/swipe-light.webp" width="410" alt="Quelqu’un écrit « Sounds great see you at eight » en glissant le doigt sur les lettres du clavier.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/translate-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark.webp">
    <img src="../../docs/images/translate-light.webp" width="410" alt="Quelqu’un écrit « We are at the station » en anglais, et la discussion le reçoit en espagnol.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/looks-dark.webp">
    <img src="../../docs/images/looks-light.webp" width="410" alt="Le clavier sous quatre aspects, chacun avec d’autres couleurs.">
  </picture>
</p>

- **Vos clips en un coup d’œil,** en cartes ou en liste. Enregistrez depuis partout avec Partager ou en sélectionnant
  du texte. Les captures d’écran deviennent des clips d’elles-mêmes, si vous l’activez.
- **Un clavier avec vos clips dedans.** Un appui place un clip dans n’importe quelle application, et plusieurs
  remplissent un formulaire un par un. Ce que vous venez de copier attend au-dessus des touches.
- **Il écrit aussi.** Glissez sur les lettres, laissez-le finir vos mots, ou parlez. Il connaît six langues, dont deux
  à la fois, et apprend les mots que vous utilisez.
- **Il traduit pendant que vous écrivez,** dans 19 langues et sans internet.
- **Il a l’aspect que vous voulez :** les couleurs de votre fond d’écran, une couleur, un dégradé ou une image à vous.
  La hauteur, la rangée de chiffres et la place, c’est vous qui décidez.
- **Les GIF et les stickers** viennent de [KLIPY](https://klipy.com), avec une clé personnelle gratuite.
- **Ce que vous tapez reste sur le téléphone.** Il y a aussi un widget, et un verrou avec votre doigt ou votre visage.
- Android ne montre le presse-papiers qu’à l’application au premier plan et au clavier choisi. Les autres copies
  arrivent donc quand vous ouvrez Copyard ou son clavier.

## Retrouver un clip en le décrivant

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/ask-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark.webp">
    <img src="../../docs/images/ask-light.webp" width="410" alt="« links from yesterday » (les liens d’hier) laisse deux liens dans la liste, et « pictures from Chrome » (les images de Chrome) la seule image de Chrome.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/meaning-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark.webp">
    <img src="../../docs/images/meaning-light.webp" width="410" alt="Aucun clip ne contient le mot « vacation », mais la recherche en trouve un où il est écrit « Holiday in Lisbon » (vacances à Lisbonne).">
  </picture>
</p>

- **Dites ce dont vous vous souvenez :** « links from yesterday » (les liens d’hier), « screenshots from Chrome last
  week » (les captures d’écran de Chrome de la semaine dernière), « code from 3 days ago » (le code d’il y a 3 jours).
  Copyard comprend l’anglais et le turc, et la liste suit pendant que vous tapez.
- **Cherchez par le sens :** « vacation » trouve la note qui parle de « holiday » (des vacances), et « car » (voiture)
  en trouve une sur un véhicule. Cela fonctionne hors ligne, avec une liste de mots à télécharger dans les paramètres
  (10 Mo).
- **Cherchez dans les images :** le texte d’une image est trouvé aussi, sous Windows et macOS.
- Les accents, les majuscules et les fautes de frappe ne gênent pas.
- <kbd>Alt</kbd>+<kbd>Entrée</kbd> montre ce que vous avez copié d’autre au même moment.
- `type:image in:work since:7d` le dit avec précision.

## Des dossiers qui apprennent, avec une IA sur votre ordinateur

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/folders-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark.webp">
    <img src="../../docs/images/folders-light.webp" width="410" alt="Deux clips vont dans le dossier Lisbon (Lisbonne). Le prochain clip qui y va bien arrive avec une suggestion pour ce dossier, et un clic l’accepte.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/island-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/island-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/island-dark.webp">
    <img src="../../docs/images/island-light.webp" width="410" alt="Après une copie, un petit signe en haut de l’écran propose le dossier Lisbon (Lisbonne), et un clic y range le clip. Plus tard, le signe montre quel clip sera collé ensuite.">
  </picture>
</p>

- **Les groupes se forment seuls.** Dès la première copie, Copyard reconnaît le sujet d’un clip et affiche les groupes
  dans le panneau : code, prompts IA, achats, argent, voyages, recettes et d’autres. Vous n’avez rien à faire. Un clip
  qui ne va vraiment dans aucun d’eux reste où il est.
- **Il apprend de vous.** Rangez quelques clips dans un dossier, et Copyard propose ce dossier pour le prochain qui y va
  bien : dans la liste, ou dans un petit signe en haut de l’écran. Un clic suffit pour accepter.
- **Tout reste chez vous.** Copyard se fonde sur les mots d’un clip, son app et son site web. Ce n’est ni un chatbot ni
  un grand modèle de langage, et rien ne quitte votre ordinateur pour cela.
- **Des règles** trient sans demander : tout ce qui vient d’une app, d’un site ou qui contient un certain mot.
- Un dossier peut contenir d’autres dossiers. Les épingles, les noms et les notes gardent les clips importants à portée
  de main, et vous pouvez annuler une suppression, un déplacement ou une épingle.

## Collez à votre façon

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/form-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/form-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/form-dark.webp">
    <img src="../../docs/images/form-light.webp" width="410" alt="Un seul clip avec un nom, une adresse e-mail et un numéro de téléphone remplit un formulaire. Chaque Ctrl+V colle la ligne suivante dans le champ suivant.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/stack-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark.webp">
    <img src="../../docs/images/stack-light.webp" width="410" alt="Trois lignes sont copiées l’une après l’autre. Ensuite, Ctrl+V les colle dans une note, dans le même ordre.">
  </picture>
</p>

- **Remplissez un formulaire avec une seule copie.** Appuyez sur <kbd>Ctrl</kbd>+<kbd>Entrée</kbd> sur un clip de
  plusieurs lignes ou cellules, et chaque <kbd>Ctrl</kbd>+<kbd>V</kbd> colle la suivante.
- **Copiez tout, puis collez.** Copiez plusieurs choses sans allers-retours, et collez-les dans le même ordre.
- **Transformez en collant :** sans mise en forme, en majuscules, avec les lignes triées, en JSON bien présenté, ou un
  lien sans ses codes de pistage.
- Faites glisser des clips vers d’autres apps, ou laissez Copyard les saisir au clavier là où coller est refusé
  (Windows).

Vous préférez plus petit ? À côté du grand panneau, il y a un menu qui s’ouvre près du pointeur. Un chiffre colle un
clip, et les dossiers s’ouvrent juste à côté. <kbd>Ctrl</kbd>+<kbd>B</kbd> passe de l’un à l’autre.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/menu-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark.webp">
    <img src="../../docs/images/menu-light.webp" width="640" alt="Le petit menu de Copyard : neuf clips avec des chiffres, et les dossiers en dessous. Une image copiée s’affiche en grand, puis le dossier Work (Travail) s’ouvre à côté du menu.">
  </picture>
</p>

## Les captures d’écran, et le texte qu’elles contiennent

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/screenshot-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark.webp">
    <img src="../../docs/images/screenshot-light.webp" width="830" alt="Quelqu’un choisit une partie de l’écran, floute un numéro de carte, trace une flèche vers un code de réservation et écrit « Needed at the gate » (à présenter à la porte) à côté.">
  </picture>
</p>

- **Choisissez une fenêtre ou une partie de l’écran**, ajoutez-y des flèches, des cadres, du texte et des numéros, et
  floutez ce que personne ne doit voir. Ensuite, copiez la capture ou enregistrez-la. Cela fonctionne sous Windows et
  sous Linux avec X11.
- **Copiez du texte impossible à sélectionner** (OCR) : tracez un cadre autour, dans une vidéo, une photo ou une page
  numérisée (Windows).
- **Gardez-le sous les yeux :** une capture ou un clip peut rester à l’écran, au-dessus de toutes les fenêtres, pendant
  que vous travaillez avec.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/words-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/words-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/words-dark.webp">
    <img src="../../docs/images/words-light.webp" width="410" alt="Quelqu’un trace un cadre autour d’une plaque de rue dans une vidéo, et Copyard lit les mots qui y sont écrits.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/keep-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark.webp">
    <img src="../../docs/images/keep-light.webp" width="410" alt="Un code de réservation copié reste au-dessus des autres fenêtres, comme une petite carte, pendant que quelqu’un le tape dans un formulaire.">
  </picture>
</p>

## Un serveur MCP pour Claude, Codex et Cursor

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/assistants-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark.webp">
    <img src="../../docs/images/assistants-light.webp" width="410" alt="On demande à un assistant « When do we land, and where do I sit? » (Quand est-ce qu’on atterrit, et où est ma place ?). Il regarde dans le dossier Lisbon (Lisbonne), le seul qu’il peut lire, et répond.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/terminal-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark.webp">
    <img src="../../docs/images/terminal-light.webp" width="410" alt="Dans un terminal, « copyard search lisbon » affiche trois clips, et « copyard copy 18 » en remet un dans le presse-papiers.">
  </picture>
</p>

Copyard parle le [Model Context Protocol](https://modelcontextprotocol.io) : un assistant peut donc chercher quelque
chose dans vos clips ou en ajouter un nouveau. Demandez à Claude « l’adresse que j’ai copiée lundi ».

- C’est désactivé tant que vous ne le permettez pas, et vous choisissez les dossiers que les assistants voient.
- Ils ne reçoivent jamais de mots de passe, de clés ni de clips d’apps que vous avez exclues.
- Les paramètres montrent ce que chaque assistant a cherché et lu. Gardez à l’esprit qu’un assistant envoie en général ce
  qu’il lit à l’entreprise qui l’exploite.

Les paramètres contiennent les lignes qui connectent Claude Code, Claude Desktop, Codex et Cursor. Dans un terminal,
`copyard mcp --setup claude-code` les affiche.

## Un historique du presse-papiers pour le terminal

```sh
copyard search links from yesterday
copyard search in:work type:link --json
git diff | copyard add
copyard copy 42
```

Chaque commande affiche du texte simple pour vous ou du JSON pour un script. `copyard help` les explique toutes, et
`copyard guide` montre ce que l’app sait faire.

## Fait pour votre écran

<p align="center">
  <img src="../../docs/images/glass.webp" width="830" alt="Le panneau de Copyard au-dessus de deux fenêtres. Aux bords du verre, le texte derrière se courbe et se retourne.">
</p>

- **Dans l’encoche.** Sur un MacBook, un petit signe sort de l’encoche après une copie : l’app à gauche de la caméra, une
  poche à droite. Sur tous les autres écrans, il sort du bord supérieur.
- **Liquid Glass.** À partir de macOS 26, c’est le verre du système. Sous Windows, Copyard courbe lui-même la lumière aux
  bords du panneau, si vous l’activez dans les paramètres.

## Privé dès le départ

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/passwords-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark.webp">
    <img src="../../docs/images/passwords-light.webp" width="410" alt="Un mot de passe copié se change en points dans la liste. Un jour plus tard, il a disparu, et les autres clips sont toujours là.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/unseen-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark.webp">
    <img src="../../docs/images/unseen-light.webp" width="410" alt="Deux écrans pendant un appel vidéo. Le panneau de Copyard s’ouvre sur le vôtre, et les autres ne le voient pas.">
  </picture>
</p>

- Copyard n’a ni compte ni télémétrie. Il va en ligne pour les nouvelles versions, si vous les voulez, pour télécharger
  des listes de mots et des langues quand vous les demandez, et pour joindre vos autres appareils une fois connectés.
- Ce qu’un gestionnaire de mots de passe signale comme privé n’est pas gardé. Le texte qui ressemble à un mot de passe
  est masqué dans la liste et, si vous l’activez, effacé un jour après la dernière utilisation.
- Un interrupteur cache le panneau aux autres quand vous partagez votre écran (Windows).
- Vous pouvez ignorer des apps et suspendre l’historique.

[Ce que Copyard enregistre, et où](../../docs/privacy.md)

<a id="download"></a>

## Téléchargement

| Système | Fichier | |
| --- | --- | --- |
| **Windows** 10 et 11 | [**Programme d’installation (.exe)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe) | Pour la plupart des gens. Il ne demande pas de droits d’administrateur. |
| | [Paquet (.msi)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64.msi) | Pour l’installer pour tous les utilisateurs d’un ordinateur, ou sur de nombreux ordinateurs. |
| | [Version portable (.zip)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-portable.zip) | S’exécute depuis n’importe quel dossier et peut y garder ses clips. |
| **macOS** 13 ou plus récent | [**Image disque (.dmg)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg) | Pour les puces Apple et Intel. |
| **Linux** (x86-64) | [**AppImage**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.AppImage) | Un seul fichier pour la plupart des distributions. |
| | [.deb](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.deb) | Debian, Ubuntu, Mint et d’autres. |
| | [.rpm](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.rpm) | Fedora, openSUSE et d’autres. |
| | [.tar.gz](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.tar.gz) | Les fichiers seuls. |
| **Android** 10 ou plus récent | [**Application (.apk)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk) | Pour les téléphones et tablettes à processeur ARM 64 bits, soit presque tous. |

Chaque [version](https://github.com/umutkocak/copyard/releases) présente ses changements et les sommes de contrôle de
ses fichiers. Sous Windows, le programme d’installation demande si Copyard peut se mettre à jour lui-même et se lancer au
démarrage de Windows. Les deux options se trouvent aussi dans les paramètres.

Copyard parle English, Deutsch, Español, Français, Português (Brasil), Türkçe et 简体中文, et commence avec la langue de
votre système. [Une langue de plus](../../CONTRIBUTING.md#translate-copyard), c’est un seul fichier.

<details>
<summary><b>Votre système affichera un avertissement. Voici pourquoi, et que faire.</b></summary>

<br>

Copyard n’est pas encore signé, car les certificats coûtent de l’argent qu’un nouveau projet n’a pas. Les systèmes disent
donc qu’ils ne savent pas qui l’a créé.

- **Windows :** quand « Windows a protégé votre ordinateur » apparaît, choisissez **Informations complémentaires**, puis
  **Exécuter quand même**.
- **macOS :** ouvrez Copyard une fois et cliquez sur **Terminé** dans l’avertissement. Ouvrez ensuite **Réglages
  Système**, **Confidentialité et sécurité**, faites défiler vers le bas et choisissez **Ouvrir quand même**.
- **Linux :** rendez l’AppImage exécutable, dans ses propriétés ou avec `chmod +x`.
- **Android :** autorisez votre navigateur ou votre gestionnaire de fichiers à installer des applications quand le téléphone le demande.
  Si Play Protect ne connaît pas Copyard, choisissez **Installer quand même**.

Pour être sûr qu’un fichier vient de ce dépôt et n’a pas été modifié en chemin, exécutez
`gh attestation verify <file> --repo umutkocak/copyard` avec la [GitHub CLI](https://cli.github.com).

</details>

Au premier lancement, la liste contient quelques clips qui montrent comment tout fonctionne. Si une autre app utilise déjà
le raccourci, Copyard le dit et en prend un semblable jusqu’à ce qu’il soit libre. Tout ne fonctionne pas sur tous les
systèmes : [ce tableau](../../docs/architecture.md#what-differs-between-systems) montre les différences.

## Comparaison avec d’autres gestionnaires de presse-papiers

| | Copyard 0.3 | [Ditto](https://github.com/sabrogden/Ditto) 3.25 | [CopyQ](https://github.com/hluk/CopyQ) 17.0 | [Maccy](https://github.com/p0deje/Maccy) 2.8 | [EcoPaste](https://github.com/ayangweb/EcoPaste) 2.4 | [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 2.1 |
| --- | --- | --- | --- | --- | --- | --- |
| Systèmes | Windows, macOS, Linux, Android | Windows | Windows, macOS, Linux | macOS | Windows, macOS, Linux | Windows, macOS |
| Apprend dans quel dossier va un clip | **Oui** | Non | Non | Non | Non | Non |
| Dossiers dans des dossiers | **Oui** | **Oui** | **Oui** | Non | Non | Non |
| Recherche par le sens, hors ligne | **Oui**, en option | Non | Non | Non | Non | Non |
| La recherche tolère les fautes de frappe | **Oui** | Non | Non | **Oui**, en option | Non | Non |
| La recherche trouve le texte des images | Windows, macOS | Non | Non | **Oui** | Non | Avec une extension |
| Rassembler des copies, les coller dans l’ordre | **Oui** | Non | Avec un script | Non | Non | Non |
| Coller une partie d’un clip, comme un numéro de téléphone | **Oui** | Copie depuis l’aperçu | Copie depuis l’aperçu | Non | Copie depuis l’aperçu | **Oui** |
| Transformer le texte, par exemple en majuscules | **Oui** | **Oui** | Avec un script | Non | Non | En partie |
| Masque les mots de passe et les clés qu’il reconnaît | **Oui** | Seulement vos propres motifs | Avec un script | Seulement vos propres motifs | **Oui** | **Oui** |
| Ignore ce que signalent les gestionnaires de mots de passe | **Oui** | Seulement l’ancien signal | **Oui** | **Oui** | Non | **Oui** |
| Captures d’écran avec flèches, texte et flou | Windows, Linux (X11) | Non | Non | Non | Non | Avec une extension |
| Serveur MCP pour les assistants IA | **Oui** | Non | Non | Non | Non | Non |
| Rechercher et ajouter des clips dans un terminal | **Oui** | Seulement en coller un | **Oui** | Non | Non | Non |
| Vos propres scripts ou extensions | Non | **Oui** | **Oui** | Raccourcis d’Apple | Non | Non |
| Synchronisation entre ordinateurs | **Oui**, directe | Réseau local | Dossier partagé | Non | Non | **Oui** |
| Langues de l’app | 7 | 29 | 35 | 33 | 2 | 2 |
| Programmes d’installation signés pour le système | Non | **Oui** | Non | **Oui** | Non | Non |

Vérifié le 26 décembre 2026 dans le code source et la documentation de ces versions. « Non » signifie que l’app elle-même
ne le propose pas. Si quelque chose est faux ou dépassé,
[ouvrez un ticket](https://github.com/umutkocak/copyard/issues/new/choose), s’il vous plaît.

Copyard est nouveau, alors que beaucoup de gens comptent sur Ditto, CopyQ et Maccy depuis des années. Si vous avez besoin de
vos propres scripts, l’un des autres est le meilleur choix aujourd’hui.

## Venir d’une autre app

- **Ditto, CopyQ, Maccy, EcoPaste ou KwikPaste :** vos anciens clips peuvent vous suivre. Ouvrez **Import et export** dans
  les paramètres, ou exécutez `copyard import ditto`.
- **L’historique du presse-papiers de Windows** (<kbd>Win</kbd>+<kbd>V</kbd>) : la même page importe ce que Windows a
  encore en mémoire.
- **Flameshot, ShareX ou Greenshot :** Copyard peut les remplacer si vous annotez et partagez des parties de l’écran. Il
  n’enregistre pas de vidéos et ne capture pas de pages entières qui défilent.
- **ClipClip :** son historique est chiffré, seuls les clips que vous avez enregistrés peuvent donc vous suivre.
  Choisissez le dossier qui les contient sous **Import et export**.

## Touches

| Touches | Ce qu’elles font |
| --- | --- |
| <kbd>Entrée</kbd> | Coller |
| <kbd>Maj</kbd>+<kbd>Entrée</kbd> | Coller sans mise en forme |
| <kbd>Ctrl</kbd>+<kbd>Entrée</kbd> | Coller ses lignes ou cellules une à une |
| <kbd>1</kbd> à <kbd>9</kbd> | Coller le clip qui porte ce chiffre. Dans le grand panneau, avec <kbd>Ctrl</kbd> |
| <kbd>Espace</kbd> | Afficher le clip en entier |
| <kbd>Tab</kbd> | Transformer les mots tapés en filtre, ou passer au dossier suivant |
| <kbd>Alt</kbd>+<kbd>Entrée</kbd> | Voir ce que vous avez copié au même moment |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Épingler |
| <kbd>Ctrl</kbd>+<kbd>Maj</kbd>+<kbd>P</kbd> | Garder à l’écran |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> | Ranger dans un dossier |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | Modifier |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Tout ce que vous pouvez faire d’autre avec un clip |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | Passer du panneau au menu et inversement |

Sur un Mac, c’est <kbd>⌘</kbd> là où ce tableau indique <kbd>Ctrl</kbd>. Les paramètres montrent toutes les touches.

<a id="speed"></a>

## Vitesse

Mesurée le 26 décembre 2026 avec une version finale compilée (release) sous Windows 11, avec un Ryzen 9 7900X3D, une
Radeon RX 7800 XT et un écran 4K. Le temps court du moment où Copyard reçoit le raccourci jusqu’à l’affichage du panneau
avec tout son contenu.

| | Temps |
| --- | --- |
| Le panneau s’ouvre | 12 ms (médiane de 19 ouvertures) |
| Le panneau s’ouvre avec 100 000 clips | 11 à 14 ms (5 ouvertures) |
| La même chose après une pause | 19 à 20 ms (2 ouvertures) |
| Copyard démarre | 0,2 s |

Quelques secondes après la fermeture du panneau, Copyard rend de la mémoire ; la première ouverture après une pause prend
donc un peu plus de temps. Pendant qu’il attend, il occupe environ 2 Mo de RAM, en réserve environ 50 et utilise au plus 16 ms de temps processeur
en dix secondes, ou environ 40 ms s’il est connecté à d’autres appareils. Les paramètres montrent les chiffres de votre propre ordinateur sous « À propos ».

## Questions

**Copyard est-il gratuit ?** Oui. Il n’y a pas de version payante, et le code est ouvert sous la licence Apache 2.0.

**L’IA envoie-t-elle mes clips quelque part ?** Non. Les groupes, les suggestions de dossiers, la recherche par le sens et
la lecture des images se font tous sur votre ordinateur, et fonctionnent sans Internet. Seul un assistant que vous
connectez vous-même sort des clips de Copyard.

**De quelle IA s’agit-il ?** De trois petites choses. L’une connaît les mots, les sites et les apps qui évoquent un sujet,
en sept langues, et forme les groupes. Une autre apprend des clips que vous rangez, comme un filtre antispam apprend de
vos e-mails. La troisième est une liste qui sait quels mots sont proches les uns des autres, en anglais et en turc.

**Peut-il synchroniser mes clips entre plusieurs ordinateurs ?** Oui, et avec un téléphone Android. Connectez-les dans les
réglages, sous « Appareils ». Sans cela, rien n’est envoyé nulle part.

**Le clavier envoie-t-il ce que je tape ?** Non. Il devine, apprend et traduit sur le téléphone. Seul ce que vous cherchez parmi
les GIF va à KLIPY, et ce que vous dites va à la reconnaissance vocale de votre téléphone.

**Y a-t-il une application pour l’iPhone ?** Pas encore.

**Fonctionne-t-il avec Wayland ?** En grande partie. Copyard y montre son historique, mais Wayland ne permet pas aux apps
d’appuyer sur des touches à votre place : vous collez donc le clip choisi avec <kbd>Ctrl</kbd>+<kbd>V</kbd>.

## Participer

Les bugs, les idées et les pull requests sont les bienvenus. [CONTRIBUTING.md](../../CONTRIBUTING.md) explique comment compiler
et tester Copyard, et [docs/architecture.md](../../docs/architecture.md) comment il fonctionne à l’intérieur. Copyard est
développé sous Windows 11. Si vous utilisez un Mac ou Linux, une journée avec Copyard et un rapport sur ce qui ne marche
pas aident plus que la plupart des contributions au code.

Une étoile aide d’autres personnes à trouver Copyard.

## Licence

Copyard est créé par [Umut Koçak](https://github.com/umutkocak) et toutes les personnes qui
[y participent](https://github.com/umutkocak/copyard/graphs/contributors). C’est un logiciel libre sous la
[licence Apache 2.0](../../LICENSE).
