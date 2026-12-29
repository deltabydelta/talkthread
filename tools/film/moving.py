"""Makes a moving picture from a film, because a page on GitHub plays no film by itself. Usage: moving.py film.mp4 film.webp"""
import subprocess
import sys
from pathlib import Path

from PIL import Image

WIDE, RATE = 960, 12
film, out = sys.argv[1:]
size = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "stream=width,height", "-of", "csv=p=0", film],
                      check=True, capture_output=True, text=True).stdout.strip().split(",")
high = round(WIDE * int(size[1]) / int(size[0]) / 2) * 2
raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", film, "-vf", f"fps={RATE},scale={WIDE}:{high}:flags=lanczos", "-f", "rawvideo",
                      "-pix_fmt", "rgb24", "-"], check=True, capture_output=True).stdout
one = WIDE * high * 3
frames, times = [], []
for at in range(0, len(raw), one):
    if frames and raw[at:at + one] == raw[at - one:at]:
        times[-1] += 1000 / RATE  # nothing moved
    else:
        frames.append(Image.frombytes("RGB", (WIDE, high), raw[at:at + one]))
        times.append(1000 / RATE)
frames[0].save(out, save_all=True, append_images=frames[1:], duration=[round(t) for t in times], loop=0, quality=78, method=4)
print(f"{len(frames)} pictures, {Path(out).stat().st_size / 1e6:.1f} MB; the film has {Path(film).stat().st_size / 1e6:.1f} MB")
