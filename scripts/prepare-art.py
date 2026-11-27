"""Slice the six-cell transparent character master and bake desk and legend textures."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import json, sys
root = Path(__file__).resolve().parents[1]
agent = sys.argv[2] if len(sys.argv) > 2 else 'reyna'
if agent not in ('reyna','jett','chamber','omen'):
    raise ValueError('Unknown character')
jett = agent == 'jett'
out = root / 'assets/themes' / (agent+'-chibi')
out.mkdir(parents=True, exist_ok=True)
im = Image.open(sys.argv[1]).convert('RGBA')
for i, name in enumerate(['head_idle','head_blink','head_empress','body','hand_left','hand_right']):
    x = i%3*im.width//3
    split = round(im.height * 0.475) if agent == 'chamber' else im.height//2
    top, bottom = (0,split) if i < 3 else (split,im.height)
    tile = im.crop((x,top,x+im.width//3,bottom))
    # Discard invisible RGB and the faintest matte pixels before tight cropping.
    a = tile.getchannel('A').point(lambda p: 0 if p < 8 else min(255,round(p*255/253)))
    tile.putalpha(a)
    tile = tile.crop(a.getbbox())
    tile.save(out / (agent+'_'+name+'.png'))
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
            warped.save(out / (agent+'_hand_right_'+side+'.png'))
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
    d.line((15,5,w-16,5),fill='#557c8c' if jett else '#675572',width=1)
    for x in range(w-63,w-23,8):
        d.line((x,h-12,x+5,h-17),fill='#557c8c' if jett else '#675572',width=2)
    im.save(out/(name+'.png'))
panel('desk_base',(800,158),'#19252b' if jett else '#201c2a','#49616d' if jett else '#58435f')
panel('mousepad',(198,134),'#22343d' if jett else '#322838','#537682' if jett else '#786081')
# A feathered soul-light halo, and raised glass surfaces with rounded edges.
from PIL import ImageFilter
halo=Image.new('RGBA',(180,180))
hd=ImageDraw.Draw(halo)
hd.ellipse((25,25,155,155),fill=(82,216,243,140) if jett else (200,38,252,145))
halo.filter(ImageFilter.GaussianBlur(14)).save(out/'aura.png')
d=ScaledSurface((274,30))
hud=d.image
d.rounded_rectangle((1,1,272,28),13,fill=(14,35,49,241) if jett else (25,20,36,241),outline='#73b8c6' if jett else '#a675c3',width=1)
hud.save(out/'counter.png')
d=ScaledSurface((64,84))
mouse=d.image
d.rounded_rectangle((3,2,60,81),22,fill='#102b38' if jett else '#211d2e',outline='#72bfce' if jett else '#876d98',width=2)
d.rounded_rectangle((7,5,56,76),19,fill='#21475a' if jett else '#393044',outline='#448297' if jett else '#52405e')
d.line((31,46,31,74),fill='#56bfd1' if jett else '#9863bf',width=2)
d.rounded_rectangle((27,56,35,74),4,fill='#102331' if jett else '#160f20',outline='#8cd8dc' if jett else '#af77cf')
d.line((31,60,31,70),fill='#99f4ff' if jett else '#f1a5ff',width=2)
mouse.save(out/'mouse.png')
font_dir=root/'assets/fonts'
font_dir.mkdir(exist_ok=True)
labels=list(dict.fromkeys([k['label'] for k in json.loads((root/'assets/ansi.json').read_text(encoding='utf8'))]+list('0123456789')+['CPS','KPS','L','R','PEAK','↓','↑']))
(font_dir/'legends.json').write_text(json.dumps(labels))
import runpy
runpy.run_path(str(root/'scripts/keyboard-art.py'))


if jett:
    from PIL import ImageOps
    key_dir=out/'keyboard'
    key_dir.mkdir(exist_ok=True)
    for skin, shadow, midtone, highlight in [
        ('compact_plate', '#081923', '#226074', '#92e4ef'),
        ('compact_graphite', '#0b202e', '#327287', '#a9deec'),
        ('compact_plum', '#103747', '#268fa1', '#b5eff2'),
        ('compact_porcelain', '#315867', '#9ddbe2', '#efffff'),
        ('compact_lit', '#246b83', '#5fe8fa', '#ecffff'),
        ('standard', '#0b2634', '#337488', '#b0e5ef'),
        ('movement', '#204856', '#65aebc', '#d9ffff'),
        ('ability', '#0e3143', '#287f93', '#b0f2f4'),
        ('pressed', '#185971', '#42d3ed', '#dfffff'),
    ]:
        original = Image.open(root/'assets/keyboard'/(skin+'.png')).convert('RGBA')
        tinted = ImageOps.colorize(ImageOps.grayscale(original), shadow, highlight, midtone)
        tinted.putalpha(original.getchannel('A'))
        tinted.save(key_dir/(skin+'.png'))

if agent in ('chamber', 'omen'):
    from PIL import ImageOps
    # Enamel, metallic inlay, and illuminated caps use distinct tonal ramps.
    if agent == 'chamber':
        enamel = ('#111827', '#40475b', '#d3b98a')
        inlay = ('#3d291e', '#a37539', '#ffda83')
        ivory = ('#4c4236', '#d3bb8a', '#fff3cc')
        lit = ('#85562b', '#ffc268', '#fff9df')
    else:
        enamel = ('#101322', '#4d466e', '#9d96bc')
        inlay = ('#27223e', '#65558e', '#cbc0ff')
        ivory = ('#31394f', '#a3bede', '#daeaff')
        lit = ('#25465f', '#71c9fa', '#ebfbff')
    key_dir = out/'keyboard'
    key_dir.mkdir(exist_ok=True)
    def tint(source, dest, ramp):
        original = Image.open(source).convert('RGBA')
        dark, middle, bright = ramp
        colored = ImageOps.colorize(ImageOps.grayscale(original), dark, bright, middle)
        colored.putalpha(original.getchannel('A'))
        colored.save(dest)
    for skin, ramp in {
        'compact_plate': enamel, 'compact_graphite': enamel, 'standard': enamel,
        'compact_plum': inlay, 'ability': inlay, 'compact_porcelain': ivory,
        'movement': ivory, 'compact_lit': lit, 'pressed': lit,
    }.items():
        tint(root/'assets/keyboard'/(skin+'.png'), key_dir/(skin+'.png'), ramp)
    for surface in ('desk_base', 'mousepad', 'mouse', 'counter', 'aura'):
        path = out/(surface+'.png')
        tint(path, path, lit if surface == 'aura' else enamel)
