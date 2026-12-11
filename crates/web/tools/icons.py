"""Rasterizes the Nada logo (docs/design/Logo.dc.html) into PWA icons. Usage: icons.py OUT_DIR"""
import sys, zlib, struct, os
AMBER=(0xFF,0xB1,0x3D); INK=(0x0B,0x0C,0x10)
# Logo geometry in a 32x32 box: (x, y, w, h, r) rounded rects, plus a circle.
BARS=[(7,13,3.2,6,1.6),(12.4,8,3.2,16,1.6),(17.8,11,3.2,10,1.6)]
DOT=(24.6,16,1.9)
def in_rrect(px,py,x,y,w,h,r):
    if px<x or px>x+w or py<y or py>y+h: return False
    cx=min(max(px,x+r),x+w-r); cy=min(max(py,y+r),y+h-r)
    return (px-cx)**2+(py-cy)**2<=r*r
def shade(u,v,maskable):
    # u,v in logo units (0..32). Returns rgba.
    if maskable:
        bg=AMBER  # full bleed
    else:
        if not in_rrect(u,v,0,0,32,32,9): return None
        bg=AMBER
    for b in BARS:
        if in_rrect(u,v,*b): return INK
    if (u-DOT[0])**2+(v-DOT[1])**2<=DOT[2]**2: return INK
    return bg
def render(size,maskable,path):
    ss=4; rows=[]
    # maskable: glyph scaled to the 80% safe zone, centred.
    scale = 32/(size*0.8) if maskable else 32/size
    off = (size-size*0.8)/2 if maskable else 0
    for y in range(size):
        row=bytearray([0])
        for x in range(size):
            acc=[0,0,0,0]
            for sy in range(ss):
                for sx in range(ss):
                    px=(x+(sx+.5)/ss-off)*scale; py=(y+(sy+.5)/ss-off)*scale
                    c=shade(px,py,maskable)
                    if c is None: continue
                    acc[0]+=c[0];acc[1]+=c[1];acc[2]+=c[2];acc[3]+=255
            n=ss*ss; a=acc[3]//n
            if a: row+=bytes([acc[0]*255//acc[3],acc[1]*255//acc[3],acc[2]*255//acc[3],a])
            else: row+=bytes([0,0,0,0])
        rows.append(bytes(row))
    raw=b''.join(rows)
    def chunk(t,d): return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)&0xffffffff)
    png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',size,size,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw,9))+chunk(b'IEND',b'')
    open(path,'wb').write(png)
out=sys.argv[1]
render(192,False,os.path.join(out,'icon-192.png'))
render(512,False,os.path.join(out,'icon-512.png'))
render(512,True,os.path.join(out,'icon-maskable-512.png'))
render(180,True,os.path.join(out,'apple-touch-icon.png'))
render(32,False,os.path.join(out,'favicon-32.png'))
