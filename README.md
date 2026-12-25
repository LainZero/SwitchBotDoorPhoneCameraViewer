# SwitchBotDoorPhoneCameraViewer

SwitchBot ドアホンのカメラ映像を RTSP で受信して表示する Rust 製 GUI アプリ (egui / retina / openh264)。

## ビルド

```
cargo build --release
```

`target/release/switchbot_doorphone_viewer.exe` が生成されます。

## インストーラー

`SwitchBotDoorPhoneCameraViewer-v<バージョン>-setup.exe` を実行します。

- 管理者権限は不要で、`%LOCALAPPDATA%\Programs\SwitchBotDoorPhoneCameraViewer` にインストールします
- 新しいバージョンは上書きインストールでき、`config.json` の設定は残ります
- アプリの起動中は、インストールもアンインストールもできません (終了を促します)
- アンインストール時に、設定も削除するかを選べます
- zip 版から移行する場合は、インストール先に zip 版の `config.json` をコピーしてください

### インストーラーの作成

[Inno Setup 6](https://jrsoftware.org/isinfo.php) と MinGW-w64 (`g++` / `objdump` に PATH が通っていること) が必要です。

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

DLL を内蔵した配布用の exe をビルドし、`target\installer` にインストーラーを作ります。バージョンは `Cargo.toml` の値が使われます。

## 設定

設定は exe と同じフォルダの `config.json` に保存されます (初回起動時に自動作成、アプリの「⚙ 設定」から編集可能)。
書式は `config.example.json` を参照してください。

RTSP URL は `rtsp://<user>:<password>@<ip_address>:<port>/<mac_address>/<stream>` の形で組み立てられます。

## 使い方

起動時は切断状態です。「▶ 接続」で映像の受信を開始し、「⏹ 切断」で停止します。
