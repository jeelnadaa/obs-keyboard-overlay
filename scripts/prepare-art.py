"""Slice the six-cell transparent character master and bake desk and legend textures."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import json, sys
root = Path(__file__).resolve().parents[1]
out = root / 'assets/themes/reyna-chibi'
out.mkdir(parents=True, exist_ok=True)
im = Image.open(sys.argv[1]).convert('RGBA')
for i, name in enumerate(['head_idle','head_blink','head_empress','body','hand_left','hand_right']):
    x, y = i%3*im.width//3, i//3*im.height//2
    tile = im.crop((x,y,x+im.width//3,y+im.height//2))
    # Discard invisible RGB and the faintest matte pixels before tight cropping.
    a = tile.getchannel('A').point(lambda p: 0 if p < 8 else min(255,round(p*255/253)))
    tile.putalpha(a)
    tile = tile.crop(a.getbbox())
    tile.save(out / ('reyna_'+name+'.png'))
    if name=='hand_right':
        for side,center in [('lmb',.30),('rmb',.70),('both',.50)]:
            # Locally bend each fingertip, preserving the wrist registration.
            import math
            warped = Image.new('RGBA',tile.size)
            for col in range(tile.width):
                strength = max(math.exp(-((col/tile.width-c)/.13)**2) for c in ([.3,.7] if side=='both' else [center]))
                shift = round(tile.height*0.035*strength)
                strip = tile.crop((col,0,col+1,tile.height))
                warped.paste(strip.resize((1,tile.height-shift)),(col,0))
            warped.save(out / ('reyna_hand_right_'+side+'.png'))
class ScaledSurface:
    """Author in scene units, rasterize outlines and curves at higher density."""
    def __init__(self, size, density=3):
        self.density = density
        self.image = Image.new('RGBA', tuple(n*density for n in size))
        self.pen = ImageDraw.Draw(self.image)
    def box(self, coords):
        return tuple(round(n*self.density) for n in coords)
    def rounded_rectangle(self, coords, radius, fill=None, outline=None, width=1):
        self.pen.rounded_rectangle(self.box(coords),radius*self.density,fill,outline,width*self.density)
    def line(self, coords, fill, width=1):
        self.pen.line(self.box(coords),fill,width*self.density)

def panel(name,size,fill,edge):
    d=ScaledSurface(size)
    im=d.image
    w,h=size
    d.rounded_rectangle((1,1,w-2,h-2),12,fill,edge,2)
    d.line((15,5,w-16,5),fill='#675572',width=1)
    for x in range(w-63,w-23,8):
        d.line((x,h-12,x+5,h-17),fill='#675572',width=2)
    im.save(out/(name+'.png'))
panel('desk_base',(800,158),'#201c2a','#58435f')
panel('mousepad',(198,134),'#322838','#786081')
# A feathered soul-light halo, and raised glass surfaces with rounded edges.
from PIL import ImageFilter
halo=Image.new('RGBA',(180,180))
hd=ImageDraw.Draw(halo)
hd.ellipse((25,25,155,155),fill=(200,38,252,145))
halo.filter(ImageFilter.GaussianBlur(14)).save(out/'aura.png')
d=ScaledSurface((274,30))
hud=d.image
d.rounded_rectangle((1,1,272,28),13,fill=(25,20,36,241),outline='#a675c3',width=1)
hud.save(out/'counter.png')
d=ScaledSurface((64,84))
mouse=d.image
d.rounded_rectangle((3,2,60,81),22,fill='#211d2e',outline='#876d98',width=2)
d.rounded_rectangle((7,5,56,76),19,fill='#393044',outline='#52405e')
d.line((31,46,31,74),fill='#9863bf',width=2)
d.rounded_rectangle((27,56,35,74),4,fill='#160f20',outline='#af77cf')
d.line((31,60,31,70),fill='#f1a5ff',width=2)
mouse.save(out/'mouse.png')
font_dir=root/'assets/fonts'
font_dir.mkdir(exist_ok=True)
labels=list(dict.fromkeys([k['label'] for k in json.loads((root/'assets/ansi.json').read_text(encoding='utf8'))]+list('0123456789')+['CPS','KPS','L','R','PEAK','↓','↑']))
(font_dir/'legends.json').write_text(json.dumps(labels))
import runpy
runpy.run_path(str(root/'scripts/keyboard-art.py'))

