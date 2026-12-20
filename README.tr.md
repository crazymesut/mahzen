# Mahzen

**Docker'ın bir tık uzağında.**

[English](README.md) · **Türkçe**

Mahzen, Docker motorunu ve konteynerlerini menü çubuğundan yönetir. Motoru tek anahtarla açıp kapatırsın, compose projelerini bir bakışta görürsün. Logları okumak, kabuk açmak ve diskte yer açmak için terminale ya da ağır bir panele gerek kalmaz.

macOS, Windows ve Linux'ta çalışır. Arayüz Türkçe ve İngilizcedir.

<p align="center">
  <img src="docs/images/tr-panel-light.png" width="320" alt="Mahzen paneli, açık tema">
  &nbsp;&nbsp;
  <img src="docs/images/tr-panel-dark.png" width="320" alt="Mahzen paneli, koyu tema">
</p>

## Neden Mahzen?

- **Docker Desktop gerekmez.** Mahzen hangi motoru kullanıyorsan onunla çalışır: Colima, OrbStack, Docker Desktop, Rancher Desktop veya Linux'ta doğrudan Docker. Belirli bir uygulamayı değil, yanıt veren bir soketi arar.
- **Küçük ve hızlı.** Tauri ile yazılmış, yaklaşık 8 MB'lık yerel bir uygulamadır; içine tarayıcı gömülü değildir. Menü çubuğunda durur, tıklayınca ya da **⌥⌘D** ile anında açılır.
- **Compose'a göre düzenli.** Konteynerler compose projesine göre gruplanır. Bir projenin tamamını tek tıkla başlatır, yeniden başlatır veya durdurursun; kaç konteynerinin çalıştığını bir bakışta görürsün.
- **Her gün baktığın ayrıntılar elinin altında.** Tarayıcıda açılan port bağlantıları, Traefik alan adları, ağ ve IP, compose dosyası, `docker exec` komutu ve canlı CPU ile bellek kullanımı.
- **Bir projenin tüm logları tek pencerede.** Her servisin satırları zaman sırasıyla birleşir ve servis rengiyle ayrılır. Regex arama ve seviye süzgeci vardır.
- **Kendi terminalinde kabuk.** Exec; Terminal, iTerm2, Ghostty, Warp, Windows Terminal, gnome-terminal, konsole veya kitty'de, hangisini seçtiysen orada açılır.
- **Güvenli disk temizliği.** Kullanılmayan ve sahipsiz imajlar işaretlenir, kullanımdaki imaj asla silinmez. Temizlemeden önce kaç imajın gideceğini ve ne kadar yer açılacağını görürsün.
- **Bir şey bozulunca haber verir.** Bir konteyner kendi kendine hatayla durduğunda bildirim alabilirsin.

## İçindekiler

- [Kurulum](#kurulum)
- [İlk açılış](#i̇lk-açılış)
- [Kullanım](#kullanım)
- [Ayarlar](#ayarlar)
- [Motor nasıl bulunur?](#motor-nasıl-bulunur)
- [Sorun giderme](#sorun-giderme)
- [Kaldırma](#kaldırma)
- [Geliştirme](#geliştirme)
- [Sürüm çıkarma](#sürüm-çıkarma)

## Kurulum

Dosyaları [son sürüm](https://github.com/crazymesut/mahzen/releases/latest) sayfasından indir. Yanlarındaki `SHA256SUMS.txt` ile indirdiğin dosyayı doğrulayabilirsin: macOS'ta `shasum -a 256 -c SHA256SUMS.txt`, Linux'ta `sha256sum -c SHA256SUMS.txt`.

### macOS (11 Big Sur veya üstü)

Aynı uygulama hem Apple Silicon hem Intel Mac'lerde çalışır. Mahzen Apple onaylı (notarized) olmadığı için en kolay kurulum yolu Homebrew'dur: uygulama hiçbir uyarı göstermeden açılır.

#### Homebrew ile (önerilen)

```sh
# Mahzen tap'ini ekle ve uygulamayı kur
brew tap crazymesut/mahzen https://github.com/crazymesut/mahzen
brew install --cask crazymesut/mahzen/mahzen

# Çalıştır
open -a Mahzen
```

Homebrew uygulamayı yalnızca indirilen dosya cask'teki SHA256 sağlama toplamıyla eşleşirse kurar; bu değer her sürümde güncellenir. Ardından indirme işaretini kendisi kaldırır, bu yüzden macOS ilk açılışta bir şey sormaz.

#### Elle

1. [Son sürüm](https://github.com/crazymesut/mahzen/releases/latest) sayfasından `Mahzen-macos.zip` ve `SHA256SUMS.txt` dosyalarını indir.
2. Zip'i `shasum -a 256 -c SHA256SUMS.txt --ignore-missing` ile doğrula. `Mahzen-macos.zip: OK` yazmalı.
3. Zip'i aç ve `Mahzen.app` uygulamasını Uygulamalar klasörüne taşı.
4. Aşağıda anlatıldığı gibi **Yine de Aç** ile bir kez izin ver.

#### İlk açılış ("Yine de Aç")

Elle indirilen ve Apple onaylı olmayan bir uygulama ilk açılışta engellenir. Bir kez izin vermen yeterli; Mahzen'in kendi güncellemeleri yeniden sormaz.

1. `Mahzen.app` uygulamasına çift tıkla. macOS, Mahzen'in kötü amaçlı yazılım içermediğini doğrulayamadığını söyler. **Bitti**'ye (eski sürümlerde **Tamam**'a) tıkla. Çöp Sepeti'ne taşıma.
2. **Sistem Ayarları › Gizlilik ve Güvenlik** bölümünü aç ve **Güvenlik** başlığına kadar aşağı kaydır. Orada Mahzen'in engellendiği yazar. **Yine de Aç**'a tıkla.
3. Parolan ya da Touch ID ile onayla, sonra bir kez daha **Yine de Aç**'a tıkla.

macOS 14 Sonoma ve öncesinde `Mahzen.app` uygulamasına sağ tıklayıp (ya da Control tuşuyla tıklayıp) **Aç**'ı, ardından açılan pencerede yine **Aç**'ı da seçebilirsin. macOS 15 Sequoia bu kısayolu kaldırdı; yukarıdaki adımları kullan.

Gatekeeper'ı kapatmaya (`spctl --master-disable`) gerek yok.

#### Yine de açılmazsa

macOS Mahzen'in "hasarlı olduğu için açılamadığını" söylerse ya da uygulama açılır açılmaz kapanırsa **Yine de Aç** işe yaramaz. Bunun yerine şu komutları çalıştır:

```sh
# Mahzen açıksa kapat ve kapanması için biraz bekle
osascript -e 'quit app "Mahzen"'; sleep 3

# İndirme işaretlerini temizle ve uygulamayı bu Mac'te yeniden imzala
xattr -cr /Applications/Mahzen.app
codesign --force --deep --sign - /Applications/Mahzen.app

# Kontrol: "valid on disk" ve "satisfies its Designated Requirement" yazmalı
codesign --verify --deep --strict --verbose=1 /Applications/Mahzen.app

open -a Mahzen
```

`xattr` `Operation not permitted` derse macOS uygulamayı ilk açılıştan sonra hâlâ denetliyordur: birkaç saniye bekleyip yeniden çalıştır.

#### Kurulumdan sonra

Kurulu sürümü görmek için:

```sh
mdls -name kMDItemVersion /Applications/Mahzen.app
```

Mahzen'in Dock simgesi yoktur. Menü çubuğundaki küpe bak ya da **⌘⌥D** kısayoluna bas. Kendini günceller: yeni sürüm çıkınca bildirim gösterir ve panelin üstünde **Güncelle** düğmesi açar, `brew upgrade` gerekmez.

### Windows (10 veya 11)

`.exe` kurulum dosyasını (ya da `.msi`) indirip çalıştır. Mahzen, Docker Desktop veya Rancher Desktop ile `//./pipe/docker_engine` üzerinden çalışır. Panel kısayolu **Ctrl+Alt+D**'dir.

### Linux

Sistemine uygun paketi indir:

| Sistem | Paket | Kurulum |
| --- | --- | --- |
| Debian, Ubuntu | `.deb` | `sudo apt install ./Mahzen_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Mahzen-*.rpm` |
| openSUSE | `.rpm` | `sudo zypper install --allow-unsigned-rpm ./Mahzen-*.rpm` |
| Hepsi | `.AppImage` | `chmod +x Mahzen_*.AppImage && ./Mahzen_*.AppImage` |

- Linux'ta tepsi simgesine tıklamak paneli açmaz. Paneli simgenin menüsünden (**Paneli aç**) veya **Ctrl+Alt+D** ile aç.
- GNOME, tepsi simgelerini varsayılan olarak gizler. [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/) eklentisini kur. Ubuntu'da bu eklenti hazır gelir.
- Docker bir sistem servisi olarak çalışıyorsa başlatırken ve durdururken yönetici parolası sorulur (`pkexec systemctl`).
- `.deb` ve `.rpm` paketleri ihtiyaç duyduklarını (WebKitGTK, GTK ve tepsi kütüphanesi) kendileri kurar; ayrıca bir şey kurman gerekmez. AppImage, WebKitGTK ve GTK'yı içinde taşır; grafik ve yazı tipi kütüphanelerini (X11, Wayland, OpenGL, fontconfig) her masaüstünde zaten bulunduğu için sistemden alır. `libfuse2` istemez, ama `fusermount` komutuna ihtiyaç duyar. Çoğu masaüstünde bu komut hazır gelir; AppImage `No suitable fusermount binary found` hatasıyla durursa FUSE 3'ü kur ya da FUSE olmadan çalıştır:

  ```sh
  sudo apt install fuse3        # Debian, Ubuntu
  sudo dnf install fuse3        # Fedora
  sudo zypper install fuse3     # openSUSE

  # ya da FUSE olmadan:
  ./Mahzen_*.AppImage --appimage-extract-and-run
  ```

## İlk açılış

1. Mahzen'i başlat. Küp simgesi menü çubuğunda (Windows ve Linux'ta tepside) belirir.
2. Simgeye tıkla veya **⌥⌘D**'ye bas (Windows ve Linux'ta **Ctrl+Alt+D**).
3. Motor zaten çalışıyorsa üstteki kartta **Çalışıyor**, motor sürümü ve kullanılan soket görünür; konteynerler altta listelenir.
4. Motor kapalıysa anahtarı aç. Mahzen sağlayıcının başlatma komutunu çalıştırır, örneğin `colima start`. Motor yanıt verene kadar anahtar bekleme durumunda kalır.

<p align="center">
  <img src="docs/images/tr-engine-off.png" width="320" alt="Motor kapalı">
</p>

Paneli kapatmak için **Esc**'ye bas, **Kapat**'a tıkla ya da başka bir yere tıkla. **Çıkış** uygulamayı kapatmadan önce onay ister.

## Kullanım

### Konteynerler

- Konteynerler compose projesine göre gruplanır; compose dışındakiler **Bağımsız** grubundadır. Grubun yanındaki rozet çalışan/toplam sayısını gösterir.
- **Çalışan** yalnızca çalışan konteynerleri, **Tümü** hepsini gösterir. Her açılış **Çalışan** süzgeciyle ve gruplar kapalı başlar.
- Arama kutusu konteyner adı, imaj ve port numarasıyla eşleşir (`5432` veya `:5432`). Eşleşen gruplar kendiliğinden açılır.
- Grup düğmeleri projenin tamamını başlatır, yeniden başlatır veya durdurur. Satır düğmeleri log ve kabuk açar, tek bir konteyneri başlatır ya da durdurur.
- Alt çubuktaki **Tümünü durdur**, onay aldıktan sonra çalışan tüm konteynerleri durdurur.
- Port etiketleri `localhost:<port>` adresini tarayıcıda açar. HTTP konuşmayan portlarda (veritabanı, Redis vb.) bunun yerine adres kopyalanır.

### Konteyner ayrıntısı

Ayrıntıyı açmak için konteynerin adına tıkla.

<p align="center">
  <img src="docs/images/tr-detail.png" width="360" alt="Konteyner ayrıntısı">
</p>

- Ne kadar süredir çalıştığı; **Loglar**, **Exec**, **Yenile** ve **Durdur** düğmeleri.
- Kopyalamaya hazır `docker exec` komutu.
- Açma ve kopyalama düğmeleriyle portlar ve adresler. Traefik etiketlerindeki alan adları da listelenir; yönlendirici TLS kullanıyorsa `https` ile.
- Canlı güncellenen CPU ve bellek kullanımı. İstatistikler yalnızca ayrıntı açıkken akar.
- IP adresleriyle ağlar ve projenin compose dosyası.

### Loglar

**Loglar** ayrı bir pencere açar: önce son 500 satırı gösterir, sonra yeni satırları geldikçe izler. Compose projesindeki bir konteyner için pencere tüm projeyi gösterir; her servisin bir sekmesi vardır ve seçtiğin konteynerin sekmesiyle açılır.

<p align="center">
  <img src="docs/images/tr-logs.png" width="640" alt="Log penceresi">
</p>

- **Hepsi** sekmesi tüm servisleri zaman sırasıyla tek akışta, her birini kendi rengiyle gösterir.
- Arama kutusu düzenli ifade (regex) kabul eder; **Uyarı** ve **Hata** seviyeye göre süzer.
- **Temizle** pencereyi boşaltır, **Kopyala** ekrandaki satırları kopyalar, **Dosyaya kaydet** onları bir dosyaya yazar.
- **Zaman damgası** saati gösterir veya gizler, **Takip et** en yeni satırı görünür tutar.
- Pencereyi kapatınca akış durur.

### Exec (kabuk)

**Exec**, konteynerde Ayarlar'da seçtiğin terminalde bir kabuk açar. **Otomatik** kabuk seçiliyse önce `bash` denenir, imajda bash yoksa `sh` açılır. Konteyner çalışmıyorsa düğme pasif olur ve nedeni düğmenin ipucunda yazar. Exec için bilgisayarında `docker` komut satırı aracının kurulu olması gerekir.

### İmajlar

<p align="center">
  <img src="docs/images/tr-images.png" width="360" alt="Compose projesine göre gruplu imajlar">
</p>

- İmajlar, onları kullanan konteynerlerin compose projesine göre gruplanır; ardından **Bağımsız** ve **Kullanılmayan** grupları gelir. Birkaç projede kullanılan imaj her projenin altında görünür ve **2 projede** etiketi taşır.
- Başlıkta imaj sayısı ve toplam boyut yazar; her imaj bir kez sayılır.
- **kullanılmıyor**, imajı hiçbir konteynerin kullanmadığını; **sahipsiz**, imajın etiketi kalmadığını (eski bir derleme veya pull) gösterir.
- Çöp kutusu simgesi onay aldıktan sonra imajı siler. Konteynerlerin hâlâ kullandığı imajlar silinmez.
- **Kullanılmayanları temizle**, kaç imaj sileceğini ve ne kadar yer açacağını gösterir; onaylayınca kullanılmayan tüm imajları siler.

## Ayarlar

Ayarlar'ı panel başlığındaki kaydırıcı simgesiyle aç.

<p align="center">
  <img src="docs/images/tr-settings.png" width="640" alt="Ayarlar penceresi">
</p>

- **Dil:** Sistem (varsayılan), English veya Türkçe.
- **Oturum açınca başlat**, **Simgede çalışan sayısını göster** ve **Bir konteyner çökünce bildir**. Çökme, kimse istemeden hata koduyla duran konteyner demektir.
- **Panel kısayolu:** tıkla ve istediğin tuşlara bas. Backspace kısayolu siler, Esc vazgeçer.
- **Terminal (exec)** ve **Kabuk:** exec'in hangi terminalde açılacağı ve hangi kabuğu başlatacağı.
- **Docker Engine:** bilinen tüm soketler durumlarıyla birlikte listelenir. Anahtarın yöneteceği sağlayıcıyı seç; otomatiğe dönmek için seçili olana yeniden tıkla. Başlatma ve durdurma komutları kendiliğinden dolar, istersen kendi komutunu yazabilirsin.

Ayarlar uygulama veri klasöründe `settings.json` dosyasına kaydedilir (macOS'ta `~/Library/Application Support/net.mesutkurt.mahzen`).

## Motor nasıl bulunur?

Mahzen hangi motorun kurulu olduğuna bakmaz. Şu adresleri sırayla dener, ilk yanıt vereni kullanır ve 3 saniyede bir yeniden kontrol eder:

1. `DOCKER_HOST`
2. `~/.colima/default/docker.sock`
3. `~/.orbstack/run/docker.sock`
4. `~/.docker/run/docker.sock`
5. `/var/run/docker.sock`

Windows'ta `npipe:////./pipe/docker_engine` kullanılır. Linux'ta ayrıca `$XDG_RUNTIME_DIR/docker.sock` ve `~/.docker/desktop/docker.sock` denenir.

Varsayılan başlatma ve durdurma komutları:

| Sağlayıcı | Başlat | Durdur |
| --- | --- | --- |
| Colima | `colima start` | `colima stop` |
| OrbStack | `orbctl start` | `orbctl stop` |
| Docker Desktop (macOS) | `open -a Docker` | Docker Desktop'tan çıkar |
| Docker Desktop (Windows) | Docker Desktop'ı başlatır | `docker desktop stop` |
| Rancher Desktop (Windows) | `rdctl start` | `rdctl shutdown` |
| Docker servisi (Linux) | `pkexec systemctl start docker` | `pkexec systemctl stop docker docker.socket` |
| Docker Desktop (Linux) | `systemctl --user start docker-desktop` | `systemctl --user stop docker-desktop` |

## Sorun giderme

- **"Kapalı · sağlayıcı bulunamadı"**: hiçbir soket yanıt vermiyor ve bilinen bir sağlayıcı kurulu değil. Motorunu kendin başlat veya komutlarını Ayarlar › Docker Engine bölümünde tanımla.
- **Motor çalışıyor ama Mahzen görmüyor**: `DOCKER_HOST` değişkenine motorun adresini yaz veya soketin yukarıdaki adreslerden biri olduğunu kontrol et.
- **"Mahzen hasarlı ve açılamıyor"** (macOS): karantina işareti hâlâ duruyor. [Yine de açılmazsa](#yine-de-açılmazsa) bölümündeki komutları çalıştır.
- **Exec bir şey yapmıyor**: `docker` komut satırı aracını kur ve Ayarlar'da seçili terminalin kurulu olduğunu kontrol et.
- **Linux'ta simge yok**: [Linux](#linux) bölümündeki GNOME notuna bak.

## Kaldırma

- Homebrew: `brew uninstall --cask mahzen` (ayarları da silmek için `--zap` ekle), ardından `brew untap crazymesut/mahzen`.
- macOS'ta elle: Mahzen'den çık, `Mahzen.app` uygulamasını sil; istersen `~/Library/Application Support/net.mesutkurt.mahzen` klasörünü de sil.
- Windows: Ayarlar › Uygulamalar › Mahzen › Kaldır.
- Linux: `sudo apt remove mahzen`, `sudo dnf remove mahzen` veya `sudo zypper remove mahzen`; AppImage kullandıysan dosyayı sil.

## Geliştirme

Gerekenler: Rust (stable), Node 22 ve pnpm 10. Linux'ta ayrıca Tauri'nin [sistem kütüphaneleri](https://v2.tauri.app/start/prerequisites/#linux).

```sh
pnpm install
pnpm tauri dev      # uygulamayı geliştirme modunda açar
pnpm check          # Svelte ve TypeScript denetimi
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
```

Arayüzü Tauri olmadan, örnek verilerle tarayıcıda görmek için `pnpm dev` komutunu çalıştırıp `http://localhost:1420/` adresini aç. Adrese `?lang=en` veya `?lang=tr`, `?engine=off`, `?view=settings` ya da `?view=logs` ekleyebilirsin.

Proje düzeni:

- `src-tauri/src/`: Rust çekirdeği (motor, konteynerler, imajlar, loglar, exec, ayarlar).
- `src-tauri/src/platform/`: macOS, Windows ve Linux'a özgü her şey.
- `src/`: Svelte arayüzü; her pencere için bir görünüm (panel, loglar, ayarlar).
- `src/locales/`: çeviriler. Yeni bir dil eklemek için `en.json` dosyasını kopyala, `src/lib/i18n.svelte.ts` ve `src-tauri/src/i18n.rs` dosyalarına kaydet.

## Sürüm çıkarma

`v` ile başlayan bir etiket gönderildiğinde GitHub Actions üç sistemde de derleme yapar. Ardından `Mahzen-macos.zip` dosyasını, Windows ve Linux paketlerini ve `SHA256SUMS.txt` dosyasını yeni bir sürüme yükler.

```sh
git tag v0.1.0
git push origin v0.1.0
```

Sürüm numarası etiketten alınır; sürüm çıkarmak için `tauri.conf.json` dosyasını değiştirmek gerekmez.

## Lisans

[MIT](LICENSE)
