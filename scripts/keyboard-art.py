"""Bake antialiased keycap profiles and high-resolution legends for the overlay."""
from pathlib import Path
import json
from PIL import Image, ImageDraw, ImageFont

assets = Path(__file__).resolve().parents[1] / "assets"
out = assets / "keyboard"
out.mkdir(exist_ok=True)
palettes = {
    "standard": ("#605d71", "#373447", "#242232", "#9390a3"),
    "movement": ("#8874b3", "#5d4c86", "#3c3057", "#d6bff8"),
    "ability": ("#825d88", "#593b61", "#37293f", "#d8a5d7"),
    "pressed": ("#bc6ff0", "#8d41c1", "#573076", "#f4d7ff"),
}
def rgb(s):
    return tuple(bytes.fromhex(s[1:]))

for name, (top, bottom, wall, rim) in palettes.items():
    image = Image.new("RGBA", (240, 160))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((0, 0, 239, 159), 22, fill="#171421")
    draw.rounded_rectangle((3, 3, 236, 155), 20, fill=wall, outline=rim, width=2)
    y = 12 if name == "pressed" else 5
    end = 146 if name == "pressed" else 135
    mask = Image.new("L", image.size)
    ImageDraw.Draw(mask).rounded_rectangle((10, y, 229, end), 16, fill=255)
    face = Image.new("RGBA", image.size)
    shading = ImageDraw.Draw(face)
    for row in range(y, end + 1):
        t = (row-y)/(end-y)
        color = tuple(round(a*(1-t)+b*t) for a,b in zip(rgb(top),rgb(bottom)))
        shading.line((8,row,231,row), fill=color)
    image.paste(face, mask=mask)
    draw.line((25,y+2,214,y+2),fill=rim,width=3)
    image.save(out/(name+".png"))

# Sculpted keycaps for the cropped board. All profiles share the same socket;
# dropping the top surface leaves the surrounding plate visible on a press.
for name, top, side, edge in [
    ("graphite", "#363642", "#24232d", "#545361"),
    ("porcelain", "#e2dae8", "#9e96aa", "#f6eff8"),
    ("plum", "#66506f", "#47374f", "#897394"),
    ("lit", "#d999ff", "#8748af", "#f4d6ff"),
]:
    tile = Image.new("RGBA", (180, 160))
    pen = ImageDraw.Draw(tile)
    pen.rounded_rectangle((1, 1, 178, 158), 19, fill="#101015")
    pen.rounded_rectangle((3, 4, 176, 153), 18, fill=side)
    y = 14 if name == "lit" else 5
    pen.rounded_rectangle((10, y, 169, 128+y), 14, fill=edge)
    pen.rounded_rectangle((12, y+3, 167, 127+y), 12, fill=top)
    tile.save(out/("compact_"+name+".png"))

plate = Image.new("RGBA",(580,292))
pen = ImageDraw.Draw(plate)
pen.rounded_rectangle((0,0,579,291),19,fill="#131319",outline="#645c70",width=2)
pen.rounded_rectangle((5,5,574,283),15,fill="#222129",outline="#38363f",width=2)
for x,y in [(12,13),(566,13),(12,278),(566,278)]:
    pen.ellipse((x-3,y-3,x+3,y+3),fill="#0d0c11",outline="#6c6473")
plate.save(out/"compact_plate.png")

labels = json.loads((assets/"fonts/legends.json").read_text())
for label in ("Lock position","Drag desk to move","Click a key to rebind","Press a key","Click outside to cancel"):
    if label not in labels: labels.append(label)
(assets/"fonts/legends.json").write_text(json.dumps(labels))
atlas = Image.new("RGBA", (384*len(labels),72))
draw = ImageDraw.Draw(atlas)
font = ImageFont.truetype("C:/Windows/Fonts/seguisb.ttf", 36)
for i, label in enumerate(labels):
    draw.text((i*384+192,36),label,font=font,anchor="mm",fill="#fffaff")
atlas.save(assets/"fonts/legends.png")
