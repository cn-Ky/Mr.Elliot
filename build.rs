//! Windows: exe dosyasına "Mr." ikonunu ve sürüm bilgisini gömer
//! (Gezgin, görev çubuğu ve Başlat menüsünde doğru ikon için).

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/icon.ico");
        res.set("ProductName", "Mr. Elliot");
        res.set("FileDescription", "Mr. Elliot — OSINT Suite");
        res.set("CompanyName", "Mr. Elliot");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Windows ikonu gömülemedi: {e}");
        }
    }
}
