fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // exe ファイルにアイコンを埋め込む
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .expect("アイコンの埋め込みに失敗しました");
    }
}
