use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::{Context as _, anyhow};
use futures::StreamExt;
use openh264::formats::YUVSource;
use retina::client::{
    Credentials, PlayOptions, Session, SessionGroup, SessionOptions, SetupOptions, Transport,
};
use retina::codec::{CodecItem, FrameFormat};
use tokio::sync::oneshot;

use crate::config::Config;

/// デコード済みの 1 フレーム (RGBA)
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Disconnected,
    Connecting,
    Streaming,
    Error(String),
}

/// ワーカースレッドと UI の共有状態
#[derive(Default)]
pub struct Shared {
    pub frame: Option<Frame>,
    pub frame_seq: u64,
    pub status: Option<Status>,
}

/// RTSP 受信 + H.264 デコードを行うバックグラウンドワーカー
pub struct StreamWorker {
    stop_tx: Option<oneshot::Sender<()>>,
    handle: Option<JoinHandle<()>>,
}

impl StreamWorker {
    pub fn start(cfg: Config, shared: Arc<Mutex<Shared>>, ctx: eframe::egui::Context) -> Self {
        let (stop_tx, stop_rx) = oneshot::channel();
        let handle = std::thread::spawn(move || {
            set_status(&shared, &ctx, Status::Connecting);
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    set_status(&shared, &ctx, Status::Error(e.to_string()));
                    return;
                }
            };
            let result = rt.block_on(async {
                tokio::select! {
                    r = run(&cfg, &shared, &ctx) => r,
                    _ = stop_rx => Ok(()),
                }
            });
            // ランタイム終了時に TEARDOWN 等の後処理が走るよう少し待つ
            rt.shutdown_timeout(Duration::from_secs(2));
            let status = match result {
                Ok(()) => Status::Disconnected,
                Err(e) => Status::Error(format!("{e:#}")),
            };
            set_status(&shared, &ctx, status);
        });
        Self {
            stop_tx: Some(stop_tx),
            handle: Some(handle),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(|h| h.is_finished())
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for StreamWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

fn set_status(shared: &Arc<Mutex<Shared>>, ctx: &eframe::egui::Context, status: Status) {
    if let Ok(mut s) = shared.lock() {
        s.status = Some(status);
    }
    ctx.request_repaint();
}

async fn run(
    cfg: &Config,
    shared: &Arc<Mutex<Shared>>,
    ctx: &eframe::egui::Context,
) -> anyhow::Result<()> {
    let url = url::Url::parse(&cfg.rtsp_url()).context("RTSP URL が不正です")?;
    let creds = if cfg.user.is_empty() {
        None
    } else {
        Some(Credentials {
            username: cfg.user.clone(),
            password: cfg.password.clone(),
        })
    };
    let options = SessionOptions::default()
        .creds(creds)
        .session_group(Arc::new(SessionGroup::default()))
        .user_agent("SwitchBotDoorPhoneCameraViewer".to_string());

    let connect = async {
        let mut session = Session::describe(url, options)
            .await
            .context("DESCRIBE に失敗しました")?;
        let video_i = session
            .streams()
            .iter()
            .position(|s| s.media() == "video" && s.encoding_name() == "h264")
            .ok_or_else(|| anyhow!("H.264 の映像ストリームが見つかりません"))?;
        session
            .setup(
                video_i,
                SetupOptions::default()
                    .transport(Transport::Tcp(Default::default()))
                    .frame_format(FrameFormat::SIMPLE),
            )
            .await
            .context("SETUP に失敗しました")?;
        let playing = session
            .play(PlayOptions::default())
            .await
            .context("PLAY に失敗しました")?;
        anyhow::Ok(playing.demuxed()?)
    };
    let mut demuxed = tokio::time::timeout(Duration::from_secs(15), connect)
        .await
        .map_err(|_| anyhow!("接続がタイムアウトしました"))??;

    let mut decoder = openh264::decoder::Decoder::new().context("H.264 デコーダの初期化に失敗")?;
    let mut streaming = false;

    loop {
        let item = tokio::time::timeout(Duration::from_secs(10), demuxed.next())
            .await
            .map_err(|_| anyhow!("映像の受信がタイムアウトしました"))?;
        let Some(item) = item else {
            return Err(anyhow!("カメラから切断されました"));
        };
        let CodecItem::VideoFrame(frame) = item.context("ストリーム受信エラー")? else {
            continue;
        };
        let yuv = match decoder.decode(frame.data()) {
            Ok(Some(yuv)) => yuv,
            Ok(None) => continue,
            // 途中参加などで参照フレームが欠けている場合は次のキーフレームまで読み飛ばす
            Err(_) => continue,
        };
        let (w, h) = yuv.dimensions();
        let mut rgba = vec![0u8; w * h * 4];
        yuv.write_rgba8(&mut rgba);
        let (out_w, out_h) = (cfg.width.max(1) as usize, cfg.height.max(1) as usize);
        let rgba = if (w, h) == (out_w, out_h) {
            rgba
        } else {
            resize_bilinear(&rgba, w, h, out_w, out_h)
        };
        {
            let mut s = shared.lock().map_err(|_| anyhow!("lock poisoned"))?;
            s.frame = Some(Frame {
                width: out_w,
                height: out_h,
                rgba,
            });
            s.frame_seq += 1;
            if !streaming {
                s.status = Some(Status::Streaming);
            }
        }
        streaming = true;
        ctx.request_repaint();
    }
}

/// RGBA 画像をバイリニア補間で指定解像度に変換する
fn resize_bilinear(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut dst = vec![0u8; dw * dh * 4];
    let sx_ratio = sw as f32 / dw as f32;
    let sy_ratio = sh as f32 / dh as f32;
    // 各列の参照位置と重みを先に計算しておく
    let cols: Vec<(usize, usize, f32)> = (0..dw)
        .map(|x| {
            let fx = ((x as f32 + 0.5) * sx_ratio - 0.5).clamp(0.0, (sw - 1) as f32);
            let x0 = fx as usize;
            (x0, (x0 + 1).min(sw - 1), fx - x0 as f32)
        })
        .collect();
    for (y, row) in dst.chunks_exact_mut(dw * 4).enumerate() {
        let fy = ((y as f32 + 0.5) * sy_ratio - 0.5).clamp(0.0, (sh - 1) as f32);
        let y0 = fy as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let wy = fy - y0 as f32;
        let r0 = &src[y0 * sw * 4..(y0 + 1) * sw * 4];
        let r1 = &src[y1 * sw * 4..(y1 + 1) * sw * 4];
        for (x, &(x0, x1, wx)) in cols.iter().enumerate() {
            for c in 0..4 {
                let top = r0[x0 * 4 + c] as f32 * (1.0 - wx) + r0[x1 * 4 + c] as f32 * wx;
                let bot = r1[x0 * 4 + c] as f32 * (1.0 - wx) + r1[x1 * 4 + c] as f32 * wx;
                row[x * 4 + c] = (top * (1.0 - wy) + bot * wy + 0.5) as u8;
            }
        }
    }
    dst
}

#[cfg(test)]
mod tests {
    use super::resize_bilinear;

    #[test]
    fn resize_to_720p() {
        // 1920x1080 の単色画像 -> 1280x720
        let src: Vec<u8> = [10u8, 20, 30, 255].repeat(1920 * 1080);
        let dst = resize_bilinear(&src, 1920, 1080, 1280, 720);
        assert_eq!(dst.len(), 1280 * 720 * 4);
        assert!(dst.chunks_exact(4).all(|p| p == [10, 20, 30, 255]));
    }

    #[test]
    fn upscale_keeps_corners() {
        // 2x1: 左が黒、右が白 -> 4x2 に拡大しても左端は黒、右端は白
        let src = vec![0, 0, 0, 255, 255, 255, 255, 255];
        let dst = resize_bilinear(&src, 2, 1, 4, 2);
        assert_eq!(&dst[0..4], &[0, 0, 0, 255]);
        assert_eq!(&dst[12..16], &[255, 255, 255, 255]);
    }
}
