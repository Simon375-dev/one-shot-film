#!/usr/bin/env python3
"""film.py: the small jobs around a one-shot AI film. Needs only python3 and ffmpeg.
  lines  guide.mp4 lines.mp4                 the code film as a white-on-black line drawing (what the video model gets as its guide)
  split  draft.mp4 pieces/ [--seconds 6]     overlapping pieces: each one starts on the exact frame where the last one ends
  check  piece.mp4 result.mp4                same number of frames? any freeze? any hidden cut?
  join   film.mp4 r0.mp4 r1.mp4 ...          joins the results, leaving out the frame every two pieces share
  sheet  film.mp4 sheet.jpg                  one frame per second on one picture
  compare guide.mp4 film.mp4 out.mp4         left half the code film, right half the finished film, same frame
  cost   --seconds 30                        what each route costs, before you press anything (prices of 24 December 2026)
"""
import argparse, math, os, re, subprocess as sp, sys

def ff(*a): sp.run(["ffmpeg", "-nostdin", "-v", "error", "-y", *map(str, a)], check=True)
def frames(f): return int(sp.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-count_packets", "-show_entries", "stream=nb_read_packets", "-of", "csv=p=0", f], capture_output=True, text=True, check=True).stdout.strip().strip(","))
def rate(f):
    a, b = sp.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=r_frame_rate", "-of", "csv=p=0", f], capture_output=True, text=True, check=True).stdout.strip().strip(",").split("/"); return int(a) / int(b)
def small(f, w=64, h=36): d = sp.run(["ffmpeg", "-nostdin", "-v", "error", "-i", f, "-vf", f"scale={w}:{h}", "-f", "rawvideo", "-pix_fmt", "gray", "-"], capture_output=True, check=True).stdout; return [d[i:i + w * h] for i in range(0, len(d), w * h)]
def change(S): return [sum(abs(x - y) for x, y in zip(a, b)) / len(a) for a, b in zip(S, S[1:])]

p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter); s = p.add_subparsers(dest="cmd", required=True)
q = s.add_parser("lines"); q.add_argument("guide"); q.add_argument("out")
q = s.add_parser("split"); q.add_argument("draft"); q.add_argument("folder"); q.add_argument("--seconds", type=int, default=6)
q = s.add_parser("check"); q.add_argument("piece"); q.add_argument("result")
q = s.add_parser("join"); q.add_argument("out"); q.add_argument("results", nargs="+")
q = s.add_parser("sheet"); q.add_argument("film"); q.add_argument("out")
q = s.add_parser("compare"); q.add_argument("guide"); q.add_argument("film"); q.add_argument("out")
q = s.add_parser("cost"); q.add_argument("--seconds", type=int, default=30)
a = p.parse_args()

if a.cmd == "lines":
    ff("-i", a.guide, "-vf", "hue=s=0,gblur=sigma=1.2,edgedetect=low=0.06:high=0.16,gblur=sigma=0.7", "-c:v", "libx264", "-crf", 16, "-pix_fmt", "yuv420p", "-an", a.out); print("ok", a.out)
elif a.cmd == "split":
    n, r = frames(a.draft), round(rate(a.draft)); step = a.seconds * r; os.makedirs(a.folder, exist_ok=True)
    if step % 8: print("careful: Seedance gives back a multiple of 8 frames plus 1. Pick a length whose frames divide by 8.")
    k = 0
    while k * step < n - 1:
        b = min(n, k * step + step + 1); out = os.path.join(a.folder, f"piece{k}.mp4"); m = b - k * step
        ff("-i", a.draft, "-vf", f"trim=start_frame={k * step}:end_frame={b},setpts=PTS-STARTPTS", "-an", "-c:v", "libx264", "-crf", 10, "-preset", "slow", "-pix_fmt", "yuv420p", out)
        print(f"{out}: {m} frames, film {k * a.seconds} to {(b - 1) / r:g} s" + ("" if (m - 1) % 8 == 0 else "   <- not 8 x something + 1: the model will change its length")); k += 1
elif a.cmd == "check":
    n, m = frames(a.piece), frames(a.result); C, D = change(small(a.piece)), change(small(a.result)); bad = n != m
    print(f"frames: {n} in, {m} back {'ok' if n == m else '<- NOT THE SAME, do not join this one'}")
    Z = [i + 1 for i, (c, d) in enumerate(zip(C, D)) if c > 1.5 and d < .15 * c]; runs = []
    for i in Z:
        if runs and i - runs[-1][1] == 1: runs[-1][1] = i
        else: runs.append([i, i])
    for x, y in runs: print(f"  frozen at frame {x}" + (f" to {y}" if y > x else "") + ": the piece moves, the result doesn't"); bad = True
    med = sorted(D)[len(D) // 2]
    for i in range(2, len(D) - 2):
        near = max(D[i - 2], D[i - 1], D[i + 1], D[i + 2])
        if D[i] > 2.5 * near and D[i] > 3 * med and (i >= len(C) or D[i] > 2 * C[i]): print(f"  a hidden cut at frame {i + 1}?"); bad = True
    print("look at it again before you pay for the next one" if bad else "ok: same length, no freeze, no hidden cut"); sys.exit(bad)
elif a.cmd == "join":
    fl = ";".join(f"[{i}:v]" + ("null" if i == 0 else "trim=start_frame=1,setpts=PTS-STARTPTS") + f"[v{i}]" for i in range(len(a.results))) + ";" + "".join(f"[v{i}]" for i in range(len(a.results))) + f"concat=n={len(a.results)}:v=1:a=0[v]"
    ff(*sum((["-i", r] for r in a.results), []), "-filter_complex", fl, "-map", "[v]", "-c:v", "libx264", "-crf", 13, "-preset", "medium", "-pix_fmt", "yuv420p", "-movflags", "+faststart", a.out)
    want = sum(map(frames, a.results)) - len(a.results) + 1; got = frames(a.out); print(f"{a.out}: {got} frames", "ok" if got == want else f"<- expected {want}"); sys.exit(got != want)
elif a.cmd == "sheet":
    n = math.ceil(frames(a.film) / rate(a.film)); ff("-i", a.film, "-vf", f"fps=1,scale=480:-2,tile=5x{math.ceil(n / 5)}", "-frames:v", 1, "-q:v", 2, a.out); print("ok", a.out)
elif a.cmd == "compare":
    ff("-i", a.guide, "-i", a.film, "-filter_complex", "[0:v]scale=1280:720,crop=638:720:0:0,pad=640:720:0:0:white[l];[1:v]scale=1280:720,crop=640:720:640:0[r];[l][r]hstack=shortest=1", "-an", "-c:v", "libx264", "-crf", 16, "-pix_fmt", "yuv420p", a.out); print("ok", a.out)
elif a.cmd == "cost":
    t = a.seconds; k = math.ceil(t / 6)
    print(f"{t} seconds, Higgsfield credits, prices read on 24 December 2026 (always read the number on the button):")
    print(f"  one picture, GPT Image 2.6, 2K                    2.25"); print(f"  a draft of the whole film, Happy Wan 480p         {t}")
    print(f"  one 6 second piece again, Happy Wan 480p          6"); print(f"  one 6 second piece, Seedance 2.6 720p, on a draft  43"); print(f"  the whole film in {k} pieces, Seedance 2.6 720p       {k * 43}"); print(f"  upscale to 1080p at the end                       about {t * 1.76:.0f}")
