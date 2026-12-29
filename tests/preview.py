"""Encode the walkthrough from the native renderer. No system recording."""
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'build/python'))
ffmpeg = os.environ.get('FFMPEG_EXE')
if not ffmpeg:
    from imageio_ffmpeg import get_ffmpeg_exe
    ffmpeg = get_ffmpeg_exe()
out = ROOT / 'build/preview'
out.mkdir(parents=True, exist_ok=True)
temporary = out / 'render.mp4'
with subprocess.Popen([ROOT/'build/test-showcase.exe', ROOT/'build/samples', out], stdout=subprocess.PIPE) as render:
    try:
        job = subprocess.run([
            ffmpeg, '-hide_banner', '-loglevel', 'error', '-nostdin', '-y',
            '-f', 'rawvideo', '-pix_fmt', 'bgra', '-s', '1280x720', '-r', '60', '-i', 'pipe:0',
            '-an', '-c:v', 'libx264', '-preset', 'fast', '-crf', '16', '-pix_fmt', 'yuv420p',
            '-movflags', '+faststart', str(temporary)
        ], stdin=render.stdout)
    finally:
        render.stdout.close()
    if render.wait() or job.returncode:
        raise SystemExit('Failed to render demonstration')
subprocess.run([ffmpeg, '-v', 'error', '-xerror', '-i', str(temporary), '-f', 'null', '-'], check=True)
result = temporary.replace(out / 'BettererPlayer.mp4')
print(result)
