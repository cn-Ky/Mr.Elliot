# Mr. Elliot 🎭

> *"Başka bir arkadaş."*

**Mr. Elliot**, Rust ile sıfırdan yazılmış, GUI + CLI, üç büyük platformda (Windows / Linux / macOS) çalışan bir **OSINT süitidir**. Tüm sorgular **yalnızca herkese açık kaynaklara** yapılır.

## Sürüm 2.0'da yeni

- **Gerçek bilgi çıkarma:** Artık yalnızca varlık taraması yok — sayfa başlıkları, görünen adlar, Gravatar profil JSON'u (isim/konum/bağlı hesaplar), GitHub SSH anahtarları ve organizasyonları, ana sayfadaki e-posta ve sosyal medya bağlantıları toplanır.
- **Yanlış-pozitif düzeltmesi:** Durum kodu yetmeyen siteler (Instagram, Telegram, Steam, Twitch, Pinterest, Bluesky, YouTube) için **işaretçi/başlık tabanlı tespit** motoru. Bot koruması olan siteler (Reddit, TikTok, Spotify, Medium) artık dürüstçe "belirsiz" bildirir.
- **62 platform** kullanıcı adı taraması (46 → 62).
- **Yeni domain veri kaynakları:** SPF/DMARC/DKIM kontrolü, HackerTarget subdomain araması, urlscan.io geçmişi, ana sayfa teknoloji/CDN tespiti.
- **Yeni IP kaynakları:** ipwho.is zengin geo + **DNSBL kara liste kontrolü** (DroneBL, SpamCop, SORBS — DNS üzerinden).
- **CLI modu:** `mr-elliot --cli <modül> <hedef>` — betik otomasyonu ve headless kullanım.
- **CSV / JSON dışa aktarma** (kullanıcı onayıyla), ilerleme çubuğu, eşzamanlılık sınırı (10 görev), FOUND-üste sıralama.

## Tasarım ilkeleri

- **Sıfır log:** Hiçbir sonuç veya anahtar diske yazılmaz; config dosyası yok, telemetry yok. Sonuçlar yalnızca kullanıcı açıkça CSV/JSON olarak dışa aktarırsa kaydedilir.
- **Yalnızca herkese açık kaynaklar:** Platform profil sayfaları, DNS-over-HTTPS, RDAP, crt.sh, Wayback, urlscan.io, HackerTarget, Gravatar, GitHub public API vb. Hesap kaba kuvveti, veri brokeri veya breach dump kazıması **yoktur**.
- **Streaming:** Her modül görevi tamamlanır tamamlanmaz arayüze düşer.
- **Opsiyonel Tor/proxy:** Tek onay kutusu ile SOCKS5 (varsayılan `127.0.0.1:9050`) veya özel proxy üzerinden çıkış.

## Modüller

| Sekme | Ne yapar |
|---|---|
| **Kullanıcı Adı** | 62 herkese açık platformda profil varlığı + görünen ad çıkarımı |
| **E-posta** | MX doğrulaması, Gravatar avatar **+ profil JSON** (isim/konum/bağlı hesaplar), HIBP breach *(anahtar ile)* |
| **Domain** | 6 DNS kayıt türü, **SPF/DMARC/DKIM**, RDAP whois, crt.sh, **HackerTarget subdomain**, **urlscan.io**, **ana sayfa başlık/açıklama/teknoloji/e-posta/sosyal** çıkarımı, robots/sitemap/security.txt |
| **IP** | Geo/ASN/ISP (ip-api + **ipwho.is**), RDAP netblock, reverse DNS (PTR), **DNSBL kara liste** (DroneBL/SpamCop/SORBS), Shodan port özeti *(anahtar ile)* |
| **GitHub** | Profil, commit e-postası sızıntısı, gist özeti, yıldız sıralı repolar, **public SSH anahtarları**, **organizasyonlar** |
| **Telefon** | E.164 doğrulama, **90+ ülke kodu** tahmini, numverify *(anahtar ile)*, web araması |
| **Görsel** | Yerel dosya SHA-256 + EXIF çıkarımı, ters arama şablonları (Yandex/Lens/Bing/TinEye) |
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
Modüller: `user`, `email`, `domain`, `ip`, `github`, `phone`, `archive`.
Anahtarlar ortam değişkenlerinden alınır: `MRELLIOT_HIBP`, `MRELLIOT_SHODAN`, `MRELLIOT_NUMVERIFY`, `MRELLIOT_GITHUB`, `MRELLIOT_PROXY`.
> Not: Windows'ta release derlemesi konsolu gizler; CLI çıktısı için debug derleme kullanın veya Linux/macOS'ta çalıştırın.

## Derleme

Ön koşul: [Rust](https://rustup.rs) 1.75+

```bash
git clone https://github.com/cn-Ky/Mr.Elliot
cd Mr.Elliot
cargo run --release
```

### Platform notları

- **Linux:** GTK dev paketleri gerekir:
  `sudo apt install libgtk-3-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev`
- **Windows:** Ekstra bir şey gerekmez; `target/release/mr-elliot.exe` üretilir.
- **macOS:** `cargo build --release`; universal binary için her iki hedefi derleyip `lipo -create` ile birleştirin.

CI etiket push'larında üç platform için binary üretir (`.github/workflows/release.yml`).

## Opsiyonel API anahtarları

Anahtarlar **yalnızca RAM'de** tutulur; Ayarlar panelinden girilir (CLI'da ortam değişkeniyle). Hiçbiri zorunlu değildir.

| Servis | Amaç | Ücretsiz kota |
|---|---|---|
| [HIBP](https://haveibeenpwned.com/API/Key) | Breach sorgusu | Ücretli |
| [Shodan](https://account.shodan.io/) | Port/banner istihbaratı | Ücretsiz katman var |
| [Numverify](https://numverify.com/) | Operatör/numara tipi | Ücretsiz katman var |
| GitHub token | API hız limiti 60/s → 500/s | Ücretsiz |

## Yasal / etik çerçeve

Bu araç **yalnızca herkese açık kaynaklardan pasif toplama** yapar. Kullanım öncesi hedeflerinizi sorgulama yetkiniz olduğunu doğrulayın. Araç; parola denemesi, hesap sızmalarına erişim, veri brokeri kazıması gibi eylemler için tasarlanmamıştır.

## Lisans

bkz. [LICENSE](LICENSE).
