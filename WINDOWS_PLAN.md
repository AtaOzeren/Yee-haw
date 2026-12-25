# Yee-haw — Windows planı

Yee-haw'ın Mac'te yaptığı her şeyi Windows'ta da yapması: Claude Desktop ile Claude Code'u tek
tıkla hesaplar arasında değiştirmek, tepsi menüsü, `yeehaw` komutu ve tek dosyalık kurulum.

- **Branch:** `feat/windows-support`
- **Hedef sürüm:** v0.2.0; aynı GitHub release'inde hem DMG hem `setup.exe`
- **Çalışma şekli:** Kod çoğunlukla Mac'te yazılır, Windows paketini GitHub Actions derler.
  Windows bilgisayar yalnızca gerçek hesap geçişi, görünüm ve kurulum denemeleri için gerekir.

Bu bir çalışma belgesidir. Aşama bittikçe kutular işaretlenir, 1. aşamanın sonuçları buraya
yazılır. Kalıcı bilgiler sonunda README'ye taşınır ve dosya `main`'e birleştirmeden önce silinir.

## İçindekiler

1. [Neler ölçüldü](#1-neler-ölçüldü)
2. [Kararlar](#2-kararlar)
3. [Mac ve Windows karşılıkları](#3-mac-ve-windows-karşılıkları)
4. [Aşamalar](#4-aşamalar)
5. [Nerede ne yapılır](#5-nerede-ne-yapılır)
6. [Riskler](#6-riskler)
7. [Kapsam dışı](#7-kapsam-dışı)

## 1. Neler ölçüldü

Windows 11 Pro N (x64), Claude Desktop 20.3155.1.0 üzerinde, 25 Aralık 2026.

| Bulgu | Plana etkisi |
|---|---|
| Claude Desktop MSIX paketi olarak kurulu (`Claude_pzs8sxrjxfjjc`). | Uygulama klasörünün adı her güncellemede değişir; sabit yol kullanılamaz. |
| Verisi `%LOCALAPPDATA%\Claude-Data\claude_pzs8sxrjxfjjc` içinde. `%APPDATA%\Claude` içinde yalnızca "taşındı" işareti var. | Eski plandaki `%APPDATA%\Claude` varsayımı bu kurulum için yanlış. |
| Claude, veri klasörünün dosya sistemi kimliğini ayrı bir dosyada saklıyor; kayıt klasörün gerçek kimliğiyle aynı. | Klasör değişince ne yaptığı bilinmiyor. 1. aşamanın ana sorusu bu. |
| Claude'un kendi README'si klasörü taşımamayı ve adını değiştirmemeyi söylüyor. | Yedeksiz deneme yapılmaz. |
| Claude'un içinden başlatılan bir program `AppData`'ya klasör açınca klasör Claude'un paketine yönlendiriliyor. Ev klasöründe yönlendirme yok. Bu süreçlerin paket kimliği görünmüyor; yönlendirme ancak denenerek anlaşılıyor. | Yee-haw kendi verisini `AppData` içinde tutamaz; yoksa iki ayrı hesap listesi oluşur. |
| `CoworkVMService` Claude'un paketinden, SYSTEM olarak, sürekli çalışıyor. Yolu yönetici olmadan okunamıyor. | "Claude kapandı mı?" kontrolü bu servisi beklememeli. |
| Claude Desktop da Claude Code da `claude.exe` adını kullanıyor. | Ayrım dosya adıyla değil, yolla yapılmalı. |
| npm ile kurulu eski Claude Code (2.0.49) `node.exe … cli.js` olarak çalışıyor. | Açık oturumları bulmak için komut satırına da bakılmalı. |
| Claude Code girişi `~/.claude/.credentials.json` içinde; biçimi Mac'teki Keychain kaydıyla aynı (`claudeAiOauth`). | Giriş değiştirme mantığı ortak kalır, yalnızca okunan yer değişir. |
| `npm test` Windows'ta 0 test çalıştırıp başarılı bitiyordu: `package.json` içindeki tek tırnaklar Windows'ta desenin parçası sayılıyordu. | Düzeltildi (Aşama 0); 6 test de koşuyor ve geçiyor. |
| `make` yok; Node 22 ve WebView2 var. | Windows için ayrı, kısa bir betik gerekir. |

İlk Windows derlemesi (Rust 1.100.1, MSVC 14.44), Windows'a özgü hiçbir kod yazılmadan önce:

| Parça | Derleme | Testler |
|---|---|---|
| `crates/core` | Geçiyor, 2 uyarı | 114 testin 84'ü geçiyor |
| `crates/cli` | 2 hata, ikisi de `handoff.rs` içinde (`std::os::unix`, `process_group`) | Derlenmediği için koşmadı |
| `app/src-tauri` | Geçiyor, 3 uyarı (`main.rs`, Mac'e özgü olay) | 19 testin hepsi geçiyor |
| `app` (arayüz) | Geçiyor, 0 uyarı | 6 testin hepsi geçiyor |

- Çekirdekte kalan 30 testin hepsi aynı nedenle kalıyor: `UnsupportedPlatform`. Bağlantı
  oluşturma, aynı disk kontrolü ve `System::native` Windows'ta henüz yazılmadı.
- Hesap listesi, geri alma günlüğü, kilit, `~/.claude.json` düzenleme ve arayüzün çoğu ortak.

## 2. Kararlar

1. aşamadaki deneme ilk satırı doğruladı, `unsafe` satırını değiştirdi.

| Konu | Karar | Neden |
|---|---|---|
| Desktop verisini değiştirme | Mac'teki gibi klasörün adını değiştirmek | Gerçek Claude'da denendi: birkaç milisaniye sürüyor, giriş korunuyor |
| Yee-haw'ın veri klasörü | `%USERPROFILE%\.yee-haw` | `AppData` yönlendirmesinden etkilenmez. Kurulum klasörüyle (`%LOCALAPPDATA%\Yee-haw`) de çakışmaz |
| Aktif olmayan Claude Code girişleri | Windows Credential Manager | Diske düz metin yazılmaz; Mac'teki Keychain'in karşılığı |
| Hesap komutları | `%USERPROFILE%\.local\bin\yeehaw-claude-<hesap>.cmd` | Eski plandaki hard link, uygulama güncellenince eski sürümü gösterirdi |
| Kurulum | NSIS `setup.exe`, yalnızca geçerli kullanıcıya | Yönetici izni istemez; tek dosya |
| Mimari | x64 | ARM64 sonraki sürümlere kalır |
| Pencere başlığı | Windows'un kendi başlık çubuğu; 28 piksellik Mac şeridi gizlenir | Snap, erişilebilirlik ve küçült/büyüt düğmeleri kendiliğinden çalışır |
| `unsafe_code = "forbid"` | Tek istisna: `crates/win32` | Claude'u kapatma, Geri Dönüşüm Kutusu ve klasör izinleri. Geri kalan her yerde yasak sürer |
| Arayüz dili | İngilizce, Mac'teki gibi | Değişiklik yok |

## 3. Mac ve Windows karşılıkları

| İş | Mac | Windows |
|---|---|---|
| Claude Desktop'ı bulma | `/Applications/Claude.app` | Önce paket kaydı (registry), sonra `%LOCALAPPDATA%\AnthropicClaude` |
| Desktop verisi | `~/Library/Application Support/Claude` | Aşağıdaki sırayla bulunur |
| Claude'u kapatma | `osascript … quit` | Restart Manager, yalnızca Claude'un ana süreci için |
| Claude'u açma | `open -b` | `explorer.exe shell:AppsFolder\<paket>!Claude`; `.exe` kurulumunda programın kendisi |
| Süreç listesi | `ps` | `sysinfo` paketi: yol, üst süreç, başlangıç zamanı, komut satırı |
| Aktif Claude Code girişi | Keychain | `~/.claude/.credentials.json` ya da `CLAUDE_CONFIG_DIR` altındaki |
| Diğer girişler | Keychain | Credential Manager |
| Silinen hesap | `~/.Trash` | Geri Dönüşüm Kutusu (`crates/win32`; `trash` paketi bakımsız) |
| Aynı disk kontrolü | `st_dev` | Birim seri numarası |
| Bildirim | `osascript` | Windows bildirimi |
| Oturum açınca başlama | LaunchAgent | Registry `Run` kaydı (`tauri-plugin-autostart` hallediyor) |
| Tepside hesap adı | İkonun yanında | İpucunda ve menüde; Windows ikonun yanında yazı göstermez |

**Desktop verisinin aranma sırası**

1. `%LOCALAPPDATA%\Claude-Data\<paket adı>`: güncel MSIX
2. `%LOCALAPPDATA%\Packages\<paket adı>\LocalCache\Roaming\Claude`: eski MSIX
3. `%APPDATA%\Claude`: `.exe` ile kurulan sürüm

Hangisinin kullanımda olduğu kesin değilse Yee-haw tahmin etmez: hata verir ve hiçbir şeye
dokunmaz. Claude'un kodunda ikinci bir paket adı daha geçiyor (`AnthropicPBC.Claude_fnn82j28hfe8t`);
arama onu da kapsar.

## 4. Aşamalar

### Aşama 0 — Hazırlık

- [x] Windows bilgisayara Rust (`rustup`) ve Microsoft C++ Build Tools ("Desktop development with
      C++") kurulumu
- [x] `app/package.json`: test desenindeki tek tırnakları kaçışlı çift tırnağa çevirme
- [x] `.gitattributes`: metin dosyaları iki sistemde de LF
- [x] `scripts/windows.ps1`: `check`, `dev` ve `dist`; Makefile'daki aynı adlı işlerin karşılığı.
      Üçü de denendi ve çalışıyor
- [x] Testleri Windows'ta bir kez çalıştırıp başlangıç durumunu not etme
      ([sonuçlar](#1-neler-ölçüldü))
- [ ] Mac'te `make check`

**Bitti sayılır:** araçlar çalışıyor, arayüz testleri Windows'ta gerçekten koşuyor, Mac'te
`make check` hâlâ geçiyor.

### Aşama 1 — Gerçek Claude ile deneme

Amaç, asıl kodu yazmadan önce en riskli kısmı kanıtlamak. Geçici bir PowerShell betiğiyle yapılır:
`scripts/windows-trial.ps1`. Betik ürüne girmez, bu dosyayla birlikte silinir.

- [x] Betiği yazma; sahte klasörlerle ve sahte bir Claude ile test etme
- [x] Gerçek Claude ile çalıştırma: tek hesapla, sonuna kadar gitti
- [x] Soruların cevaplarını buraya yazma ve yöntemi seçme
- [x] Düzeltilen kapatma yolunu gerçek Claude'da deneme (`quit`): 2,4 saniyede kendisi kapandı
- [ ] İki girişli hesap arasında gidip gelme (soru 6)

| İş | Ne yapar |
|---|---|
| `status` | Bulduğu klasörleri ve durumu gösterir |
| `heartbeat` | 8. soru için: Claude'un kendi terminalinde, `run` işinden önce çalıştırılır |
| `run` | Yedek alır, sonra adım adım dener ve her adımda ne görüldüğünü sorar |
| `quit` | Claude'u kapatıp açar; klasörlere dokunmaz |
| `restore` | İlk klasörü yerine koyar; `-FromBackup` ile yedekten |

Yedek, kenara alınan klasörler ve `results.txt` ev klasöründeki `yeehaw-trial` içindedir.

**Güvenlik kuralları**

- Betik önce veri klasörünü, `.credentials.json` ve `.claude.json` dosyalarını `AppData` dışındaki
  bir yedek klasörüne kopyalar ve kopyayı doğrular. Doğrulanmazsa durur.
- Yedekte giriş bilgileri bulunur: depoya eklenmez, hiçbir yere yüklenmez, iş bitince silinir.
- Betik Başlat menüsünden açılan bir terminalden çalıştırılır. Claude'un içinden çalıştırılırsa
  Claude kapanınca yarıda kalır.
- Hiçbir adım klasör silmez ve Claude'u zorla kapatmaz. Beklenmeyen bir cevapta ya da hatada betik ilk
  klasörü kendisi yerine koyar; yarıda kesilirse `restore` işi bunu yapar.

**Sorular ve cevaplar** (25 Aralık 2026, Claude Desktop 20.3155.1.0)

| # | Soru | Cevap |
|---|---|---|
| 1 | Claude zorlamadan nasıl kapanıyor? | Pencereyi kapatmak yalnızca gizliyor. İlk denemede Restart Manager da işe yaramadı, Claude üç kez tepsiden kapatıldı. Neden: istek, penceresiz yardımcı süreçleri de içeriyordu ve Windows onu tümden reddetti (test programında kod 351). Yalnızca ana süreç istenince test programı bir saniyede kapandı. Claude'un kodu bu isteği dinliyor. Gerçek Claude'da doğrulandı: 2,4 saniye |
| 2 | Klasörün adı değişiyor mu? | Evet: beş taşımanın beşi de ilk denemede, 2-6 ms. Cowork servisi çalışırken de |
| 3 | Klasör gidip gelince giriş korunuyor mu? | Evet |
| 4 | Claude başka bir klasörü kullanıyor mu? | Evet: boş klasörle giriş ekranı geldi ve Claude kendi kaydını yeni klasöre göre yeniledi. İlk klasör dönünce ilk hesap açıldı |
| 5 | Boş klasöre paket izni gerekiyor mu? | Giriş ekranı için gerekmiyor; Claude izni kendisi de eklemiyor. Eksikliğin başka bir özelliği etkileyip etkilemediği bilinmiyor, o yüzden Yee-haw izni mevcut klasörden alacak |
| 6 | İki hesap da girişli kalıyor mu? | **Ölçülmedi:** ikinci hesapla giriş yapılmadı |
| 7 | Cowork kullanılmışsa sonuç değişiyor mu? | **Ölçülmedi:** bu klasörde sanal makine yok |
| 8 | Claude'un başlattığı süreç, Claude kapanınca yaşıyor mu? | Evet, sıradan bir alt süreç de yaşıyor |
| 9 | Claude güncellemesi etkileniyor mu? | **Ölçülmedi:** deneme sırasında güncelleme gelmedi; risklerde duruyor |

**Seçilen yöntem:** klasörün adını değiştirmek. B planına gerek kalmadı.

**Bitti sayılır:** soruların cevabı bu dosyada, yöntem seçilmiş, bilgisayar eski hâlinde.

#### B planı

Gerek kalmadı; Claude ileride davranışını değiştirirse diye duruyor.

Claude başka kimlikli bir klasörü kabul etmezse klasör yerinde kalır, **içindekiler** değişir:
her öğe hesabın deposuna tek tek taşınır, sonra diğer hesabınkiler getirilir. Kimlik aynı kalır ve
aynı diskte yine hızlıdır. Bedeli, işlemin tek hamle olmaması: yarıda kesilmeye karşı diske
yazılan bir günlük ve açılışta kurtarma adımı gerekir. Bu yol 2. aşamayı belirgin biçimde büyütür.

### Aşama 2 — Çekirdek (`crates/core`)

Kod yazıldı. Windows'ta testlerin hepsi geçiyor: `crates/core` 148, `crates/win32` 4,
`app/src-tauri` 19. Clippy üç sistem için de temiz; Mac ve Linux testleri orada henüz çalışmadı.

- [x] `crates/win32`: Rust'ta güvenli karşılığı olmayan üç Windows çağrısı. Kapatma isteği, Geri
      Dönüşüm Kutusu ve klasör izinlerini kopyalama
- [x] `locations.rs`: `Locations::native` her işlemde yeniden hesaplanır. Yee-haw günlerce açık
      kalırken bir Claude güncellemesi veri klasörünü taşıyabilir
- [x] `platform/windows/install.rs`: paket ya da `.exe` kurulumunu ve veri klasörünü bulma. İki
      kurulum varsa tahmin etmez, hata verir
- [x] `platform/windows/processes.rs`: Claude'un ana süreci, yardımcıları ve terminal oturumları.
      `cowork-svc.exe` beklenmez, yeniden kullanılan süreç numaraları ayırt edilir
- [x] `platform/windows/desktop_app.rs`: yalnızca ana süreçten kapanmasını ister, en çok 30 saniye
      bekler, hiçbir zaman zorla kapatmaz
- [x] `platform/windows/secrets.rs`: Claude Code'un girişi dosyada; diğerleri Credential Manager'da,
      yalnızca bu bilgisayarda. 2560 bayttan büyük giriş, Claude kapanmadan önce reddedilir
- [x] `desktop.rs`: yeni hesabın klasörü mevcut klasörün izinlerini alır
- [x] `fs_util.rs`: dosya kullanımdaysa ad değiştirme 3 saniyeye kadar yeniden denenir
- [x] `manager.rs`: silinen hesap önce `.yee-haw\removed` içine alınır, liste kaydedilir, en son
      Geri Dönüşüm Kutusu'na gider. Kutu almazsa veri bu klasörde kalır ve yeri söylenir
- [x] `commands.rs`: `.cmd` dosyaları. Kullanıcı adı dosyaya yazılmaz, Türkçe harfler sorun çıkarmaz
- [x] "Keychain" geçen hata metinleri iki sisteme de uyacak şekilde değişti
- [x] Uçtan uca test: gerçek dosyalar, izinler ve Credential Manager ile üç tur geçiş; yalnızca
      Claude Desktop sahte
- [ ] Mac'te `make check`: Unix'e özgü testler ve Mac uygulaması
- [x] Bu kodla gerçek Claude'u kapatıp açma (Aşama 3'te, `yeehaw switch` ile)

`claude-switch` yalnızca Mac'te vardı; Windows'ta içe aktarma ekranı çıkmaz.

**Bitti sayılır:** `cargo test -p yeehaw-core` ve clippy hem Mac'te hem Windows'ta temiz.

### Aşama 3 — Terminal komutu (`crates/cli`)

Kod yazıldı. Windows'ta CLI'nın 4 testi geçiyor, clippy üç sistem için de temiz.

- [x] `handoff.rs`: ortak kısım ile `handoff/macos.rs` ve `handoff/windows.rs`. Windows'ta geçiş,
      Claude'un terminalinden ayrı, penceresiz bir konsolda sürer ve Claude ile bağı kopunca başlar
- [x] Bittiğinde Windows bildirimi; gösterilemezse geçiş günlüğüne yazılır. Kurulum yapılmadan
      kullanılan `yeehaw` bildirimi PowerShell adıyla gösterir
- [x] Yardım metinlerinde ve silme sorusunda "Recycle Bin"; yalnızca Mac'e ait `import` Windows'ta
      yardımda görünmez
- [x] `yeehaw doctor`: komut klasörü `PATH`'te değilse söyler ve ayar penceresini açan komutu gösterir
- [x] Geçici bir ev klasöründe deneme: `init`, `add`, `list`, `status`, `rename`, `doctor`, `remove`;
      hesap komutları PowerShell'den ve cmd'den; Türkçe harfli kullanıcı ve hesap adları
- [x] Gerçek Claude ile geçiş: normal bir terminalden boş bir ikinci hesaba gidip gelme. Claude iki
      seferde de kendisi kapandı, ilk hesap girişli döndü
- [x] Mac'te de olan bir hata: `init` ve `add` ile `--command` hiç kullanılamıyordu. Düzeltildi, testi var
- [ ] Gerçek Claude ile geçiş: Claude'un kendi terminalinden

Credential Manager'a Claude'un içinden yazılanı dışarısı da görüyor, dışarıdan yazılanı içerisi de.

Git Bash `.cmd` uzantısını kendisi tamamlamaz; orada komut `yeehaw-claude-<hesap>.cmd` olarak
yazılır. README'de belirtilir.

**Bitti sayılır:** `yeehaw init`, `add`, `switch`, `list`, `remove` ve `doctor` gerçek Claude ile
Windows'ta çalışıyor.

### Aşama 4 — Uygulama (`app`)

Kod yazıldı; `scripts/windows.ps1 check` baştan sona geçiyor. Pencere gerçek hesaplarla ve geçici
bir ev klasöründe açılıp görüntüsü kontrol edildi (%125 ölçek).

- [x] `main.rs`: Mac'e özgü olaylar yalnızca Mac'te derleniyor
- [x] `engine.rs`: uygulamanın yanındaki `yeehaw.exe` bulunuyor
- [x] `tray.rs`: kendi gün batımı zemini olan şapka ikonu (`tray-windows.svg`), açık ve koyu görev
      çubuğu için; aktif hesap ipucunda ve menüde işaretli
- [x] Mac başlık şeridi Windows'ta yok; Windows'un başlık çubuğu tahtaya uygun, koyu
- [x] Sisteme göre metinler: "Recycle Bin", "system tray", "the Start menu"
- [x] Kaydırma çubuğu Windows'ta ince ve tema renginde; Mac'te değişmedi
- [x] Pencere küçük ya da yüksek ölçekli ekranda çalışma alanından taşmasın diye `preventOverflow`
- [x] Terminalden eklenen ve adı değişen hesaplar pencerede hemen görünüyor
- [x] Kapatınca tepside kalıyor, yeniden başlatınca aynı pencere geliyor, `--background` ile
      penceresiz açılıyor
- [x] Yardımcı programlar konsol penceresi açmıyor: yalnızca Explorer ve penceresiz `yeehaw` çalışıyor
- [ ] Tepsi ikonu ve menüsü, gözle
- [ ] Pencereden ve tepsiden gerçek hesap geçişi
- [ ] "Launch at login"
- [ ] %150 ve %200 ölçekte görünüm

Son dört madde Aşama 5'te kurulan uygulamayla birlikte denenir.

**Bitti sayılır:** günlük kullanım terminal gerektirmiyor; Mac görünümü değişmemiş.

### Aşama 5 — Paket ve GitHub Actions

`scripts/windows.ps1 dist` bu bilgisayarda 2,5 MB'lık `Yee-haw_0.1.0_x64-setup.exe` üretiyor (temiz
derleme 13 dakika). GitHub akışları yazıldı ama henüz GitHub'da çalışmadı.

- [x] `tauri.windows.conf.json`: NSIS, geçerli kullanıcıya kurulum, WebView2 yoksa indirme
- [x] `yeehaw.exe` uygulamanın yanına kuruluyor
- [x] `windows/hooks.nsh`: kurulum hesap komutlarını yeni yere göre yazar (`yeehaw doctor`), kaldırma
      onları siler (gizli `yeehaw remove-commands`). Başkasının dosyalarına dokunulmaz
- [x] Deneme: kurulum, çalışan uygulamanın üstüne kurulum, kaldırma. Ayarlar'daki kayıt, Başlat menüsü,
      başlangıç kaydı ve komutlar doğru; hesap listesi hiç değişmedi
- [x] `ci.yml`: `windows-latest` işi kontrolü çalıştırır, `setup.exe` dosyasını 14 gün saklar
- [x] `release.yml`: sürüm kontrolü → Mac ve Windows yan yana → tek yayın adımı. Biri başarısızsa
      hiçbir dosya eklenmez
- [x] `.github/release-notes.md`: Windows kurulumu
- [ ] Akışların GitHub'da çalıştığını görme: branch'i push'lama ve PR açma
- [ ] `release.yml` yalnızca sürüm etiketiyle çalışır; ilk gerçek denemesi v0.2.0 taslağıdır

Kaldırınca hesap verileri `%USERPROFILE%\.yee-haw` içinde, saklanan girişler Credential Manager'da
**kalır**. README yerlerini söyler.

İlk sürüm imzasız çıkar; Windows indirilen dosya için uyarı gösterebilir ya da onu engelleyebilir.
Ücretsiz imza için [SignPath Foundation](https://signpath.org/terms) başvurusu ayrı bir iştir: iki
aşamalı doğrulama ve depoda bir imzalama politikası istiyor, sertifikada yayıncı olarak vakıf
görünüyor.

**Bitti sayılır:** Mac'ten gönderilen bir commit, Windows bilgisayarda kurulabilen bir `setup.exe`
üretiyor.

### Aşama 6 — Son deneme ve v0.2.0

Windows bilgisayarda, GitHub'ın ürettiği dosyayla:

- [ ] Temiz kurulum ve ilk hesaba ad verme
- [ ] İkinci hesap ekleme, ona geçme, iki uygulamada da giriş yapma
- [ ] Pencereden, tepsiden ve terminalden geçiş; her seferinde doğru hesap
- [ ] Claude Code açıkken geçişte uyarı
- [ ] Her hesabın kendi MCP listesi; ortak MCP girişleri
- [ ] Geçiş ortasında hata oluşturunca eski hesaba dönüş
- [ ] Hesap silme ve Geri Dönüşüm Kutusu
- [ ] Bilgisayarı yeniden başlatınca sessizce tepside açılma
- [ ] Üstüne kurarak güncelleme ve kaldırma; hesap verileri yerinde
- [ ] Türkçe karakterli ve boşluklu hesap adları

Sonra:

- [ ] README: Windows kurulumu, komutlar, kaynak koddan derleme
- [ ] Sürümü `Cargo.toml`, `app/package.json` ve `tauri.conf.json` içinde 0.2.0 yapma
- [ ] Bu dosyayı ve `scripts/windows-trial.ps1` betiğini silme, `main`'e birleştirme, `v0.2.0` etiketi

## 5. Nerede ne yapılır

| Aşama | Mac | Windows bilgisayar |
|---|---|---|
| 0 — Hazırlık | Betik ve ayar dosyaları | Araç kurulumu |
| 1 — Gerçek deneme | — | **Tamamı** |
| 2 — Çekirdek | Kod; testler GitHub'da | İlk derleme hataları için rahat |
| 3 — Terminal | Kod | Gerçek geçiş denemesi |
| 4 — Uygulama | Kod ve tarayıcı önizlemesi | Tepsi ve pencere görünümü |
| 5 — Paket | Tamamı | Kurulumun açıldığını görme |
| 6 — Son deneme | README, etiket | **Denemelerin tamamı** |

Mac'te günlük akış:

1. `feat/windows-support` üzerinde değişiklik yap, `make check` çalıştır.
2. Push'la; açık PR varsa GitHub Windows testlerini çalıştırır ve `setup.exe` üretir.
3. Biriken değişiklikleri Windows bilgisayarda toplu dene.

Windows'a özgü dosyalar Mac'te derlenmez, yani hatalarını ilk GitHub gösterir. Bu yüzden 2. aşamanın
ilk hâlini Windows bilgisayarda bitirmek, sonra Mac'e geçmek en hızlısı.

## 6. Riskler

| Risk | Önlem |
|---|---|
| Claude'un ileriki bir sürümü değişen klasörü reddeder | Bugünkü sürümde denendi; yayın öncesi yeniden denenir; B planı |
| Claude güncellemesi veri yerini yeniden değiştirir | Yollar tek yerde; tanınmayan düzende geçiş reddedilir |
| Bir süreç klasörü tutar ve ad değişmez | Kısa yeniden deneme, sonra eksiksiz geri alma |
| Geçiş yarıda kesilir | Bugünkü davranış korunur: tutarsız klasörlerde yeni geçiş reddedilir; hiçbir şey silinmez |
| Claude'un terminalinden çalışan Yee-haw başka klasör görür | Veri `AppData` dışında; 3. aşamada özellikle denenir |
| Açık Claude Code oturumu eski girişi geri yazar | Geçişten önce uyarı, Mac'teki gibi |
| Çok büyük hesap Geri Dönüşüm Kutusu'na sığmaz | Kalıcı silmeye düşmeden hata verme; büyük klasörle deneme |
| Windows değişiklikleri Mac sürümünü bozar | Her push'ta Mac testleri; yayın öncesi Mac'te bir gerçek geçiş |

## 7. Kapsam dışı

- WSL içindeki Claude Code: kendi Linux ev klasöründe ayrı girişi var
- ARM64 paketi, Microsoft Store ve winget
- Otomatik güncelleme
- Linux masaüstü uygulaması
