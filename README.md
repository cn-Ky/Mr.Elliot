# Mr. Elliot 🎭

> *"Başka bir arkadaş."*

**Mr. Elliot**, Rust ile sıfırdan yazılmış, GUI'li, üç büyük platformda (Windows / Linux / macOS) çalışan bir **OSINT süitidir**. Tüm sorgular **yalnızca herkese açık kaynaklara** yapılır.

## Tasarım ilkeleri

- **Sıfır log:** Hiçbir sonuç, anahtar veya istek diske yazılmaz. Config dosyası yok, önbellek yok, telemetry yok. Program kapanınca her şey RAM'den silinir.
- **Yalnızca herkese açık kaynaklar:** Platform profil sayfaları, DNS-over-HTTPS, RDAP, crt.sh, Wayback Machine, GitHub public API vb. Hesap kaba kuvveti, veri brokeri veya breach dump kazıması **yoktur**.
- **Streaming:** Her modül görevi tamamlanır tamamlanmaz arayüze düşer; toplu bekleme yok.
- **Opsiyonel Tor/proxy:** Tek onay kutusu ile SOCKS5 (varsayılan `127.0.0.1:9050`) veya özel proxy üzerinden çıkış.

## Modüller

| Sekme | Ne yapar |
|---|---|
| **Kullanıcı Adı** | 46 herkese açık platformda (GitHub, Reddit, X, Instagram, Telegram, Steam, …) profil varlığı taraması |
| **E-posta** | MX doğrulaması, Gravatar (SHA-256), HIBP breach sorgusu *(resmî API anahtarı ile)* |
| **Domain** | 6 DNS kayıt türü, RDAP whois (registrar/NS/ tarihler), crt.sh subdomain'leri, robots/sitemap/security.txt |
| **IP** | Geo/ASN/ISP (ip-api), RDAP netblock, reverse DNS (PTR), Shodan port/banner özeti *(anahtar ile)* |
| **GitHub** | Profil, public event'lerden commit e-postası sızıntısı, gist özeti, yıldız sıralı repo listesi |
| **Telefon** | E.164 doğrulama, ülke kodu tahmini, numverify operatör sorgusu *(anahtar ile)*, web araması bağlantısı |
| **Görsel** | Yerel dosya SHA-256 + EXIF çıkarımı, ters arama şablonları (Yandex/Lens/Bing/TinEye) |
| **Arşiv & Paste** | Wayback CDX anlık görüntü sayımı, archive.today, paste dork'ları, GitHub code / grep.app bağlantıları |

## Derleme

Ön koşul: [Rust](https://rustup.rs) 1.75+

```bash
git clone https://github.com/KULLANICI_ADIN/mr-elliot
cd mr-elliot
cargo run --release
```

### Platform notları

- **Linux:** GTK dev paketleri gerekir:
  `sudo apt install libgtk-3-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev`
- **Windows:** Ekstra bir şey gerekmez; `target/release/mr-elliot.exe` üretilir.
- **macOS:** `cargo build --release`; universal binary için her iki hedefi derleyip `lipo -create` ile birleştirin.

CI her push'ta üç platform için binary üretir (`.github/workflows/ci.yml` → Actions artefaktları).

## Opsiyonel API anahtarları

Anahtarlar **yalnızca RAM'de** tutulur; Ayarlar panelinden girilir. Hiçbiri zorunlu değildir — girilmediğinde ilgili modül düzgün şekilde "atlandı" bildirir.

| Servis | Amaç | Ücretsiz kota |
|---|---|---|
| [HIBP](https://haveibeenpwned.com/API/Key) | Breach sorgusu | Ücretli (tek seferlik küçük bedel) |
| [Shodan](https://account.shodan.io/) | Port/banner istihbaratı | Ücretsiz katman var |
| [Numverify](https://numverify.com/) | Operatör/numara tipi | Ücretsiz katman var |
| GitHub token | API hız limiti 60/s → 500/s | Ücretsiz |

## Yasal / etik çerçeve

Bu araç **yalnızca herkese açık kaynaklardan pasif toplama** yapar. Kullanım hedeflerinizi sorgulama yetkiniz olduğunu doğrulayın. Araç; parola denemesi, hesap sızmalarına erişim, veri brokeri kazıması gibi eylemler için tasarlanmamıştır ve öyle bırakılmıştır.

## Lisans

MIT — bkz. [LICENSE](LICENSE).
