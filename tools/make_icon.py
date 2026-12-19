"""アプリアイコンを生成する (要 Pillow)。

使い方: python tools/make_icon.py
出力:   assets/icon.png (256px, ウィンドウ用), assets/icon.ico (exe 用)
"""

from pathlib import Path

from PIL import Image, ImageDraw

ASSETS = Path(__file__).resolve().parent.parent / "assets"
S = 2048  # 描画サイズ。縮小してアンチエイリアスをかける
K = S / 256  # 座標は 256px 基準で書く

WHITE = (250, 252, 255, 255)
NAVY = (22, 34, 56, 255)
ORANGE = (255, 138, 36, 255)


def box(*v):
    return [round(x * K) for x in v]


def circle(d, cx, cy, r, fill):
    d.ellipse(box(cx - r, cy - r, cx + r, cy + r), fill=fill)


def background():
    """青のグラデーションの角丸四角"""
    grad = Image.new("RGBA", (1, 256))
    for y in range(256):
        t = y / 255
        a, b = (46, 160, 240), (18, 92, 190)
        grad.putpixel((0, y), tuple(round(p + (q - p) * t) for p, q in zip(a, b)) + (255,))
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle(box(6, 6, 250, 250), round(54 * K), fill=255)
    img = Image.new("RGBA", (S, S))
    img.paste(grad.resize((S, S)), (0, 0), mask)
    return img


def bell(d, cx, cy, s, fill):
    """呼び鈴マーク"""
    circle(d, cx, cy - 15 * s, 3.5 * s, fill)
    d.pieslice(box(cx - 11 * s, cy - 14 * s, cx + 11 * s, cy + 8 * s), 180, 360, fill=fill)
    d.polygon(
        box(cx - 11 * s, cy - 3.2 * s, cx + 11 * s, cy - 3.2 * s, cx + 15 * s, cy + 9 * s, cx - 15 * s, cy + 9 * s),
        fill=fill,
    )
    d.pieslice(box(cx - 5 * s, cy + 6 * s, cx + 5 * s, cy + 16 * s), 0, 180, fill=fill)


def draw_full():
    img = background()
    d = ImageDraw.Draw(img)
    # 電波 (左右)
    for r in (84, 106):
        b = box(128 - r, 88 - r, 128 + r, 88 + r)
        d.arc(b, -28, 28, fill=(255, 255, 255, 255), width=round(9 * K))
        d.arc(b, 152, 208, fill=(255, 255, 255, 255), width=round(9 * K))
    # 本体
    d.rounded_rectangle(box(70, 24, 186, 232), round(30 * K), fill=WHITE)
    # カメラ
    circle(d, 128, 88, 43, NAVY)
    circle(d, 128, 88, 30, (44, 112, 200, 255))
    circle(d, 128, 88, 17, (12, 20, 38, 255))
    circle(d, 117, 77, 8, WHITE)
    # 呼び鈴ボタン
    circle(d, 128, 182, 34, ORANGE)
    bell(d, 128, 182, 1.25, WHITE)
    return img


def draw_small():
    """16〜32px 用。細部を省いて大きく描く"""
    img = background()
    d = ImageDraw.Draw(img)
    d.rounded_rectangle(box(56, 18, 200, 238), round(34 * K), fill=WHITE)
    circle(d, 128, 88, 54, NAVY)
    circle(d, 128, 88, 25, (90, 180, 255, 255))
    circle(d, 128, 190, 32, ORANGE)
    return img


def main():
    ASSETS.mkdir(exist_ok=True)
    full, small = draw_full(), draw_small()
    frames = [
        (small if n <= 32 else full).resize((n, n), Image.Resampling.LANCZOS)
        for n in (16, 20, 24, 32, 40, 48, 64, 128, 256)
    ]
    frames[-1].save(ASSETS / "icon.png")
    frames[-1].save(
        ASSETS / "icon.ico", sizes=[f.size for f in frames], append_images=frames[:-1]
    )


if __name__ == "__main__":
    main()
