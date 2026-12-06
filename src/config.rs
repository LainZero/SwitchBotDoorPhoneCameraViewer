use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// アプリケーション設定。exe と同じフォルダの `config.json` に保存される。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// SwitchBot API トークン
    pub token: String,
    /// RTSP ユーザー名
    pub user: String,
    /// RTSP パスワード
    pub password: String,
    /// カメラの IP アドレス
    pub ip_address: String,
    /// RTSP ポート
    pub port: u16,
    /// カメラの MAC アドレス (RTSP パスに使用)
    pub mac_address: String,
    /// ストリーム名 (例: live1)
    pub stream: String,
    /// 表示する映像の幅 (デコード後にこの解像度へ変換する)
    pub width: u32,
    /// 表示する映像の高さ
    pub height: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            token: String::new(),
            user: String::new(),
            password: String::new(),
            ip_address: String::new(),
            port: 554,
            mac_address: String::new(),
            stream: "live1".to_string(),
            width: 1280,
            height: 720,
        }
    }
}

impl Config {
    /// exe と同階層の config.json のパス
    pub fn path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("config.json")
    }

    /// config.json を読み込む。存在しなければ既定値で作成する。
    pub fn load() -> (Self, Option<String>) {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(cfg) => (cfg, None),
                Err(e) => (
                    Config::default(),
                    Some(format!("config.json の読み込みに失敗しました: {e}")),
                ),
            },
            Err(_) => {
                let cfg = Config::default();
                let err = cfg
                    .save()
                    .err()
                    .map(|e| format!("config.json の作成に失敗しました: {e}"));
                (cfg, err)
            }
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let text = serde_json::to_string_pretty(self)?;
        std::fs::write(Self::path(), text)?;
        Ok(())
    }

    /// RTSP URL (認証情報なし)。認証情報は retina の Credentials で別途渡す。
    pub fn rtsp_url(&self) -> String {
        format!(
            "rtsp://{}:{}/{}/{}",
            self.ip_address.trim(),
            self.port,
            self.mac_address.trim(),
            self.stream.trim()
        )
    }

    /// 表示用 RTSP URL (パスワードは伏せ字)
    pub fn rtsp_url_masked(&self) -> String {
        format!(
            "rtsp://{}:****@{}:{}/{}/{}",
            self.user,
            self.ip_address.trim(),
            self.port,
            self.mac_address.trim(),
            self.stream.trim()
        )
    }
}
