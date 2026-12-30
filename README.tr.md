# Mahzen

**Docker'ın bir tık uzağında.**

[English](README.md) · **Türkçe**

Mahzen, Docker motorunu ve konteynerlerini menü çubuğundan yönetir. Motoru tek anahtarla açıp kapatırsın, compose projelerini bir bakışta görürsün. Logları okumak, kabuk açmak ve diskte yer açmak için terminale ya da ağır bir panele gerek kalmaz.

macOS, Windows ve Linux'ta çalışır. Arayüz Türkçe ve İngilizcedir.

<p align="center">
  <a href="https://youtu.be/baY80jdW0-I"><img src="docs/images/tr-video.jpg" width="640" alt="Mahzen kullanım videosunu YouTube'da izle"></a>
  <br>
  <a href="https://youtu.be/baY80jdW0-I">▶ 60 saniyelik kullanım videosunu izle</a>
</p>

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
- **Güvenli disk temizliği.** İmajların, volume'ların, konteynerlerin ve build cache'in ne kadar yer kapladığını ve ne kadarını geri kazanabileceğini görürsün. Bir konteynerin kullandığı hiçbir şey silinmez; verilerini tutan volume'lar her zaman ayrı temizlenir.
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

Aynı uygulama hem Apple Silicon hem Intel Mac'lerde çalışır.

#### Homebrew ile (önerilen)

```sh
brew tap crazymesut/mahzen https://github.com/crazymesut/mahzen
brew install --cask crazymesut/mahzen/mahzen
open -a Mahzen
```

#### Elle

1. [Son sürüm](https://github.com/crazymesut/mahzen/releases/latest) sayfasından `Mahzen-macos.zip` dosyasını indir.
2. Zip'i aç ve `Mahzen.app` uygulamasını Uygulamalar klasörüne taşı.
3. `Mahzen.app` uygulamasına çift tıkla. macOS bir uyarı gösterince **Bitti**'ye tıkla.
4. **Sistem Ayarları › Gizlilik ve Güvenlik** bölümünü aç, aşağı kaydır ve Mahzen'in yanındaki **Yine de Aç**'a tıkla.
5. Parolan ya da Touch ID ile onayla, sonra **Yine de Aç**'a tıkla.

Bunu yalnızca ilk seferde yaparsın. macOS 14 Sonoma ve öncesinde bunun yerine `Mahzen.app` uygulamasına sağ tıklayıp **Aç**'ı, sonra yine **Aç**'ı seçebilirsin.

#### Açılmazsa

macOS Mahzen'in hasarlı olduğunu söylerse ya da uygulama hemen kapanırsa Terminal'de şunu çalıştır:

```sh
xattr -cr /Applications/Mahzen.app
codesign --force --deep --sign - /Applications/Mahzen.app
open -a Mahzen
```

`xattr` `Operation not permitted` derse birkaç saniye bekleyip yeniden çalıştır.

#### Kurulumdan sonra

Kurulu sürümü görmek için:

```sh
mdls -name kMDItemVersion /Applications/Mahzen.app
```

Mahzen'in Dock simgesi yoktur. Menü çubuğundaki küpe bak ya da **⌘⌥D** kısayoluna bas. Kendini günceller: yeni sürüm çıkınca bildirim gösterir ve panelin üstünde **Güncelle** düğmesi açar, `brew upgrade` gerekmez.

### Windows (10 veya 11)

Docker Desktop ya da Rancher Desktop gerekir.

1. [Son sürüm](https://github.com/crazymesut/mahzen/releases/latest) sayfasından `Mahzen_*_x64-setup.exe` dosyasını indir.
2. Çalıştır. Windows "Windows bilgisayarınızı korudu" derse **Ek bilgi**'ye, sonra **Yine de çalıştır**'a tıkla.
3. Kurulumu tamamla ve Mahzen'i başlat.

Sistem tepsisindeki küpe bak ya da **Ctrl+Alt+D** kısayoluna bas.

### Linux

[Son sürüm](https://github.com/crazymesut/mahzen/releases/latest) sayfasından sistemine uygun paketi indir ve kur:

| Sistem | Paket | Kurulum |
| --- | --- | --- |
| Debian, Ubuntu | `.deb` | `sudo apt install ./Mahzen_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Mahzen-*.rpm` |
| openSUSE | `.rpm` | `sudo zypper install --allow-unsigned-rpm ./Mahzen-*.rpm` |
| Hepsi | `.AppImage` | `chmod +x Mahzen_*.AppImage && ./Mahzen_*.AppImage` |

Paneli tepsi simgesinin menüsünden (**Paneli aç**) aç ya da **Ctrl+Alt+D** kısayoluna bas.

- **GNOME:** Tepsi simgesini görmek için [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/) eklentisini kur. Ubuntu'da hazır gelir.
- **Docker sistem servisi olarak çalışıyorsa:** Mahzen onu başlatırken ve durdururken parolanı sorar.

#### AppImage açılmazsa

`No suitable fusermount binary found` hatasıyla durursa FUSE 3'ü kur:

```sh
sudo apt install fuse3        # Debian, Ubuntu
sudo dnf install fuse3        # Fedora
sudo zypper install fuse3     # openSUSE
```

Ya da FUSE olmadan çalıştır: `./Mahzen_*.AppImage --appimage-extract-and-run`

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

Panelde beş sekme vardır: **Container**, **Image**, **Volume**, **Network** ve **Disk**.

- Konteynerler compose projesine göre gruplanır ve **docker compose** ya da eski v1 aracıyla açılmışsa **docker-compose** etiketi taşır. Compose dışındakiler **Bağımsız** grubundadır. Grubun yanındaki rozet çalışan/toplam sayısını gösterir.
- Compose dışındaki durmuş konteynerler **Kullanılmayan** grubundadır; tek tek ya da **Temizle** ile topluca silebilirsin. Compose projelerinin durmuş konteynerleri projelerinde kalır.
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

### İmajlar, volume'lar ve ağlar

<p align="center">
  <img src="docs/images/tr-images.png" width="360" alt="Compose projesine göre gruplu imajlar">
</p>

- Her sekme, öğeyi kullanan konteynerlerin compose projesine göre gruplanır; ardından **Bağımsız** ve **Kullanılmayan** grupları gelir. Birkaç projede kullanılan öğe her projenin altında görünür ve **2 projede** etiketi taşır. Docker'ın kendi ağları **Sistem** grubundadır ve silinemez.
- **kullanılmıyor**, çalışan ya da durmuş hiçbir konteynerin öğeyi kullanmadığını gösterir. **sahipsiz** imajın etiketi kalmamıştır (eski bir derleme veya pull); **anonim** volume isim verilmeden oluşturulmuştur.
- Çöp kutusu simgesi onay aldıktan sonra kullanılmayan bir öğeyi, **Temizle** ise o sekmedeki kullanılmayanların tümünü siler. Volume silmek içindeki verileri kalıcı olarak siler.

### Disk

- İmajların, volume'ların, konteynerlerin ve build cache'in kapladığı alanı ve ne kadarının geri kazanılabileceğini gösterir. Ölçüm sekmeyi açınca yapılır ve birkaç saniye sürebilir.
- Satırdaki **Temizle** yalnızca o türü temizler. **Güvenli temizlik**; kullanılmayan imajları, compose dışındaki durmuş konteynerleri ve build cache'i tek seferde siler, volume'lara hiç dokunmaz.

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
- **"Mahzen hasarlı ve açılamıyor"** (macOS): [Açılmazsa](#açılmazsa) bölümüne bak.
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
