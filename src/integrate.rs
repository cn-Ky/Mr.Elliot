//! Masaüstü entegrasyonu (Linux): uygulama menüsüne ("Applications") giriş + ikonlar.
//! `mr-elliot --install-desktop` ya da arayüzdeki düğme ile çalışır; .deb paketi
//! ve `install.sh` aynı dosyaları kendileri kurar. Windows (Başlat menüsü) ve
//! macOS (.app paketi) için kurulum paketleri release sürecinde üretilir.

#[cfg(target_os = "linux")]
mod imp {
    use std::path::PathBuf;

    const DESKTOP: &str = include_str!("../packaging/linux/mr-elliot.desktop");
    const ICONS: &[(u32, &[u8])] = &[
        (48, include_bytes!("../assets/icons/icon-48.png")),
        (64, include_bytes!("../assets/icons/icon-64.png")),
        (128, include_bytes!("../assets/icons/icon-128.png")),
        (256, include_bytes!("../assets/icons/icon-256.png")),
        (512, include_bytes!("../assets/icons/icon-512.png")),
    ];

    fn data_home() -> Option<PathBuf> {
        if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(x));
        }
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))
    }

    fn desktop_path() -> Option<PathBuf> {
        data_home().map(|d| d.join("applications/mr-elliot.desktop"))
    }

    pub fn is_installed() -> bool {
        desktop_path().map(|p| p.exists()).unwrap_or(false)
    }

    /// Exec değeri için boşluk/özel karakter güvenli alıntılama (Desktop Entry spec).
    pub fn exec_quote(path: &str) -> String {
        let mut s = String::from("\"");
        for c in path.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                s.push('\\');
            }
            if c == '%' {
                s.push('%');
            }
            s.push(c);
        }
        s.push('"');
        s
    }

    pub fn render_desktop(exe: &str) -> String {
        DESKTOP.replace("Exec=mr-elliot", &format!("Exec={}", exec_quote(exe)))
    }

    pub fn install() -> Result<String, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe = crate::update::clean_exe_path(&exe);
        let data = data_home().ok_or("HOME bulunamadı")?;
        let apps = data.join("applications");
        std::fs::create_dir_all(&apps).map_err(|e| e.to_string())?;
        for (size, bytes) in ICONS {
            let dir = data.join(format!("icons/hicolor/{size}x{size}/apps"));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::write(dir.join("mr-elliot.png"), bytes).map_err(|e| e.to_string())?;
        }
        let desktop = apps.join("mr-elliot.desktop");
        std::fs::write(&desktop, render_desktop(&exe.to_string_lossy())).map_err(|e| e.to_string())?;
        // Önbellekleri tazele (yoksa sessizce geç)
        let _ = std::process::Command::new("update-desktop-database").arg(&apps).status();
        let _ = std::process::Command::new("gtk-update-icon-cache")
            .args(["-q", "-t", "-f"])
            .arg(data.join("icons/hicolor"))
            .status();
        Ok(format!("{} oluşturuldu — «Mr. Elliot» artık uygulama menüsünde.", desktop.display()))
    }

    pub fn uninstall() -> Result<String, String> {
        let data = data_home().ok_or("HOME bulunamadı")?;
        let _ = std::fs::remove_file(data.join("applications/mr-elliot.desktop"));
        for (size, _) in ICONS {
            let _ = std::fs::remove_file(data.join(format!("icons/hicolor/{size}x{size}/apps/mr-elliot.png")));
        }
        let _ = std::process::Command::new("update-desktop-database")
            .arg(data.join("applications"))
            .status();
        Ok("Uygulama menüsü girişi kaldırıldı.".into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn exec_line_is_quoted() {
            let d = render_desktop("/home/u/My Apps/mr-elliot");
            assert!(d.contains("Exec=\"/home/u/My Apps/mr-elliot\"\n"));
            assert!(d.contains("Icon=mr-elliot"));
            assert!(d.contains("Terminal=false"));
            assert_eq!(exec_quote("/a$b"), "\"/a\\$b\"");
        }
    }
}

#[cfg(target_os = "linux")]
pub use imp::{install, is_installed, uninstall};

#[cfg(not(target_os = "linux"))]
pub fn install() -> Result<String, String> {
    Err("Bu işlem yalnızca Linux içindir: Windows'ta kurulum sihirbazı, macOS'ta .dmg içindeki Mr. Elliot.app kullanılır.".into())
}
#[cfg(not(target_os = "linux"))]
pub fn uninstall() -> Result<String, String> {
    install()
}
#[cfg(not(target_os = "linux"))]
pub fn is_installed() -> bool {
    true
}
