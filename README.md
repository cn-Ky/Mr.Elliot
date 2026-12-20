# Mr. Elliot 🎭

> *"Başka bir arkadaş."*

**Mr. Elliot**, Rust ile sıfırdan yazılmış, GUI + CLI, üç büyük platformda (Windows / Linux / macOS) çalışan bir **OSINT süitidir**. Tüm sorgular **yalnızca herkese açık kaynaklara** yapılır.

## Sürüm 3.0'da yeni

- **Gerçek uygulama gibi açılır:** Terminal yok. Windows'ta kurulum sihirbazı (Başlat menüsü), macOS'ta `Mr. Elliot.app` (.dmg → Applications/Launchpad), Linux'ta `.deb` / `install.sh` / `--install-desktop` ile uygulama menüsü girişi.
- **Kırmızı-siyah "Mr." ikonu:** pencere, görev çubuğu, exe/app/menü girişi.
- **Otomatik güncelleme:** Açılışta (ve 6 saatte bir) GitHub'daki en son release denetlenir; yeni sürüm varsa üstte bant çıkar → *Şimdi güncelle* → indirir, **SHA-256 doğrular**, yerinde değiştirir → *Yeniden başlat*. `mr-elliot --update` ile CLI'dan da çalışır. Kapatmak için `MRELLIOT_NO_UPDATE=1` ya da Ayarlar'daki kutu.
- **⚡ Akıllı sekme:** Girdinin türünü (e-posta, domain, IP, telefon, kripto adresi, kullanıcı adı, URL, görsel yolu) otomatik tanır ve ilgili tüm modülleri çalıştırır.
- **Derin profil verisi:** Kullanıcı adı taraması artık Reddit, Hacker News, GitLab, Keybase, Docker Hub, Lichess, Chess.com, Codeberg, DEV ve Bluesky API'lerinden hesap tarihi, konum, bio, bağlı hesaplar, takipçi sayıları çıkarır.
- **Kripto sekmesi:** Bitcoin adresi bakiye/işlem/zaman aralığı (Blockstream), Ethereum doğrulama + gezgin bağlantıları.
- **IP:** Shodan InternetDB (anahtarsız) — açık portlar, host adları, CPE, olası CVE'ler.
- **Pivot:** Bulgulardan çıkan e-posta / IP / kullanıcı adı varlıkları tek tıkla yeni sorgu olur.
- **HTML rapor:** Tek dosyalık, kendi içinde tam, güvenli (kaçışlı) rapor dışa aktarımı.
- **CLI:** `--json` (satır başına JSON), `auto`/`crypto`/`image` modülleri, `--version`, `--update`.

### Önceki sürümlerden (2.x)

- Yanlış-pozitif düzeltmesi: işaretçi/başlık tabanlı tespit motoru; bot korumalı siteler "belirsiz" bildirilir.
- 62 platform kullanıcı adı taraması, SPF/DMARC/DKIM, subdomain/urlscan/ana sayfa çıkarımı, DNSBL, CSV/JSON dışa aktarma, Tor/proxy.

## Kurulum

| Platform | Dosya (Releases sayfasından) | Sonuç |
|---|---|---|
| Windows | `Mr-Elliot-Setup-…-windows-x86_64.exe` | Başlat menüsünde **Mr. Elliot**, terminalsiz |
| macOS | `Mr-Elliot-…-macos-arm64.dmg` / `-x86_64.dmg` | `Mr. Elliot.app` → Applications'a sürükle |
| Linux (Debian/Ubuntu) | `mr-elliot_…_amd64.deb` | `sudo apt install ./mr-elliot_….deb` |
| Linux (diğer) | `mr-elliot-…-linux-x86_64.tar.gz` | `./install.sh` (kullanıcı dizinine kurar, uygulama menüsüne ekler) |

> macOS: uygulama imzasız (ad-hoc) olduğu için ilk açılışta *sağ tık → Aç* gerekebilir.
> Linux `.deb` `/usr/bin`'e kurulur; orada yazma izni olmadığından uygulama içi güncelleme yerine sürüm sayfasını açar. Otomatik güncelleme için `install.sh` (kullanıcı kurulumu) önerilir.

## Sürüm yayınlama (GitHub Actions)

1. `Cargo.toml` içindeki `version` değerini artırın (ör. `3.0.1`).
2. `git tag v3.0.1 && git push origin v3.0.1`
3. Workflow tüm platformları derler, `SHA256SUMS.txt` ile birlikte Release'e yükler. Çalışan programlar yeni sürümü kendiliğinden algılar.

Güncelleyicinin baktığı depo derleme sırasında `MRELLIOT_REPO` (workflow'da otomatik `github.repository`) ile belirlenir; yerel derlemede varsayılan `cn-Ky/Mr.Elliot`'tur.

## Tasarım ilkeleri

- **Sıfır log:** Hiçbir sonuç veya anahtar diske yazılmaz; config dosyası yok, telemetry yok. (Tek dış istek: kapatılabilir sürüm denetimi.) Sonuçlar yalnızca kullanıcı açıkça CSV/JSON olarak dışa aktarırsa kaydedilir.
- **Yalnızca herkese açık kaynaklar:** Platform profil sayfaları, DNS-over-HTTPS, RDAP, crt.sh, Wayback, urlscan.io, HackerTarget, Gravatar, GitHub public API vb. Hesap kaba kuvveti, veri brokeri veya breach dump kazıması **yoktur**.
- **Streaming:** Her modül görevi tamamlanır tamamlanmaz arayüze düşer.
- **Opsiyonel Tor/proxy:** Tek onay kutusu ile SOCKS5 (varsayılan `127.0.0.1:9050`) veya özel proxy üzerinden çıkış.

## Modüller

| Sekme | Ne yapar |
|---|---|
| **⚡ Akıllı** | Girdi türünü tanır, ilgili modülleri birlikte çalıştırır |
| **Kullanıcı Adı** | 62 platformda profil varlığı + 10 platformdan derin profil verisi |
| **E-posta** | MX doğrulaması, Gravatar avatar **+ profil JSON** (isim/konum/bağlı hesaplar), HIBP breach *(anahtar ile)* |
| **Domain** | 6 DNS kayıt türü, **SPF/DMARC/DKIM**, RDAP whois, crt.sh, **HackerTarget subdomain**, **urlscan.io**, **ana sayfa başlık/açıklama/teknoloji/e-posta/sosyal** çıkarımı, robots/sitemap/security.txt |
| **IP** | Geo/ASN/ISP (ip-api + **ipwho.is**), RDAP netblock, reverse DNS (PTR), **DNSBL kara liste** (DroneBL/SpamCop/SORBS), Shodan port özeti *(anahtar ile)* |
| **GitHub** | Profil, commit e-postası sızıntısı, gist özeti, yıldız sıralı repolar, **public SSH anahtarları**, **organizasyonlar** |
| **Telefon** | E.164 doğrulama, **90+ ülke kodu** tahmini, numverify *(anahtar ile)*, web araması |
| **Görsel** | Yerel dosya SHA-256 + EXIF çıkarımı, ters arama şablonları (Yandex/Lens/Bing/TinEye) |
| **Kripto** | Bitcoin bakiye/işlem/zaman, Ethereum doğrulama + gezgin bağlantıları |
| **Arşiv & Paste** | Wayback CDX anlık görüntü sayımı, archive.today, paste dork'ları, GitHub code / grep.app |

## Kullanım

### GUI
```bash
cargo run --release
```

### CLI
```bash
mr-elliot --cli domain example.com
mr-elliot --cli user torvalds
MRELLIOT_GITHUB=ghp_... mr-elliot --cli github torvalds
```
Modüller: `auto`, `user`, `email`, `domain`, `ip`, `github`, `phone`, `archive`, `crypto`, `image`. `--json` ile satır başına JSON çıktısı.
Anahtarlar ortam değişkenlerinden alınır: `MRELLIOT_HIBP`, `MRELLIOT_SHODAN`, `MRELLIOT_NUMVERIFY`, `MRELLIOT_GITHUB`, `MRELLIOT_PROXY`.
> Windows'ta GUI exe'si konsol açmaz; `--cli` modunda çıktı, çalıştırdığınız terminale otomatik bağlanır.

## Yasal / etik çerçeve

Bu araç **yalnızca herkese açık kaynaklardan pasif toplama** yapar. Kullanım öncesi hedeflerinizi sorgulama yetkiniz olduğunu doğrulayın. Araç; parola denemesi, hesap sızmalarına erişim, veri brokeri kazıması gibi eylemler için tasarlanmamıştır.

## Lisans

bkz. [LICENSE](LICENSE).
