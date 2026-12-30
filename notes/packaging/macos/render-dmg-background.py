# Renders dmg-background.tiff, the install window's background (740×460 pt and its @2x in one file,
# the way Finder picks a Retina window background): the website's pixel-art meadow (site/public/bg.png)
# scaled with nearest-neighbour so its pixels stay crisp, a title in SF Rounded and a hand-drawn arrow
# between the two icons. Finder draws the icons and their names; scripts/make-dmg.sh places them
# (196 pt at {202, 224} and {538, 224}, names at 16 pt, the most Finder allows). Finder can't show a
# background per language, so the title is English. Run: python3 packaging/macos/render-dmg-background.py
# (needs Pillow).
import math, os, subprocess, tempfile
from PIL import Image, ImageDraw, ImageFont, ImageFilter
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')
W, H = 740, 460
bg = Image.open(os.path.join(root, 'site/public/bg.png')).convert('RGB')
def background(s):
    # cover-crop the 640x427 pixel art, then nearest-neighbour scale so pixels stay crisp
    bw,bh=bg.size; r=max(W/bw,H/bh)*1.45; cw,ch=W/r,H/r; x0=(bw-cw)*0.42; y0=0
    im=bg.crop((round(x0),round(y0),round(x0+cw),round(y0+ch))).resize((W*s,H*s),Image.NEAREST).convert('RGBA')
    d=ImageDraw.Draw(im)
    f=ImageFont.truetype('/System/Library/Fonts/SFNSRounded.ttf',26*s); f.set_variation_by_name('Heavy')
    t='Drag Halo notes into Applications'; tw=d.textlength(t,font=f)
    sh=Image.new('RGBA',im.size,(0,0,0,0)); ImageDraw.Draw(sh).text(((W*s-tw)/2,62*s),t,font=f,fill=(0,20,60,150)); sh=sh.filter(ImageFilter.GaussianBlur(4*s))
    im=Image.alpha_composite(im,sh); d=ImageDraw.Draw(im); d.text(((W*s-tw)/2,60*s),t,font=f,fill='white')
    # hand-drawn arc arrow: drawn 4x larger with round caps and joins, then scaled down so the edges are smooth
    k=4*s; lay=Image.new('RGBA',(W*k,H*k),(0,0,0,0)); ld=ImageDraw.Draw(lay)
    x1,x2,y,h=318,420,222,-18
    def at(t): return (x1+(x2-x1)*t, y+h*math.sin(math.pi*t)*(1-0.25*t))
    pts=[at(i/80) for i in range(81)]
    def stroke(ps,w):
        ps=[(px*k,py*k) for px,py in ps]; r=w*k/2
        ld.line(ps,fill=(255,255,255,240),width=round(w*k))
        for px,py in ps: ld.ellipse((px-r,py-r,px+r,py+r),fill=(255,255,255,240))
    # taper: thinner at the start, full width toward the head
    for i in range(80): stroke(pts[i:i+2],1.6+1.6*i/80)
    ex,ey=pts[-1]; px,py=pts[-6]; ang=math.atan2(ey-py,ex-px); L=11
    for d in (2.55,-2.55): stroke([(ex+L*math.cos(ang+d),ey+L*math.sin(ang+d)),(ex,ey)],3.2)
    sh=lay.resize((W*s,H*s),Image.LANCZOS)
    glow=Image.new('RGBA',sh.size,(0,20,60,0)); glow.putalpha(sh.getchannel('A').point(lambda v:v*0.35).filter(ImageFilter.GaussianBlur(3*s)))
    im=Image.alpha_composite(im,glow); im=Image.alpha_composite(im,sh)
    return im
with tempfile.TemporaryDirectory() as t:
    one, two = os.path.join(t, 'bg.png'), os.path.join(t, 'bg@2x.png')
    background(1).convert('RGB').save(one); background(2).convert('RGB').save(two)
    subprocess.run(['tiffutil', '-cathidpicheck', one, two, '-out', os.path.join(root, 'packaging/macos/dmg-background.tiff')], check=True)
