<div align="center">

<img src="../../crates/copyard/assets/app/copyard-256.png" width="112" alt="Copyard'ın logosu: içinde klipler olan bir kot cebi">

# Copyard

**Bilgisayarınız ve telefonunuz için yerel yapay zekâlı pano yöneticisi; MCP sunucusu ve ekran görüntüsü aracıyla birlikte.**<br>
Ücretsiz ve açık kaynak. Windows, macOS, Linux ve Android için.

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

[<img src="../../docs/images/get-windows.svg" height="48" alt="Windows için indir">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe)
[<img src="../../docs/images/get-macos.svg" height="48" alt="macOS için indir">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg)
[<img src="../../docs/images/get-linux.svg" height="48" alt="Linux için indir">](#download)
[<img src="../../docs/images/get-android.svg" height="48" alt="Android için indir">](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk)

🌐 [Web sitesi](https://umutkocak.github.io/copyard/) · 📦 [Tüm indirmeler](#download) · ✨ [Yenilikler](../../CHANGELOG.md) · 🔒 [Gizlilik](../../docs/privacy.md)

<!-- languages -->
[English](../../README.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Português](README.pt-BR.md) · **Türkçe** · [简体中文](README.zh-CN.md)
<!-- /languages -->

<picture>
  <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark-still.webp">
  <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/tour-light-still.webp">
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/tour-dark.webp">
  <img src="../../docs/images/tour-light.webp" width="900" alt="Copyard'ın paneli. Kopyalanan bir tarif, Copyard'ın önerdiği klasöre tek tıkla gidiyor. Sonra aramaya “links from yesterday” (dünkü bağlantılar) yazılıyor ve listede iki bağlantı kalıyor.">
</picture>

</div>

Copyard; Windows, macOS, Linux ve Android için ücretsiz ve açık kaynak bir pano yöneticisi ve ekran görüntüsü aracıdır.
Kopyaladığınız her şeyi saklar, tarif ettiğinizde de bulup getirir. Kendi bilgisayarınızda çalışan küçük bir
yapay zekâ yeni kliplere klasör önerir. İzin verirseniz Claude, Codex ve Cursor da MCP üzerinden kliplerinizde
arama yapabilir. Hesap yok, bulut yok. Bir cihazda kopyaladığınız şey, bir an sonra diğerlerinde de olur.

Her zamanki gibi kopyalayın. <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>V</kbd> tuşlarına (Mac'te
<kbd>⌘</kbd>+<kbd>⇧</kbd>+<kbd>V</kbd>) basıp bir klip seçin; Copyard onu geldiğiniz uygulamaya yapıştırır.
Panel, kısayoldan yaklaşık 12 milisaniye sonra karşınızdadır, 100.000 kliple bile
([nasıl ölçüldü](#speed)). Copyard Rust ile yazıldı; pencerelerini web görünümü kullanmadan ekran kartında çizer.

## Tüm cihazlarınızda aynı klipler

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/devices-dark.webp">
    <img src="../../docs/images/devices-light.webp" width="900" alt="Bir bilgisayarın ve bir telefonun klipleri yan yana. İkisi de aynı: bir bağlantı, biraz kod, yeşil bir renk, gün batımı resmi ve bir mesaj.">
  </picture>
</p>

- **Birinde kopyalayın, diğerinde yapıştırın.** Bilgisayarlarınızı ve Android telefonunuzu bir kez bağlayın: kodu tarayın
  ya da iki ekrandaki sayıyı karşılaştırın. Birinde kopyaladığınız, klasörü, sabitlemesi ve adıyla az sonra diğerlerindedir.
- **Doğrudan ve şifreli.** Cihazlar hesap olmadan birbirleriyle konuşur, aradaki hiç kimse klipleri okuyamaz. Birbirlerini
  ağınızda bulurlar. “Her yerde”yi açarsanız, dışarıdayken [iroh](https://www.iroh.computer) projesinin sunucuları
  buluşmalarına yardım eder; onlar da klipleri görmez.
- Şifreler, anahtarlar ve kopyalanan dosyalar oldukları yerde kalır. Sildikleriniz her yerden silinir.

## Android için uygulama ve klavye

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/cards-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/cards-dark.webp">
    <img src="../../docs/images/cards-light.webp" width="410" alt="Telefondaki klipler, önce kart olarak, sonra her satırda bir klip olan liste olarak.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/swipe-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/swipe-dark.webp">
    <img src="../../docs/images/swipe-light.webp" width="410" alt="Birisi parmağını klavyenin harfleri üzerinde kaydırarak “Sounds great see you at eight” yazıyor.">
  </picture>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/translate-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/translate-dark.webp">
    <img src="../../docs/images/translate-light.webp" width="410" alt="Birisi İngilizce “We are at the station” yazıyor, sohbete İspanyolcası gidiyor.">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/looks-dark.webp">
    <img src="../../docs/images/looks-light.webp" width="410" alt="Klavyenin farklı renklerde dört görünümü.">
  </picture>
</p>

- **Klipleriniz bir bakışta,** ister kart ister liste olarak. Her yerden Paylaş ile ya da metin seçerek kaydedin.
  Açarsanız ekran görüntüleri de kendiliğinden klip olur.
- **İçinde klipleriniz olan bir klavye.** Bir dokunuş, klibi istediğiniz uygulamaya koyar; birkaç klip bir formu
  sırayla doldurur. Az önce kopyaladığınız şey tuşların üstünde bekler.
- **Yazı da yazar.** Harflerin üzerinde kaydırın, kelimelerinizi tamamlamasına izin verin ya da konuşun. Altı dil
  bilir, ikisini aynı anda kullanabilir ve sizin kelimelerinizi öğrenir.
- **Siz yazarken çevirir,** 19 dile ve internetsiz.
- **İstediğiniz gibi görünür:** duvar kâğıdınızın renkleriyle, tek renkle, renk geçişiyle ya da kendi resminizle.
  Yükseklik, sayı satırı ve yeri size kalmış.
- **GIF’ler ve çıkartmalar** [KLIPY](https://klipy.com)’den gelir, kendi ücretsiz anahtarınızla.
- **Yazdıklarınız telefonda kalır.** Ayrıca bir widget ve parmağınızla ya da yüzünüzle açılan bir kilit var.
- Android panoyu yalnızca öndeki uygulamaya ve seçili klavyeye gösterir. Bu yüzden diğer kopyalar, Copyard’ı ya da
  klavyesini açtığınızda gelir.

## Klipleri tarif ederek bulun

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/ask-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/ask-dark.webp">
    <img src="../../docs/images/ask-light.webp" width="410" alt="“links from yesterday” (dünkü bağlantılar) yazınca listede iki bağlantı, “pictures from Chrome” (Chrome görselleri) yazınca Chrome'dan gelen tek görsel kalıyor.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/meaning-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/meaning-dark.webp">
    <img src="../../docs/images/meaning-light.webp" width="410" alt="Hiçbir klipte “vacation” (gezi) sözcüğü geçmiyor, ama arama “Holiday in Lisbon” (Lizbon'da tatil) yazan klibi buluyor.">
  </picture>
</p>

- **Aklınızda ne kaldıysa onu yazın:** “dünkü bağlantılar”, “geçen hafta Chrome'dan gelen ekran görüntüleri”,
  “3 gün önceki kod”. Copyard Türkçe ve İngilizce anlar, siz yazdıkça liste de değişir.
- **Anlamıyla arayın:** “gezi” yazınca tatille ilgili notunuz, “araba” yazınca taşıtla ilgili olan bulunur. Bu,
  ayarlardan indirebileceğiniz bir kelime listesiyle (10 MB) internetsiz çalışır.
- **Görsellerin içinde arayın:** Windows ve macOS'ta görsellerdeki yazılar da bulunur.
- Aksanlı harfler, büyük harfler ve yazım hataları aramaya engel olmaz.
- <kbd>Alt</kbd>+<kbd>Enter</kbd>, aynı sıralarda başka neler kopyaladığınızı gösterir.
- Tam olarak ne istediğinizi belirtmek için `type:image in:work since:7d` yazabilirsiniz.

## Öğrenen klasörler ve bilgisayarınızda çalışan yapay zekâ

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/folders-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/folders-dark.webp">
    <img src="../../docs/images/folders-light.webp" width="410" alt="Lisbon klasörüne iki klip konuyor. Oraya uyan bir sonraki klip bu klasörün önerisiyle geliyor ve öneri tek tıkla kabul ediliyor.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/island-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/island-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/island-dark.webp">
    <img src="../../docs/images/island-light.webp" width="410" alt="Bir kopyadan sonra ekranın üstündeki küçük işaret Lisbon klasörünü öneriyor ve klip tek tıkla oraya gidiyor. Daha sonra işaret, sırada hangi klibin yapıştırılacağını gösteriyor.">
  </picture>
</p>

- **Gruplar kendiliğinden oluşur.** Copyard, ilk kopyadan itibaren bir klibin neyle ilgili olduğunu anlar ve
  grupları panelde listeler: kod, yapay zekâ istemleri, alışveriş, para, seyahat, tarifler ve daha fazlası. Sizin
  bir şey yapmanız gerekmez. Hiçbirine tam uymayan klip olduğu yerde kalır.
- **Sizden öğrenir.** Bir klasöre birkaç klip koyun; Copyard, oraya uyan bir sonraki klipte o klasörü önerir. Öneri
  listede ya da ekranın üstündeki küçük bir işarette görünür, tek tıkla kabul edersiniz.
- **Sizde kalır.** Bütün bunlar klipteki sözcüklere, klibin geldiği uygulamaya ve web sitesine göre yapılır. Bu bir
  sohbet botu ya da büyük dil modeli değildir ve bunun için bilgisayarınızdan hiçbir şey çıkmaz.
- **Kurallar** sormadan ayırır: bir uygulamadan ya da siteden gelen her şeyi, içinde belli bir sözcük geçen her şeyi.
- Klasörlerin içinde klasör olabilir. Sabitlemeler, adlar ve notlar önemli klipleri el altında tutar. Sildiğiniz,
  taşıdığınız ya da sabitlediğiniz klipleri eski hâline döndürebilirsiniz.

## Nasıl isterseniz öyle yapıştırın

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/form-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/form-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/form-dark.webp">
    <img src="../../docs/images/form-light.webp" width="410" alt="İçinde ad, e-posta adresi ve telefon numarası olan tek bir klip bir formu dolduruyor. Her Ctrl+V, sıradaki satırı sıradaki alana yapıştırıyor.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/stack-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/stack-dark.webp">
    <img src="../../docs/images/stack-light.webp" width="410" alt="Üç satır peş peşe kopyalanıyor. Sonra Ctrl+V bunları aynı sırayla bir nota yapıştırıyor.">
  </picture>
</p>

- **Tek kopyayla form doldurun.** Birkaç satırı ya da hücresi olan bir klipte <kbd>Ctrl</kbd>+<kbd>Enter</kbd>
  tuşlarına basın; her <kbd>Ctrl</kbd>+<kbd>V</kbd> sıradakini yapıştırır.
- **Toplayın, sonra yapıştırın.** Pencereler arasında gidip gelmeden birkaç şey kopyalayın, sonra aynı sırayla
  yapıştırın.
- **Yapıştırırken değiştirin:** biçimsiz, büyük harflerle, satırları sıralanmış, düzgün JSON olarak ya da takip
  kodlarından arındırılmış bir bağlantı olarak.
- Klipleri başka uygulamalara sürükleyin ya da yapıştırmanın kabul edilmediği yerlerde Copyard sizin için tuş tuş
  yazsın (Windows).

Daha küçüğünü mü seversiniz? Geniş panelin yanı sıra, işaretçinin olduğu yerde açılan bir menü de var. Rakam
tuşları klip yapıştırır, klasörler menünün yanında açılır. <kbd>Ctrl</kbd>+<kbd>B</kbd> ikisi arasında geçiş yapar.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/menu-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/menu-dark.webp">
    <img src="../../docs/images/menu-light.webp" width="640" alt="Copyard'ın küçük menüsü: numaralı dokuz klip, altlarında klasörler. Kopyalanan bir görsel büyük gösteriliyor, sonra Work klasörü menünün yanında açılıyor.">
  </picture>
</p>

## Ekran görüntüleri ve içlerindeki yazılar

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/screenshot-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/screenshot-dark.webp">
    <img src="../../docs/images/screenshot-light.webp" width="830" alt="Ekranın bir bölümü seçiliyor, bir kart numarası bulanıklaştırılıyor, bir rezervasyon koduna ok çiziliyor ve yanına “Needed at the gate” (Kapıda gerekli) yazılıyor.">
  </picture>
</p>

- **Bir pencereyi ya da ekranın bir bölümünü seçin**, üstüne ok, çerçeve, metin ve numara ekleyin, kimsenin görmemesi
  gerekeni bulanıklaştırın. Sonra kopyalayın ya da kaydedin. Bu, Windows'ta ve X11 kullanan Linux'ta çalışır.
- **Seçemediğiniz yazıları kopyalayın** (OCR): bir videoda, fotoğrafta ya da taranmış sayfada yazının çevresine çerçeve
  çizin (Windows).
- **Göz önünde tutun:** bir ekran görüntüsü ya da klip, siz onunla çalışırken ekranda, tüm pencerelerin üstünde
  kalabilir.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/words-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/words-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/words-dark.webp">
    <img src="../../docs/images/words-light.webp" width="410" alt="Bir videodaki sokak tabelasının çevresine çerçeve çiziliyor ve Copyard üstündeki yazıyı okuyor.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/keep-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/keep-dark.webp">
    <img src="../../docs/images/keep-light.webp" width="410" alt="Kopyalanan bir rezervasyon kodu, bir forma yazılırken küçük bir kart olarak diğer pencerelerin üstünde duruyor.">
  </picture>
</p>

## Claude, Codex ve Cursor için MCP sunucusu

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/assistants-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/assistants-dark.webp">
    <img src="../../docs/images/assistants-light.webp" width="410" alt="Bir asistana “When do we land, and where do I sit?” (Ne zaman iniyoruz ve nerede oturuyorum?) diye soruluyor. Asistan, okuyabildiği tek klasör olan Lisbon klasörüne bakıp yanıtlıyor.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/terminal-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/terminal-dark.webp">
    <img src="../../docs/images/terminal-light.webp" width="410" alt="Terminalde “copyard search lisbon” üç klip listeliyor, “copyard copy 18” ise bunlardan birini yeniden panoya koyuyor.">
  </picture>
</p>

Copyard, [Model Context Protocol](https://modelcontextprotocol.io) ile çalışır. Böylece bir asistan kliplerinizde bir
şeye bakabilir ya da yeni bir klip kaydedebilir. Claude'a “pazartesi kopyaladığım adres neydi?” diye sorun.

- Siz izin verene kadar kapalıdır ve asistanların hangi klasörleri göreceğini siz seçersiniz.
- Parolaları, anahtarları ve hariç tuttuğunuz uygulamalardan gelen klipleri hiçbir zaman almazlar.
- Ayarlar, her asistanın neleri aradığını ve okuduğunu listeler. Bir asistanın okuduklarını genelde onu işleten
  şirkete gönderdiğini unutmayın.

Claude Code, Claude Desktop, Codex ve Cursor'ı bağlamak için gereken satırlar ayarlarda yazar. Terminalde
`copyard mcp --setup claude-code` komutu da bunları gösterir.

## Terminal için pano geçmişi

```sh
copyard search dünkü bağlantılar
copyard search in:work type:link --json
git diff | copyard add
copyard copy 42
```

Her komut size düz metin, betiklere JSON verir. `copyard help` hepsini açıklar, `copyard guide` uygulamanın neler
yapabildiğini gösterir.

## Ekranınıza göre

<p align="center">
  <img src="../../docs/images/glass.webp" width="830" alt="Copyard'ın paneli iki pencerenin üstünde. Camın kenarlarında arkadaki yazı bükülüp ters dönüyor.">
</p>

- **Çentiğin içinde.** MacBook'ta bir şey kopyalayınca çentikten küçük bir işaret çıkar: uygulama kameranın solunda, cep
  sağında. Diğer tüm ekranlarda üst kenardan gelir.
- **Liquid Glass.** macOS 26 ve sonrasında sistemin kendi camıdır. Windows'ta ise ayarlardan açtığınızda panelin
  kenarlarında ışığı Copyard kendisi büker.

## Gizlilik en baştan düşünüldü

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/passwords-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/passwords-dark.webp">
    <img src="../../docs/images/passwords-light.webp" width="410" alt="Kopyalanan bir parola listede noktalara dönüşüyor. Bir gün sonra silinmiş oluyor, diğer klipler ise yerinde duruyor.">
  </picture>
  <picture>
    <source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark-still.webp">
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/images/unseen-light-still.webp">
    <source media="(prefers-color-scheme: dark)" srcset="../../docs/images/unseen-dark.webp">
    <img src="../../docs/images/unseen-light.webp" width="410" alt="Görüntülü görüşme sırasında iki ekran. Copyard'ın paneli sizin ekranınızda açılıyor, diğerleri onu görmüyor.">
  </picture>
</p>

- Copyard'da hesap da telemetri de yoktur. İnternete, isterseniz yeni sürümler için, siz istediğinizde kelime listeleri ve
  diller için, bir de bağladıysanız diğer cihazlarınıza ulaşmak için bağlanır.
- Parola yöneticilerinin özel olarak işaretledikleri kaydedilmez. Parolaya benzeyen metinler listede gizlenir. İsterseniz
  son kullanımınızdan bir gün sonra silinmelerini de açabilirsiniz.
- Ekranınızı paylaşırken paneli tek bir ayarla diğerlerinden gizleyebilirsiniz (Windows).
- Uygulamaları hariç tutabilir, kaydı duraklatabilirsiniz.

[Copyard neleri, nerede saklar?](../../docs/privacy.md)

<a id="download"></a>

## İndirme

| Sistem | Dosya | |
| --- | --- | --- |
| **Windows** 10 ve 11 | [**Kurulum programı (.exe)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-setup.exe) | Çoğu kişi için. Yönetici izni gerektirmez. |
| | [Paket (.msi)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64.msi) | Bir bilgisayarın tüm kullanıcılarına ya da çok sayıda bilgisayara kurmak için. |
| | [Taşınabilir (.zip)](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-windows-x64-portable.zip) | Herhangi bir klasörden çalışır, kliplerini de orada tutabilir. |
| **macOS** 13 ve sonrası | [**Disk görüntüsü (.dmg)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-macos-universal.dmg) | Apple Silicon ve Intel için. |
| **Linux** (x86-64) | [**AppImage**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.AppImage) | Çoğu dağıtım için tek dosya. |
| | [.deb](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.deb) | Debian, Ubuntu, Mint ve diğerleri. |
| | [.rpm](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.rpm) | Fedora, openSUSE ve diğerleri. |
| | [.tar.gz](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-linux-x64.tar.gz) | Yalnızca dosyaların kendisi. |
| **Android** 10 ve sonrası | [**Uygulama (.apk)**](https://github.com/umutkocak/copyard/releases/latest/download/Copyard-android-arm64.apk) | 64 bit ARM işlemcili telefon ve tabletler için, yani neredeyse hepsi. |

Her [sürümün](https://github.com/umutkocak/copyard/releases) sayfasında değişiklikler ve dosyaların sağlama toplamları
yer alır. Windows'ta kurulum programı, Copyard'ın kendini güncel tutup tutmayacağını ve Windows ile başlayıp
başlamayacağını sorar. İkisini de ayarlardan değiştirebilirsiniz.

Copyard'ı English, Deutsch, Español, Français, Português (Brasil), Türkçe ve 简体中文 dillerinde kullanabilirsiniz;
sisteminizin diliyle başlar. [Yeni bir dil](../../CONTRIBUTING.md#translate-copyard) için tek bir dosya yeter.

<details>
<summary><b>Sisteminiz sizi uyaracak. Nedeni ve yapmanız gerekenler burada.</b></summary>

<br>

Copyard henüz imzalı değil, çünkü sertifikalar paralı ve yeni bir projenin buna ayıracak bütçesi yok. Bu yüzden
sistemler, onu kimin yaptığını bilmediklerini söyler.

- **Windows:** “Windows kişisel bilgisayarınızı korudu” uyarısı çıkınca önce **Ek bilgi**, sonra **Yine de çalıştır**
  seçeneğine tıklayın.
- **macOS:** Copyard'ı bir kez açın ve uyarıda **Bitti** düğmesine tıklayın. Ardından **Sistem Ayarları** içinde
  **Gizlilik ve Güvenlik** bölümünü açın, aşağı kaydırın ve **Yine de Aç** düğmesine tıklayın.
- **Linux:** AppImage dosyasını, özelliklerinden ya da `chmod +x` ile çalıştırılabilir yapın.
- **Android:** telefon sorduğunda tarayıcınızın ya da dosya yöneticinizin uygulama yüklemesine izin verin. Play Protect Copyard’ı
  tanımazsa **Yine de yükle**’yi seçin.

Bir dosyanın bu depodan geldiğinden ve yolda değiştirilmediğinden emin olmak için [GitHub CLI](https://cli.github.com)
ile `gh attestation verify <dosya> --repo umutkocak/copyard` komutunu çalıştırın.

</details>

İlk açılışta listede, her şeyin nasıl çalıştığını gösteren birkaç klip bulursunuz. Kısayolu başka bir uygulama
kullanıyorsa Copyard bunu söyler ve kısayol boşalana kadar benzer birini kullanır. Her şey her sistemde çalışmaz;
farkları [bu tablo](../../docs/architecture.md#what-differs-between-systems) gösterir.

## Diğer pano yöneticileriyle karşılaştırma

| | Copyard 0.3 | [Ditto](https://github.com/sabrogden/Ditto) 3.25 | [CopyQ](https://github.com/hluk/CopyQ) 17.0 | [Maccy](https://github.com/p0deje/Maccy) 2.8 | [EcoPaste](https://github.com/ayangweb/EcoPaste) 2.4 | [KwikPaste](https://github.com/ManSanDADADA/KwikPaste) 2.1 |
| --- | --- | --- | --- | --- | --- | --- |
| Sistemler | Windows, macOS, Linux, Android | Windows | Windows, macOS, Linux | macOS | Windows, macOS, Linux | Windows, macOS |
| Klibin hangi klasöre ait olduğunu öğrenme | **Evet** | Hayır | Hayır | Hayır | Hayır | Hayır |
| Klasör içinde klasör | **Evet** | **Evet** | **Evet** | Hayır | Hayır | Hayır |
| Anlama göre arama, internetsiz | **Evet**, isteğe bağlı | Hayır | Hayır | Hayır | Hayır | Hayır |
| Yazım hatalarını hoş gören arama | **Evet** | Hayır | Hayır | **Evet**, isteğe bağlı | Hayır | Hayır |
| Görsellerdeki yazıları bulan arama | Windows, macOS | Hayır | Hayır | **Evet** | Hayır | Eklentiyle |
| Kopyaları toplayıp sırayla yapıştırma | **Evet** | Hayır | Betikle | Hayır | Hayır | Hayır |
| Klibin tek bir parçasını yapıştırma, örneğin telefon numarasını | **Evet** | Önizlemeden kopyalama | Önizlemeden kopyalama | Hayır | Önizlemeden kopyalama | **Evet** |
| Metni değiştirme, örneğin büyük harfe çevirme | **Evet** | **Evet** | Betikle | Hayır | Hayır | Kısmen |
| Tanıdığı parola ve anahtarları gizleme | **Evet** | Yalnızca kendi kalıplarınızla | Betikle | Yalnızca kendi kalıplarınızla | **Evet** | **Evet** |
| Parola yöneticilerinin işaretlediklerini atlama | **Evet** | Yalnızca eski işareti | **Evet** | **Evet** | Hayır | **Evet** |
| Oklu, metinli ve bulanıklaştırmalı ekran görüntüsü | Windows, Linux (X11) | Hayır | Hayır | Hayır | Hayır | Eklentiyle |
| Yapay zekâ asistanları için MCP sunucusu | **Evet** | Hayır | Hayır | Hayır | Hayır | Hayır |
| Terminalde klip arama ve ekleme | **Evet** | Yalnızca bir klip yapıştırma | **Evet** | Hayır | Hayır | Hayır |
| Kendi betikleriniz ya da eklentileriniz | Hayır | **Evet** | **Evet** | Apple Kestirmeler | Hayır | Hayır |
| Bilgisayarlar arasında eşitleme | **Evet**, doğrudan | Yerel ağ | Paylaşılan klasör | Hayır | Hayır | **Evet** |
| Uygulamanın dil sayısı | 7 | 29 | 35 | 33 | 2 | 2 |
| Sistem için imzalanmış kurulum dosyaları | Hayır | **Evet** | Hayır | **Evet** | Hayır | Hayır |

26 Aralık 2026'da bu sürümlerin kaynak kodunda ve belgelerinde kontrol edildi. “Hayır”, uygulamanın bunu kendisinin
sunmadığı anlamına gelir. Yanlış ya da eskimiş bir şey görürseniz lütfen
[bir issue açın](https://github.com/umutkocak/copyard/issues/new/choose).

Copyard yeni; Ditto, CopyQ ve Maccy'ye ise insanlar yıllardır güveniyor. Kendi betiklerinize
ihtiyacınız varsa bugün için diğerlerinden biri daha iyi bir seçim.

## Başka bir uygulamadan geçiş

- **Ditto, CopyQ, Maccy, EcoPaste ya da KwikPaste:** eski klipleriniz de sizinle gelebilir. Ayarlarda **İçe ve dışa
  aktarma** sayfasını açın ya da `copyard import ditto` komutunu çalıştırın.
- **Windows'un pano geçmişi** (<kbd>Win</kbd>+<kbd>V</kbd>): aynı sayfa, Windows'un hâlâ hatırladıklarını da içe
  aktarır.
- **Flameshot, ShareX ya da Greenshot:** ekranın bölümlerini işaretleyip paylaşıyorsanız Copyard onların yerini alabilir.
  Video kaydetmez ve kaydırılan sayfaların tamamının görüntüsünü almaz.
- **ClipClip:** geçmişi şifrelidir, bu yüzden yalnızca kaydettiğiniz klipler gelebilir. **İçe ve dışa aktarma**
  sayfasında bu kliplerin bulunduğu klasörü seçin.

## Tuşlar

| Tuşlar | Ne yapar |
| --- | --- |
| <kbd>Enter</kbd> | Yapıştırır |
| <kbd>Shift</kbd>+<kbd>Enter</kbd> | Biçimsiz yapıştırır |
| <kbd>Ctrl</kbd>+<kbd>Enter</kbd> | Satırlarını ya da hücrelerini tek tek yapıştırır |
| <kbd>1</kbd> - <kbd>9</kbd> | Bu numaralı klibi yapıştırır. Geniş panelde <kbd>Ctrl</kbd> ile birlikte |
| <kbd>Boşluk</kbd> | Klibin tamamını gösterir |
| <kbd>Tab</kbd> | Yazdığınız sözcükleri filtreye dönüştürür ya da sonraki klasöre geçer |
| <kbd>Alt</kbd>+<kbd>Enter</kbd> | Aynı sıralarda kopyaladıklarınızı gösterir |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Sabitler |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>P</kbd> | Ekranda tutar |
| <kbd>Ctrl</kbd>+<kbd>G</kbd> | Bir klasöre taşır |
| <kbd>Ctrl</kbd>+<kbd>E</kbd> | Düzenler |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Bir kliple yapabileceğiniz diğer her şeyi gösterir |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | Panel ile menü arasında geçiş yapar |

Mac'te, bu tabloda <kbd>Ctrl</kbd> yazan yerlerde <kbd>⌘</kbd> kullanılır. Ayarlarda tüm tuşların listesi var.

<a id="speed"></a>

## Hız

26 Aralık 2026'da Windows 11'de, release derlemesiyle ölçüldü; bilgisayarda Ryzen 9 7900X3D, Radeon RX 7800 XT ve 4K
monitör vardı. Süre, Copyard'ın kısayolu aldığı andan panelin içindeki her şeyle göründüğü ana kadar geçen zamandır.

| | Süre |
| --- | --- |
| Panelin açılması | 12 ms (19 açılışın medyanı) |
| Panelin 100.000 kliple açılması | 11-14 ms (5 açılış) |
| Aynısı, bir aradan sonra | 19-20 ms (2 açılış) |
| Copyard'ın başlaması | 0,2 sn |

Paneli kapattıktan birkaç saniye sonra Copyard belleği geri verir, bu yüzden bir aradan sonraki ilk açılış biraz daha
uzun sürer. Beklerken RAM'de yaklaşık 2 MB yer tutar, kendine yaklaşık 50 MB ayırır ve on saniyede en çok 16 ms, başka cihazlara bağlıyken yaklaşık 40 ms işlemci süresi kullanır. Kendi
bilgisayarınızın değerlerini ayarlarda, “Hakkında” sayfasında görebilirsiniz.

## Sorular

**Copyard ücretsiz mi?** Evet. Ücretli bir sürümü yok, kodu da Apache License 2.0 ile açık.

**Yapay zekâ kliplerimi bir yere gönderiyor mu?** Hayır. Gruplar, klasör önerileri, anlama göre arama ve görsellerdeki
yazıların okunması tamamen bilgisayarınızda olur ve internetsiz çalışır. Klipleri Copyard'ın dışına yalnızca kendi
bağladığınız bir asistan çıkarır.

**Hangi yapay zekâ bu?** Üç küçük şey. Biri, bir konuya işaret eden sözcükleri, siteleri ve uygulamaları yedi dilde
tanır ve grupları oluşturur. İkincisi, spam filtresinin e-postalarınızdan öğrenmesi gibi, klasörlere koyduğunuz kliplerden
öğrenir. Üçüncüsü de Türkçede ve İngilizcede hangi sözcüklerin birbirine yakın olduğunu bilen bir listedir.

**Kliplerimi bilgisayarlar arasında eşitleyebilir mi?** Evet, Android telefonla da. Ayarlarda “Cihazlar” bölümünden
bağlayın. Bunu yapmazsanız hiçbir şey hiçbir yere gönderilmez.

**Klavye yazdıklarımı bir yere gönderiyor mu?** Hayır. Tahmin de, öğrenme de, çeviri de telefonda olur. Yalnızca GIF’lerde
aradığınız şey KLIPY’ye, söyledikleriniz de telefonunuzun konuşma tanımasına gider.

**iPhone için uygulama var mı?** Henüz yok.

**Wayland ile çalışır mı?** Büyük ölçüde. Copyard orada da geçmişini gösterir, ama Wayland uygulamaların sizin yerinize
tuşlara basmasına izin vermez. Bu yüzden seçtiğiniz klibi <kbd>Ctrl</kbd>+<kbd>V</kbd> ile kendiniz yapıştırırsınız.

## Katkıda bulunun

Hata bildirimlerine, fikirlere ve pull request'lere kapımız açık. [CONTRIBUTING.md](../../CONTRIBUTING.md) Copyard'ın
nasıl derlenip test edildiğini, [docs/architecture.md](../../docs/architecture.md) içeride nasıl çalıştığını anlatır.
Copyard Windows 11'de geliştiriliyor. Mac ya da Linux kullanıyorsanız, Copyard ile geçireceğiniz bir gün ve nelerin
bozulduğunu anlatan bir bildirim çoğu koddan daha faydalıdır.

Vereceğiniz bir yıldız, başkalarının Copyard'ı bulmasına yardımcı olur.

## Lisans

Copyard'ı [Umut Koçak](https://github.com/umutkocak) ve
[katkıda bulunan](https://github.com/umutkocak/copyard/graphs/contributors) herkes geliştiriyor.
[Apache License 2.0](../../LICENSE) ile sunulan özgür bir yazılımdır.
