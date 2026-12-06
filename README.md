# SwitchBotDoorPhoneCameraViewer

SwitchBot ドアホンのカメラ映像を RTSP で受信して表示する Rust 製 GUI アプリ (egui / retina / openh264)。

## ビルド

```
cargo build --release
```

`target/release/switchbot_doorphone_viewer.exe` が生成されます。

## 設定

設定は exe と同じフォルダの `config.json` に保存されます (初回起動時に自動作成、アプリの「⚙ 設定」から編集可能)。
書式は `config.example.json` を参照してください。

RTSP URL は `rtsp://<user>:<password>@<ip_address>:<port>/<mac_address>/<stream>` の形で組み立てられます。

## 使い方

起動時は切断状態です。「▶ 接続」で映像の受信を開始し、「⏹ 切断」で停止します。
