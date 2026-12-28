from pathlib import Path
from PIL import Image, ImageDraw

out = Path(__file__).resolve().parents[1] / "src-tauri" / "icons"
out.mkdir(parents=True, exist_ok=True)
size = 1024
image = Image.new("RGBA", (size, size))
draw = ImageDraw.Draw(image)
draw.rounded_rectangle((28, 28, 996, 996), radius=235, fill="#101d24", outline="#29434b", width=20)
draw.rounded_rectangle((174, 296, 793, 730), radius=85, outline="#43d9b0", width=42)
draw.rounded_rectangle((801, 420, 862, 601), radius=26, fill="#43d9b0")
draw.line([(242, 529), (362, 529), (421, 409), (502, 625), (565, 494), (622, 529), (723, 529)], fill="#e7fff8", width=39, joint="curve")
for pixels, name in [(32, "32x32.png"), (128, "128x128.png"), (256, "128x128@2x.png")]:
    image.resize((pixels, pixels), Image.Resampling.LANCZOS).save(out / name)
image.save(out / "icon.ico", sizes=[(16,16),(32,32),(48,48),(64,64),(128,128),(256,256)])
