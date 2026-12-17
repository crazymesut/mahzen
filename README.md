# Mahzen

Docker motorunu ve konteynerleri menü çubuğundan yöneten küçük bir masaüstü uygulaması. macOS, Windows ve Linux'ta çalışır.

- Motoru tek düğmeyle başlatır ve durdurur (Colima, OrbStack, Docker Desktop, Rancher Desktop, systemd).
- Konteynerleri compose projesine göre gruplar. Satırdan veya gruptan başlatır, durdurur, yeniden başlatır.
- Konteyner ayrıntısında çalışma süresini, portları, Traefik alan adlarını, ağı, compose dosyasını ve canlı CPU/bellek kullanımını gösterir.
- Logları ayrı bir pencerede canlı izler. Servise göre sekmeler, regex arama ve seviye süzgeci sunar.
- Exec için Terminal, iTerm2, Ghostty, Warp, Windows Terminal, gnome-terminal, konsole veya kitty açar.
- İmajları listeler, kullanılmayanları ve sahipsizleri işaretler, onay alarak siler.
- Arayüz Türkçe ve İngilizce. Varsayılan dil sistem dilidir.

## Kurulum

### macOS

Homebrew ile:

```sh
brew tap crazymesut/mahzen https://github.com/crazymesut/mahzen
brew install --cask crazymesut/mahzen/mahzen
```

Ya da [Releases](https://github.com/crazymesut/mahzen/releases/latest) sayfasından `Mahzen-macos.zip` dosyasını indirip `Mahzen.app` uygulamasını `Uygulamalar` klasörüne taşıyın. Paket hem Apple Silicon hem Intel işlemcide çalışır.

> **Not:** Uygulama imzasız. İlk açılışta Sistem Ayarları › Gizlilik ve Güvenlik bölümünden izin verin veya şu komutu çalıştırın:
>
> ```sh
> xattr -dr com.apple.quarantine /Applications/Mahzen.app
> ```
>
> Homebrew ile kurduysanız bu adım kendiliğinden yapılır.

Mahzen Dock'ta görünmez. Simgesi menü çubuğundadır. Paneli **⌥⌘D** ile de açabilirsiniz.

### Windows

Releases sayfasından `.exe` (NSIS) veya `.msi` kurulum dosyasını indirip çalıştırın. Docker Desktop veya Rancher Desktop'ın `//./pipe/docker_engine` adresinde dinlemesi yeterlidir. Kısayol **Ctrl+Alt+D**'dir.

### Linux

Releases sayfasından `.deb`, `.rpm` veya `.AppImage` paketini indirin.

- Linux'ta tepsi simgesine tıklamak paneli açmaz. Paneli simgenin menüsünden veya **Ctrl+Alt+D** kısayoluyla açın.
- GNOME varsayılan olarak tepsi simgelerini göstermez. [AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/) eklentisini kurun. Ubuntu'da bu eklenti hazır gelir.
- systemd ile çalışan Docker motoru başlatılırken veya durdurulurken yönetici parolası sorulur (`pkexec`).

## Motor nasıl bulunur?

Mahzen hangi motorun kurulu olduğuna bakmaz, yalnızca yanıt veren bir soketi arar. Sırasıyla şunları dener:

1. `DOCKER_HOST`
2. `~/.colima/default/docker.sock`
3. `~/.orbstack/run/docker.sock`
4. `~/.docker/run/docker.sock`
5. `/var/run/docker.sock`

Windows'ta `npipe:////./pipe/docker_engine`, Linux'ta ek olarak `$XDG_RUNTIME_DIR/docker.sock` ve `~/.docker/desktop/docker.sock` denenir. Motoru başlatma ve durdurma komutları Ayarlar penceresinden değiştirilebilir.

## Geliştirme

Gerekenler: Rust (stable), Node 22, pnpm 10. Linux'ta ayrıca Tauri'nin [sistem kütüphaneleri](https://v2.tauri.app/start/prerequisites/#linux).

```sh
pnpm install
pnpm tauri dev      # uygulamayı geliştirme modunda açar
pnpm check          # Svelte ve TypeScript denetimi
cd src-tauri && cargo clippy --all-targets -- -D warnings && cargo test
```

Arayüzü Tauri olmadan, örnek verilerle tarayıcıda görmek için `pnpm dev` komutunu çalıştırıp `http://localhost:1420/?lang=en`, `?engine=off`, `?view=settings` veya `?view=logs` adreslerini açın.

Çeviriler `src/locales/` klasöründeki JSON dosyalarındadır. Yeni bir dil eklemek için `en.json` dosyasını kopyalayın, `src/lib/i18n.svelte.ts` ve `src-tauri/src/i18n.rs` dosyalarına kaydedin.

## Sürüm çıkarma

`v` ile başlayan bir etiket gönderildiğinde GitHub Actions üç platformda derleme yapar. Ardından `Mahzen-macos.zip` dosyasını, Windows ve Linux paketlerini ve `SHA256SUMS.txt` dosyasını yeni bir Release'e yükler.

```sh
git tag v0.1.0
git push origin v0.1.0
```
