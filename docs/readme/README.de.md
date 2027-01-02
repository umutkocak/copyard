<div align="center">

<img src="../../crates/copyard/assets/app/copyard-256.png" width="112" alt="Das Logo von Copyard, eine Jeanstasche mit Clips darin">

# Copyard

**Zwischenablage-Manager für Computer und Handy, mit lokaler KI, MCP-Server und Screenshots.**<br>
Kostenlos und Open Source, für Windows, macOS, Linux und Android.

<!-- badges -->
[![Version](https://img.shields.io/github/v/release/umutkocak/copyard?style=for-the-badge&logo=github&label=version&color=2B5FD4)](https://github.com/umutkocak/copyard/releases/latest)
[![Lizenz](https://img.shields.io/github/license/umutkocak/copyard?style=for-the-badge&logo=opensourceinitiative&logoColor=white&color=5B9A1F)](../../LICENSE)
[![Tests](https://img.shields.io/github/actions/workflow/status/umutkocak/copyard/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=tests)](https://github.com/umutkocak/copyard/actions/workflows/ci.yml)
[![Website](https://img.shields.io/badge/website-copyard-1E3F9A?style=for-the-badge&logo=googlechrome&logoColor=white)](https://umutkocak.github.io/copyard/)
[![Pull Requests sind willkommen](https://img.shields.io/badge/PRs-welcome-F8694A?style=for-the-badge&logo=github)](../../CONTRIBUTING.md)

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

[<img src="../../docs/images/get-windows.svg" height="48" alt="Für Windows herunterladen">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe)
[<img src="../../docs/images/get-macos.svg" height="48" alt="Für macOS herunterladen">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg)
[<img src="../../docs/images/get-linux.svg" height="48" alt="Für Linux herunterladen">](#download)
[<img src="../../docs/images/get-android.svg" height="48" alt="Für Android herunterladen">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk)

🌐 [Website](https://umutkocak.github.io/copyard/) · 📦 [Alle Downloads](#download) · ✨ [Das ist neu](../../CHANGELOG.md) · 🔒 [Datenschutz](../../docs/privacy.md)

<!-- languages -->
[English](../../README.md) · **Deutsch** · [Español](README.es.md) · [Français](README.fr.md) · [Português](README.pt-BR.md) · [Türkçe](README.tr.md) · [简体中文](README.zh-CN.md)
<!-- /languages -->

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/tour-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark.webp">
  <img src="../../docs/images/tour-light.webp" width="900" alt="Das Panel von Copyard. Ein Klick verschiebt ein kopiertes Rezept in den Ordner, den Copyard vorschlägt. Dann tippt jemand „links from yesterday“ (Links von gestern), und die Liste zeigt zwei Links.">
</picture>

</div>

Copyard ist ein kostenloser Zwischenablage-Manager und ein Screenshot-Werkzeug für Windows, macOS, Linux und Android,
Open Source. Es behält alles, was du kopierst, und findet es wieder, wenn du es beschreibst. Eine kleine KI auf
deinem eigenen Computer schlägt Ordner für neue Clips vor, und Claude, Codex und Cursor können deine Clips über
MCP durchsuchen, wenn du sie lässt. Es gibt kein Konto und keine Cloud. Was du auf einem Gerät kopierst, ist gleich darauf auf den anderen.

Kopiere, wie du es immer tust. Drücke <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>V</kbd>, auf einem Mac
<kbd>⌘</kbd>+<kbd>⇧</kbd>+<kbd>V</kbd>, wähle einen Clip, und Copyard fügt ihn in die App ein, aus der du kommst.
Das Panel ist etwa 12 Millisekunden nach dem Tastenkürzel da, auch mit 100.000 Clips
([so wurde das gemessen](#speed)). Copyard ist in Rust geschrieben und zeichnet seine Fenster auf der
Grafikkarte, ohne Web-Ansicht.

## Dieselben Clips auf allen Geräten

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/devices-dark.webp">
    <img src="../../docs/images/devices-light.webp" width="900" alt="Die Clips eines Computers und eines Handys nebeneinander. Es sind dieselben: ein Link, etwas Code, ein Grün, ein Bild von einem Sonnenuntergang und eine Nachricht.">
  </picture>
</p>

- **Auf einem kopieren, auf dem anderen einfügen.** Verbinde deine Computer und dein Android-Telefon einmal, mit einem
  Code zum Scannen oder einer Zahl zum Vergleichen. Was du auf einem kopierst, ist gleich darauf auf den anderen, mit
  Ordner, Pin und Name.
- **Direkt und verschlüsselt.** Die Geräte sprechen ohne Konto miteinander, und niemand dazwischen kann einen Clip
  lesen. Sie finden sich in deinem Netz. Mit „Überall“ helfen Server des Projekts [iroh](https://www.iroh.computer),
  wenn du unterwegs bist; auch sie sehen keine Clips.
- Passwörter, Schlüssel und kopierte Dateien bleiben, wo sie sind. Was du löschst, wird überall gelöscht.

## Eine App und eine Tastatur für Android

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/cards-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark.webp">
    <img src="../../docs/images/cards-light.webp" width="410" alt="Die Clips auf dem Handy, erst als Karten, dann als Liste mit einem Clip in jeder Zeile.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/swipe-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark.webp">
    <img src="../../docs/images/swipe-light.webp" width="410" alt="Jemand schreibt „Sounds great see you at eight“, indem der Finger über die Buchstaben der Tastatur gleitet.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/translate-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark.webp">
    <img src="../../docs/images/translate-light.webp" width="410" alt="Jemand schreibt „We are at the station“ auf Englisch, und im Chat steht es auf Spanisch.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/looks-dark.webp">
    <img src="../../docs/images/looks-light.webp" width="410" alt="Die Tastatur in vier verschiedenen Farben.">
  </picture>
</p>

- **Deine Clips auf einen Blick,** als Karten oder als Liste. Sichere von überall mit Teilen oder indem du Text
  markierst. Screenshots werden von selbst zu Clips, wenn du das einschaltest.
- **Eine Tastatur mit deinen Clips darin.** Ein Tipp setzt einen Clip in jede App ein, und mehrere gehen nacheinander
  in ein Formular. Was du gerade kopiert hast, wartet über den Tasten.
- **Sie schreibt auch.** Gleite über die Buchstaben, lass sie deine Wörter beenden, oder sprich. Sie kennt sechs
  Sprachen, zwei davon gleichzeitig, und lernt die Wörter, die du benutzt.
- **Sie übersetzt beim Tippen,** in 19 Sprachen und ohne Internet.
- **Sie sieht aus, wie du willst:** in den Farben deines Hintergrundbilds, in einer Farbe, einem Verlauf oder mit
  einem eigenen Bild. Höhe, Zahlenreihe und Platz bestimmst du.
- **GIFs und Sticker** kommen von [KLIPY](https://klipy.com), mit einem kostenlosen eigenen Schlüssel.
- **Was du tippst, bleibt auf dem Handy.** Dazu gibt es ein Widget und eine Sperre mit Finger oder Gesicht.
- Android zeigt die Zwischenablage nur der App im Vordergrund und der gewählten Tastatur. Andere Kopien kommen deshalb
  an, wenn du Copyard oder seine Tastatur öffnest.

## Einen Clip finden, indem du ihn beschreibst

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/ask-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark.webp">
    <img src="../../docs/images/ask-light.webp" width="410" alt="„links from yesterday“ (Links von gestern) lässt zwei Links in der Liste, „pictures from Chrome“ (Bilder aus Chrome) das einzige Bild aus Chrome.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/meaning-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark.webp">
    <img src="../../docs/images/meaning-light.webp" width="410" alt="Kein Clip enthält das Wort „vacation“ (Urlaub), aber die Suche findet einen, in dem „Holiday in Lisbon“ (Ferien in Lissabon) steht.">
  </picture>
</p>

- **Sag, woran du dich erinnerst:** „links from yesterday“ (Links von gestern), „screenshots from Chrome last
  week“ (Screenshots aus Chrome von letzter Woche), „code from 3 days ago“ (Code von vor 3 Tagen). Copyard
  versteht Englisch und Türkisch, und die Liste folgt, während du tippst.
- **Suche nach Bedeutung:** „vacation“ (Urlaub) findet die Notiz über „holiday“ (Ferien), und „car“ (Auto) findet
  eine über „vehicle“ (Fahrzeug). Das geht offline, mit einer Wortliste, die du in den Einstellungen bekommst
  (10 MB).
- **Suche in Bildern:** Auch der Text in einem Bild wird gefunden, unter Windows und macOS.
- Akzente, Großbuchstaben und Tippfehler stören nicht.
- <kbd>Alt</kbd>+<kbd>Enter</kbd> zeigt, was du um dieselbe Zeit noch kopiert hast.
- `type:image in:work since:7d` sagt es ganz genau.

## Ordner, die lernen, mit KI auf deinem Computer

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/folders-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark.webp">
    <img src="../../docs/images/folders-light.webp" width="410" alt="Zwei Clips kommen in den Ordner „Lisbon“ (Lissabon). Der nächste passende Clip bringt einen Vorschlag für diesen Ordner mit, und ein Klick nimmt ihn an.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/island-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/island-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/island-dark.webp">
    <img src="../../docs/images/island-light.webp" width="410" alt="Nach dem Kopieren bietet eine kleine Anzeige oben am Bildschirm den Ordner „Lisbon“ (Lissabon) an, und ein Klick legt den Clip dort ab. Später zeigt die Anzeige, welcher Clip als Nächstes eingefügt wird.">
  </picture>
</p>

- **Gruppen entstehen von selbst.** Von der ersten Kopie an erkennt Copyard, worum es in einem Clip geht, und zeigt
  die Gruppen im Panel: Code, KI-Prompts, Einkaufen, Geld, Reisen, Rezepte und mehr. Du musst dafür nichts tun. Ein
  Clip, der zu keiner davon gut passt, bleibt, wo er ist.
- **Es lernt von dir.** Leg ein paar Clips in einen Ordner, und Copyard bietet diesen Ordner für den nächsten an, der
  passt: in der Liste oder in einer kleinen Anzeige oben am Bildschirm. Ein Klick nimmt den Vorschlag an.
- **Es bleibt bei dir.** Das alles richtet sich nach den Wörtern eines Clips, seiner App und seiner Website. Es ist
  kein Chatbot und kein großes Sprachmodell, und nichts verlässt dafür deinen Computer.
- **Regeln** sortieren ohne Nachfrage: alles aus einer App, von einer Website oder mit einem bestimmten Wort.
- Ordner können Ordner enthalten. Angeheftete Clips, Namen und Notizen halten Wichtiges griffbereit, und was du
  gelöscht, verschoben oder angeheftet hast, kannst du rückgängig machen.

## Einfügen, wie du willst

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/form-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/form-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/form-dark.webp">
    <img src="../../docs/images/form-light.webp" width="410" alt="Ein Clip mit Name, E-Mail-Adresse und Telefonnummer füllt ein Formular aus. Jedes Strg+V fügt die nächste Zeile in das nächste Feld ein.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/stack-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark.webp">
    <img src="../../docs/images/stack-light.webp" width="410" alt="Drei Zeilen werden nacheinander kopiert. Dann fügt Strg+V sie in derselben Reihenfolge in eine Notiz ein.">
  </picture>
</p>

- **Ein Formular mit einer Kopie ausfüllen.** Drücke <kbd>Strg</kbd>+<kbd>Enter</kbd> auf einem Clip mit mehreren
  Zeilen oder Zellen, und jedes <kbd>Strg</kbd>+<kbd>V</kbd> fügt die nächste ein.
- **Erst sammeln, dann einfügen.** Kopiere mehrere Dinge, ohne hin und her zu wechseln, und füge sie in derselben
  Reihenfolge ein.
- **Unterwegs ändern:** ohne Formatierung, in Großbuchstaben, mit sortierten Zeilen, als ordentliches JSON oder ein
  Link ohne seine Tracking-Codes.
- Zieh Clips in andere Apps, oder lass Copyard sie eintippen, wo Einfügen nicht erlaubt ist (Windows).

Magst du es kleiner? Neben dem breiten Panel gibt es ein Menü, das am Mauszeiger aufgeht. Eine Zahl fügt einen Clip
ein, und die Ordner öffnen sich daneben. <kbd>Strg</kbd>+<kbd>B</kbd> wechselt zwischen beiden.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/menu-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark.webp">
    <img src="../../docs/images/menu-light.webp" width="640" alt="Das kleine Menü von Copyard: neun Clips mit Nummern, darunter die Ordner. Ein kopiertes Bild wird groß gezeigt, dann öffnet sich der Ordner „Work“ (Arbeit) neben dem Menü.">
  </picture>
</p>

## Screenshots und die Wörter darin

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/screenshot-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark.webp">
    <img src="../../docs/images/screenshot-light.webp" width="830" alt="Jemand wählt einen Teil des Bildschirms, macht eine Kartennummer unkenntlich, zeichnet einen Pfeil zu einem Buchungscode und schreibt „Needed at the gate“ (Wird am Gate gebraucht) daneben.">
  </picture>
</p>

- **Wähle ein Fenster oder einen Teil des Bildschirms**, zeichne Pfeile, Rahmen, Text und Nummern darauf und mach
  unkenntlich, was niemand sehen soll. Dann kopiere oder speichere es. Das geht unter Windows und unter Linux mit
  X11.
- **Kopiere Wörter, die du nicht markieren kannst** (OCR): Zieh einen Rahmen um sie, in einem Video, einem Foto oder
  einer gescannten Seite (Windows).
- **Behalte es im Blick:** Ein Screenshot oder ein Clip kann auf dem Bildschirm bleiben, über allen Fenstern, während
  du damit arbeitest.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/words-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/words-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/words-dark.webp">
    <img src="../../docs/images/words-light.webp" width="410" alt="Jemand zieht in einem Video einen Rahmen um ein Straßenschild, und Copyard liest die Wörter darauf.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/keep-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark.webp">
    <img src="../../docs/images/keep-light.webp" width="410" alt="Ein kopierter Buchungscode bleibt als kleine Karte über den anderen Fenstern, während ihn jemand in ein Formular tippt.">
  </picture>
</p>

## Ein MCP-Server für Claude, Codex und Cursor

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/assistants-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark.webp">
    <img src="../../docs/images/assistants-light.webp" width="410" alt="Ein Assistent wird gefragt: „When do we land, and where do I sit?“ (Wann landen wir, und wo sitze ich?). Er sieht im Ordner „Lisbon“ (Lissabon) nach, dem einzigen, den er lesen darf, und antwortet.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/terminal-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark.webp">
    <img src="../../docs/images/terminal-light.webp" width="410" alt="In einem Terminal listet „copyard search lisbon“ drei Clips auf, und „copyard copy 18“ legt einen davon wieder in die Zwischenablage.">
  </picture>
</p>

Copyard spricht das [Model Context Protocol](https://modelcontextprotocol.io). So kann ein Assistent etwas in deinen
Clips nachsehen oder einen neuen speichern. Frag Claude nach „der Adresse, die ich am Montag kopiert habe“.

- Das ist aus, bis du es erlaubst, und du wählst, welche Ordner die Assistenten sehen.
- Passwörter, Schlüssel und Clips aus Apps, die du ausgeschlossen hast, bekommen sie nie.
- Die Einstellungen zeigen, was jeder Assistent gesucht und gelesen hat. Denk daran, dass ein Assistent das, was er
  liest, meist an die Firma schickt, die ihn betreibt.

In den Einstellungen stehen die Zeilen, die Claude Code, Claude Desktop, Codex und Cursor verbinden. In einem
Terminal gibt `copyard mcp --setup claude-code` sie aus.

## Ein Zwischenablageverlauf für das Terminal

```sh
copyard search links from yesterday
copyard search in:work type:link --json
git diff | copyard add
copyard copy 42
```

Jeder Befehl gibt einfachen Text für dich aus oder JSON für ein Skript. `copyard help` erklärt sie alle, und
`copyard guide` zeigt, was die App kann.

## Passend zu deinem Bildschirm

<p align="center">
  <img src="../../docs/images/glass.webp" width="830" alt="Das Fenster von Copyard über zwei anderen. An den Rändern des Glases wird der Text dahinter gebogen und umgedreht.">
</p>

- **Im Notch.** Auf einem MacBook wächst nach dem Kopieren eine kleine Anzeige aus dem Notch: links der Kamera die App,
  rechts eine Tasche. Auf jedem anderen Bildschirm kommt sie aus dem oberen Rand.
- **Liquid Glass.** Ab macOS 26 ist es das Glas des Systems. Unter Windows bricht Copyard das Licht an den Rändern des
  Fensters selbst, sobald du das in den Einstellungen einschaltest.

## Von Anfang an privat

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/passwords-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark.webp">
    <img src="../../docs/images/passwords-light.webp" width="410" alt="Ein kopiertes Passwort wird in der Liste zu Punkten. Einen Tag später ist es weg, und die anderen Clips sind noch da.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/unseen-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark.webp">
    <img src="../../docs/images/unseen-light.webp" width="410" alt="Zwei Bildschirme während eines Videoanrufs. Auf deinem öffnet sich das Panel von Copyard, und die anderen sehen es nicht.">
  </picture>
</p>

- Copyard hat kein Konto und keine Telemetrie. Es geht ins Internet für neue Versionen, wenn du sie willst, für Wortlisten
  und Sprachen, wenn du danach fragst, und zu deinen anderen Geräten, sobald du sie verbunden hast.
- Was ein Passwortmanager als privat markiert, wird nicht aufgezeichnet. Text, der wie ein Passwort aussieht, ist in
  der Liste verborgen und wird, wenn du das einschaltest, einen Tag nach der letzten Nutzung gelöscht.
- Ein Schalter verbirgt das Panel vor den anderen, wenn du deinen Bildschirm teilst (Windows).
- Du kannst Apps auslassen und die Aufzeichnung pausieren.

[Was Copyard speichert und wo](../../docs/privacy.md)

<a id="download"></a>

## Herunterladen

| System | Datei | |
| --- | --- | --- |
| **Windows** 10 und 11 | [**Installationsprogramm (.exe)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe) | Für die meisten. Es braucht keine Administratorrechte. |
| | [Paket (.msi)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64.msi) | Zum Installieren für alle Benutzer eines Computers oder auf vielen Computern. |
| | [Portabel (.zip)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-portable.zip) | Läuft aus jedem Ordner und kann seine Clips dort behalten. |
| **macOS** 13 oder neuer | [**Disk-Image (.dmg)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg) | Für Apple-Chips und Intel. |
| **Linux** (x86-64) | [**AppImage**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.AppImage) | Eine Datei für die meisten Distributionen. |
| | [.deb](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.deb) | Debian, Ubuntu, Mint und andere. |
| | [.rpm](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.rpm) | Fedora, openSUSE und andere. |
| | [.tar.gz](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.tar.gz) | Nur die Dateien. |
| **Android** 10 oder neuer | [**App (.apk)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk) | Für Handys und Tablets mit 64-Bit-ARM-Prozessor, also fast alle. |

Jede [Version](https://github.com/umutkocak/copyard/releases) listet ihre Änderungen auf und hat die Prüfsummen ihrer
Dateien. Unter Windows fragt das Installationsprogramm, ob Copyard sich selbst aktuell halten und mit Windows starten
darf. Beides sind auch Schalter in den Einstellungen.

Copyard spricht English, Deutsch, Español, Français, Português (Brasil), Türkçe und 简体中文 und beginnt mit der
Sprache deines Systems. [Eine weitere Sprache](../../CONTRIBUTING.md#translate-copyard) ist eine einzige Datei.

<details>
<summary><b>Dein System wird dich warnen. Hier steht, warum, und was du tun kannst.</b></summary>

<br>

Copyard ist noch nicht signiert, denn die Zertifikate kosten Geld, das ein neues Projekt nicht hat. Deshalb sagen die
Systeme, dass sie nicht wissen, wer es gemacht hat.

- **Windows:** Wenn „Der Computer wurde durch Windows geschützt“ erscheint, wähle **Weitere Informationen** und dann
  **Trotzdem ausführen**.
- **macOS:** Öffne Copyard einmal und klicke in der Warnung auf **Fertig**. Öffne dann **Systemeinstellungen**,
  **Datenschutz & Sicherheit**, scrolle nach unten und wähle **Dennoch öffnen**.
- **Linux:** Markiere das AppImage als ausführbar, in seinen Eigenschaften oder mit `chmod +x`.
- **Android:** Erlaube deinem Browser oder Dateimanager, Apps zu installieren, wenn das Handy fragt. Kennt Play Protect Copyard
  nicht, wähle **Trotzdem installieren**.

Um sicherzugehen, dass eine Datei aus diesem Repository kommt und unterwegs nicht verändert wurde, führe
`gh attestation verify <file> --repo umutkocak/copyard` mit der [GitHub CLI](https://cli.github.com) aus.

</details>

Beim ersten Start liegen ein paar Clips in der Liste, die zeigen, wie alles funktioniert. Wenn eine andere App das
Tastenkürzel schon nutzt, sagt Copyard das und nimmt ein ähnliches, bis es frei ist. Nicht alles funktioniert auf jedem
System: [Diese Tabelle](../../docs/architecture.md#what-differs-between-systems) zeigt die Unterschiede.

## Vergleich mit anderen Zwischenablage-Managern

| | Copyard 0.3 | [Ditto](https://github.com/sabrogden/Ditto) 3.25 | [CopyQ](https://github.com/hluk/CopyQ) 17.0 | [Maccy](https://github.com/p0deje/Maccy) 2.8 | [EcoPaste](https://github.com/ayangweb/EcoPaste) 2.4 | [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 2.1 |
| --- | --- | --- | --- | --- | --- | --- |
| Systeme | Windows, macOS, Linux, Android | Windows | Windows, macOS, Linux | macOS | Windows, macOS, Linux | Windows, macOS |
| Lernt, in welchen Ordner ein Clip gehört | **Ja** | Nein | Nein | Nein | Nein | Nein |
| Ordner in Ordnern | **Ja** | **Ja** | **Ja** | Nein | Nein | Nein |
| Suche nach Bedeutung, offline | **Ja**, als Option | Nein | Nein | Nein | Nein | Nein |
| Suche verzeiht Tippfehler | **Ja** | Nein | Nein | **Ja**, als Option | Nein | Nein |
| Suche findet die Wörter in Bildern | Windows, macOS | Nein | Nein | **Ja** | Nein | Mit einer Erweiterung |
| Kopien sammeln und der Reihe nach einfügen | **Ja** | Nein | Mit einem Skript | Nein | Nein | Nein |
| Nur einen Teil eines Clips einfügen, etwa eine Telefonnummer | **Ja** | Aus der Vorschau kopieren | Aus der Vorschau kopieren | Nein | Aus der Vorschau kopieren | **Ja** |
| Den Text ändern, etwa in Großbuchstaben | **Ja** | **Ja** | Mit einem Skript | Nein | Nein | Teilweise |
| Verbirgt Passwörter und Schlüssel, die es erkennt | **Ja** | Nur eigene Muster | Mit einem Skript | Nur eigene Muster | **Ja** | **Ja** |
| Lässt aus, was Passwortmanager markieren | **Ja** | Nur die ältere Markierung | **Ja** | **Ja** | Nein | **Ja** |
| Screenshots mit Pfeilen, Text und Weichzeichner | Windows, Linux (X11) | Nein | Nein | Nein | Nein | Mit einer Erweiterung |
| MCP-Server für KI-Assistenten | **Ja** | Nein | Nein | Nein | Nein | Nein |
| Clips im Terminal suchen und hinzufügen | **Ja** | Nur einen einfügen | **Ja** | Nein | Nein | Nein |
| Eigene Skripte oder Plug-ins | Nein | **Ja** | **Ja** | Apple Kurzbefehle | Nein | Nein |
| Abgleich zwischen Computern | **Ja**, direkt | Lokales Netzwerk | Geteilter Ordner | Nein | Nein | **Ja** |
| Sprachen der App | 7 | 29 | 35 | 33 | 2 | 2 |
| Installationsprogramme für das System signiert | Nein | **Ja** | Nein | **Ja** | Nein | Nein |

Geprüft am 26. Dezember 2026 im Quellcode und in den Dokumenten dieser Versionen. „Nein“ heißt, dass die App selbst es
nicht mitbringt. Wenn etwas falsch oder veraltet ist,
[eröffne bitte ein Issue](https://github.com/umutkocak/copyard/issues/new/choose).

Copyard ist neu, während sich viele seit Jahren auf Ditto, CopyQ und Maccy verlassen. Wenn du eigene Skripte brauchst, ist eine der anderen Apps heute die bessere Wahl.

## Umstieg von einer anderen App

- **Ditto, CopyQ, Maccy, EcoPaste oder KwikPaste:** Deine alten Clips können mitkommen. Öffne **Import und Export** in
  den Einstellungen oder führe `copyard import ditto` aus.
- **Der Zwischenablageverlauf von Windows** (<kbd>Win</kbd>+<kbd>V</kbd>): Dieselbe Seite importiert, was Windows sich
  noch gemerkt hat.
- **Flameshot, ShareX oder Greenshot:** Copyard kann sie ersetzen, wenn du Teile des Bildschirms markierst und teilst.
  Es nimmt keine Videos auf und macht keine Bilder von ganzen Seiten, die gescrollt werden.
- **ClipClip:** Sein Verlauf ist verschlüsselt, deshalb können nur die Clips mitkommen, die du gespeichert hast. Wähle
  den Ordner damit unter **Import und Export**.

## Tasten

| Tasten | Was sie tun |
| --- | --- |
| <kbd>Enter</kbd> | Einfügen |
| <kbd>Umschalt</kbd>+<kbd>Enter</kbd> | Ohne Formatierung einfügen |
| <kbd>Strg</kbd>+<kbd>Enter</kbd> | Zeilen oder Zellen einzeln einfügen |
| <kbd>1</kbd> bis <kbd>9</kbd> | Den Clip mit dieser Nummer einfügen. Im breiten Panel mit <kbd>Strg</kbd> |
| <kbd>Leertaste</kbd> | Den ganzen Clip zeigen |
| <kbd>Tab</kbd> | Die getippten Wörter in einen Filter verwandeln oder zum nächsten Ordner gehen |
| <kbd>Alt</kbd>+<kbd>Enter</kbd> | Zeigen, was du um dieselbe Zeit kopiert hast |
| <kbd>Strg</kbd>+<kbd>P</kbd> | Anheften |
| <kbd>Strg</kbd>+<kbd>Umschalt</kbd>+<kbd>P</kbd> | Auf dem Bildschirm lassen |
| <kbd>Strg</kbd>+<kbd>G</kbd> | In einen Ordner verschieben |
| <kbd>Strg</kbd>+<kbd>E</kbd> | Bearbeiten |
| <kbd>Strg</kbd>+<kbd>K</kbd> | Alles andere, was mit einem Clip geht |
| <kbd>Strg</kbd>+<kbd>B</kbd> | Zwischen Panel und Menü wechseln |

Auf einem Mac gilt <kbd>⌘</kbd>, wo in dieser Tabelle <kbd>Strg</kbd> steht. In den Einstellungen stehen alle Tasten.

<a id="speed"></a>

## Geschwindigkeit

Gemessen am 26. Dezember 2026 mit einem Release-Build unter Windows 11, mit einem Ryzen 9 7900X3D, einer Radeon RX 7800 XT
und einem 4K-Monitor. Die Zeit läuft von dem Moment, in dem Copyard vom Tastenkürzel erfährt, bis das Panel mit allem
darin zu sehen ist.

| | Zeit |
| --- | --- |
| Das Panel öffnet sich | 12 ms (Median aus 19 Öffnungen) |
| Das Panel öffnet sich mit 100.000 Clips | 11 bis 14 ms (5 Öffnungen) |
| Dasselbe nach einer Pause | 19 bis 20 ms (2 Öffnungen) |
| Copyard startet | 0,2 s |

Ein paar Sekunden, nachdem du das Panel geschlossen hast, gibt Copyard Speicher zurück. Deshalb dauert das erste Öffnen
nach einer Pause etwas länger. Während es wartet, liegen etwa 2 MB davon im RAM, reserviert sind etwa 50 MB, und es braucht höchstens 16 ms
Prozessorzeit in zehn Sekunden, mit verbundenen Geräten etwa 40 ms. Die Einstellungen zeigen unter „Info“ die Zahlen deines eigenen Computers.

## Fragen

**Ist Copyard kostenlos?** Ja. Es gibt keine kostenpflichtige Version, und der Code ist offen, unter der Apache License 2.0.

**Schickt die KI meine Clips irgendwohin?** Nein. Die Gruppen, die Ordnervorschläge, die Suche nach Bedeutung und das
Lesen von Bildern laufen alle auf deinem Computer, und sie funktionieren ohne Internet. Nur ein Assistent, den du selbst
verbindest, holt Clips aus Copyard heraus.

**Welche KI ist das?** Drei kleine Dinge. Eines kennt Wörter, Websites und Apps, die für ein Thema sprechen, in sieben
Sprachen, und bildet die Gruppen. Eines lernt aus den Clips, die du einsortierst, so wie ein Spamfilter aus deiner Mail
lernt. Das dritte ist eine Liste, die weiß, welche Wörter einander nahe sind, auf Englisch und Türkisch.

**Kann es meine Clips zwischen Computern abgleichen?** Ja, auch mit einem Android-Telefon. Verbinde sie in den
Einstellungen unter „Geräte“. Ohne das wird nichts irgendwohin gesendet.

**Verschickt die Tastatur, was ich tippe?** Nein. Sie errät, lernt und übersetzt auf dem Handy. Nur was du bei den GIFs
suchst, geht an KLIPY, und was du sprichst, an die Spracherkennung deines Handys.

**Gibt es eine App für das iPhone?** Noch nicht.

**Funktioniert es mit Wayland?** Größtenteils. Copyard zeigt dort seinen Verlauf, aber Wayland lässt Apps keine Tasten für
dich drücken, deshalb fügst du einen gewählten Clip mit <kbd>Strg</kbd>+<kbd>V</kbd> ein.

## Mach mit

Fehlerberichte, Ideen und Pull Requests sind willkommen. In [CONTRIBUTING.md](../../CONTRIBUTING.md) steht, wie du Copyard baust
und testest, und in [docs/architecture.md](../../docs/architecture.md), wie es innen funktioniert. Copyard wird unter Windows 11
entwickelt. Wenn du einen Mac oder Linux benutzt, hilft ein Tag mit Copyard und ein Bericht darüber, was nicht klappt, mehr
als der meiste Code.

Ein Stern hilft anderen, Copyard zu finden.

## Lizenz

Copyard wird von [Umut Koçak](https://github.com/umutkocak) gemacht und von allen, die
[mitmachen](https://github.com/umutkocak/copyard/graphs/contributors). Es ist freie Software unter der
[Apache License 2.0](../../LICENSE).
