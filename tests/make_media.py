"""Generate a silent, original moving landscape for player regression tests."""
import math
import os
from pathlib import Path
import subprocess
import sys
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'build/python'))
import numpy as np
FF = os.environ.get('FFMPEG_EXE')
if not FF:
    from imageio_ffmpeg import get_ffmpeg_exe
    FF = get_ffmpeg_exe()
OUT = ROOT / 'build/samples'
OUT.mkdir(exist_ok=True, parents=True)
W, H, fps = 1280, 720, 24
N = 12 * fps

def rgb(code):
    return np.array([int(code[j:j+2],16) for j in (0,2,4)], np.float32)

def lerp(c1, c2, amount):
    return c1 + (c2-c1)*np.clip(amount,0,1)[...,None]

def landscape(index, count):
    rng = np.random.default_rng(905 + index)
    pal=[
        ['152756','c5687f','ff9c6e','ffdc86','974e71','4e3364','27284b','121832','080c20'],
        ['0d193f','2577a2','58d2c4','fff4d2','256577','1f4960','163449','0e1e34','080e20'],
        ['1a103e','974c92','ef8892','ffdfc5','7d457d','542854','3a1c41','1a1631','0d0920'],
        ['10213f','736798','ff9666','ffe3a2','856176','46436b','2d3351','171e37','0d1226'],
        ['172c43','4f928d','fbd49a','fff9dd','577887','25445f','142b47','0a1934','041226'],
    ][index]
    night,mid,edge,solar,far,distant,ridge,shadow,ink=map(rgb,pal)
    margin=60
    w=W+margin
    Y,X=np.mgrid[0:H,0:w].astype(np.float32)
    center=int(([.34,.59,.22,.46,.38][index])*w)
    sun=H*(.408+index*.014)
    radius=H*(.084+index*.007)
    horizon=int(H*.647)
    y=Y[:horizon]/horizon
    x=X[:horizon]
    sky=lerp(night,mid,y**1.25)
    sky=lerp(sky,edge,(y-.53)/.44)
    d=np.hypot(x-center,Y[:horizon]-sun)
    sky=lerp(sky,solar,.61*np.exp(-d/163))
    sky=lerp(sky,solar,(radius-d+1)/2)
    for _ in range(125):
        cx=int(rng.integers(0,w));cy=int(rng.integers(0,int(horizon*.6)))
        sky[cy,cx]+=rng.uniform(20,115)*(1-cy/horizon)
    for _ in range(60):
        cx=float(rng.uniform(0,w));cy=int(rng.uniform(95,horizon-65))
        width=rng.uniform(48,320);alpha=rng.uniform(.035,.18)
        for nl in range(int(rng.uniform(1,5))):
            mask=np.maximum(0,1-abs(x[0]-cx)/(width+nl*13))
            sky[cy+nl]=lerp(sky[cy+nl],edge,mask*alpha)
    def noise(scale):
        n=int(w/scale)+2
        return np.interp(np.arange(w),np.linspace(0,w,n),rng.uniform(-1,1,n))
    def mountains(seed,pos,amp):
        rng2=np.random.default_rng(seed)
        xx=np.arange(w)
        shape=sum(noise(max(2,164/(2**j)))*.54**j for j in range(7))
        return np.clip(pos-amp*(.5+shape*.4+np.abs(xx-center)/w*.52)+rng2.uniform(-1,1),30,horizon).astype(np.int32)
    for k,color in enumerate([far,distant,ridge,shadow]):
        height=mountains(k+1,horizon+18+k*11,164-20*k)
        mask=Y[:horizon]>=height
        sheen=.39*np.exp(-abs(x-center)/212)*(.35+.65*(1-k/4))
        haze=np.clip(1-(horizon-Y[:horizon])/78,0,1)
        slope=lerp(color,edge,.24*haze+sheen)
        sky[mask]=slope[mask]
    lakeH=H-horizon
    y0,x0=Y[horizon:],X[horizon:]
    v=(y0-horizon)/lakeH
    water=lerp(mid,ridge,np.sqrt(v)*.84)
    water=lerp(water,edge,.42*np.exp(-abs(x0-center)/360))
    reflecting=sky[horizon-1-np.minimum(((y0-horizon)*.91).astype(int),horizon-1),x0.astype(int)]
    water=water*.59+reflecting*.41
    edgeHeight=H-22-((X[0]-W*.54)/W)**2*410+noise(90)*18+noise(32)*5+noise(8)*3
    foreground=Y>=edgeHeight
    for _ in range(410):
        left=bool(rng.integers(0,2))
        xx=float(rng.uniform(0,310)) if left else w-rng.uniform(0,360)
        xx=int(xx);bottom=int(edgeHeight[xx]+15)
        scale=abs(xx-w/2)/(w/2)
        hh=int(rng.uniform(25,210)*scale**2.5)
        for j in range(max(2,hh)):
            yy=bottom-hh+j
            if yy>=H or yy<0:continue
            radius2=max(1,int((j*.126)*(1-((j/(hh*.2))%1)*.52)*rng.uniform(.8,1.1)))
            foreground[yy,max(0,xx-radius2):min(w,xx+radius2)]=True
    noise0=rng.standard_normal((lakeH,1)).astype(np.float32)
    scene=np.empty((H,w,3),np.uint8)
    scene[:horizon]=np.clip(sky,0,255)
    base=rng.uniform(0,math.tau,(lakeH,1)).astype(np.float32)
    for n in range(count):
        t=n/count
        phase=t*math.tau
        wave=np.sin(base+phase*2+x0*.020)+.65*np.cos(y0*.86+x0*.034+phase)
        path=np.exp(-np.abs(x0-center+(wave*28+noise0*14)*(.2+v))/(24+v*80))
        amount=np.clip((.46+.47*wave+noise0*.16)*path,0,1)
        image=lerp(water,solar,amount)+wave[...,None]*3.2
        scene[horizon:]=np.clip(image,0,255)
        offset=int(30+30*math.sin(phase-.65))
        frame=scene[:,offset:offset+W].copy()
        frame[foreground[:,margin-offset:margin-offset+W]]=ink
        for j in range(5):
            birdX=int(W*(.56+.07*j+.075*math.sin(phase+j*.09)))
            birdY=int(H*(.325+.05*math.sin(j*1.6)+.012*math.cos(phase*2+j)))
            span=5+(j%3)*2
            for distance in range(-span,span+1):
                yy=int(birdY-math.sin(abs(distance)/span*2.35)*(3.1+math.sin(phase*8+j)*2.8))
                frame[yy:yy+2,birdX+distance]=ink
        yield frame.tobytes()

names=['A Lake at Sunset','Northern Lights','Dusk','Sunlit Trail','Valley Wind']
for index,name in enumerate(names):
    target=OUT/(name+'.mp4')
    count=N if index==0 else 96+index*24
    if target.exists() and target.stat().st_size>10000:continue
    print(name,flush=True)
    job=subprocess.Popen([FF,'-hide_banner','-loglevel','error','-y','-f','rawvideo','-pix_fmt','rgb24',
        '-s',f'{W}x{H}','-r',str(fps),'-i','pipe:0','-f','lavfi','-i','anullsrc=r=48000:cl=stereo',
        '-map','0:v','-map','1:a','-c:v','libx264','-preset','veryfast','-crf','16','-pix_fmt','yuv420p',
        '-g','24','-c:a','aac','-b:a','80k','-t',str(count/fps),'-shortest','-movflags','+faststart',str(target)],stdin=subprocess.PIPE)
    for frame in landscape(index,count):job.stdin.write(frame)
    job.stdin.close()
    if job.wait():raise SystemExit(job.returncode)
(OUT/'A Lake at Sunset.pl.srt').write_text('1\n00:00:00,100 --> 00:00:05,900\nZachód słońca nad jeziorem.\n\n2\n00:00:06,000 --> 00:00:11,900\nNa wodzie wciąż widać ślady światła.\n',encoding='utf-8-sig')
(OUT/'A Lake at Sunset.srt').write_text('1\n00:00:00,100 --> 00:00:05,900\nSunset over the lake.\n\n2\n00:00:06,000 --> 00:00:11,900\nTraces of light remain on the water.\n',encoding='utf-8-sig')
stress = ROOT / 'build/stress'
stress.mkdir(exist_ok=True, parents=True)
chapters = stress / 'chapters.txt'
chapters.write_text(
    ';FFMETADATA1\ntitle=Za horyzontem\n' +
    ''.join(f'[CHAPTER]\nTIMEBASE=1/1000\nSTART={i*4000}\nEND={(i+1)*4000}\ntitle={title}\n'
            for i, title in enumerate(('Na brzegu', 'W górach', 'Zachód słońca'))),
    encoding='utf-8')

def extra(filename, *args, refresh=False):
    dest = stress / filename
    if not refresh and dest.exists() and dest.stat().st_size > 10000:
        return
    print(filename, flush=True)
    subprocess.run([FF, '-hide_banner', '-loglevel', 'error', '-nostdin', '-y',
                    '-i', str(OUT/'A Lake at Sunset.mp4'), *map(str, args), str(dest)], check=True)

extra('Rozdziały filmu.mkv', '-i', OUT/'A Lake at Sunset.pl.srt', '-i', OUT/'A Lake at Sunset.srt',
      '-f', 'ffmetadata', '-i', chapters, '-map', '0:v:0', '-map', '0:a:0', '-map', '0:a:0',
      '-map', '1:s', '-map', '2:s', '-map_metadata', '3', '-map_chapters', '3',
      '-metadata:s:a:0', 'language=pol', '-metadata:s:a:1', 'language=eng',
      '-metadata:s:s:0', 'language=pol', '-metadata:s:s:1', 'language=eng',
      '-c', 'copy', '-c:s', 'srt')
extra('Próba audio.wav', '-vn', '-c:a', 'pcm_s16le')
if '--stress' in sys.argv:
    # Rebuild both comparison inputs so stale clips cannot change the workload.
    for name, height, rate, quality in [('1080p60 H264.mp4', 1080, 60, 19), ('4K H264.mp4', 2160, 24, 18)]:
        extra(name, '-t', '7', '-vf', f'scale=-2:{height},fps={rate}', '-c:v', 'libx264',
              '-preset', 'veryfast', '-crf', quality, '-c:a', 'copy', refresh=True)
print('OK')
