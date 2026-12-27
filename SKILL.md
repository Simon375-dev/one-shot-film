---
name: one-shot-film
description: Make a short AI film as ONE unbroken camera move by rehearsing it in code first. From an idea it writes the shot plan with real sizes and one camera path, builds the shot as a small 3D film in Rust (the world, the physics, the camera), turns that into a line drawing the video model can follow, makes a few photos for the look, a cheap draft of the whole film, then the final piece by piece with Seedance 2.6, each piece starting on the exact frame where the last one ends, and upscales once at the end. It puts the person in the film from a real clip and keeps the full bill. Use when asked for a one-take or one-shot AI film, a long unbroken camera move, exact camera control in AI video, or a film, ad or product shot built from code first. Works with Claude and the Higgsfield connector.
---

# One-shot film

You direct one unbroken shot. Changing your mind costs credits in an AI video model and nothing in code, so the whole film is settled in code first.
The video model never decides where the camera goes. It only paints.

**The order never changes:** plan → film in code → line drawing → photos of the look → cheap draft → final in pieces → upscale → bill.
Never spend a credit before the person has watched the code film and said yes. Say what each step costs before you press it.

`$SKILL` is this skill's folder. You need `ffmpeg`, `python3`, Rust (`cargo`), and a connector that makes pictures and video. We used the
Higgsfield connector in Claude: customize, connectors, add, search for Higgsfield, connect, sign in.

## 0. Start
- One folder for the film. Copy `templates/RECEIPT.md` into it and log **every** paid job there the moment you press it, failed ones too.
- Ask at most three things: what happens, how long (15 to 30 seconds), and whether the person wants to be in it.
- Read `examples/last-crossing/engine/SHOT.md` once. That's a finished plan.
- Make one page the person can open (an artifact in Claude) and put every picture and clip on it as it arrives. They judge there, not in a folder.

## 1. The plan (`SHOT.md`)
Copy `templates/SHOT.md` and fill it in.
- **Real sizes, in metres.** The bridge is 360 m wide and 95 m high, the train is 106 m long. Without sizes, a bridge comes out like a toy.
- **One clock.** What starts when, and how fast things move. "The train does 18 m/s. The bridge starts to go at 1.2 seconds and gains on it the whole way."
- **One camera path.** A table: from, to, where the camera is, what we see. No cuts, no jumps. Something has to grip on the first frame.
- Show it, get a yes. This is the cheapest moment there is.

## 2. The film in code (`out/guide.mp4`)
Fill in `templates/BUILD-PROMPT.txt`. Claude Opus 5.6 wrote ours in Rust.
- Simple shapes, right sizes, real movement. Let physics do what falls, breaks and swings; that's what makes the finished film feel heavy.
- The light, the snow, the smoke, the sparks have to be in it and moving. What isn't there, the model invents.
- 24 pictures a second. Render **a multiple of 24 frames, plus one**: 721 for 30 seconds.
- `python3 $SKILL/tools/film.py sheet out/guide.mp4 sheet.jpg`, look at it yourself, fix the worst thing, render again. We did several passes, then two rounds of
  notes from the person. It all cost zero credits.

## 3. The line drawing (`lines.mp4`)
`python3 $SKILL/tools/film.py lines out/guide.mp4 lines.mp4`
- **This is the step we paid to learn.** Give the model the coloured code film and it copies the computer game look too. Give it white lines on black
  and it takes only the camera, the positions and the timing. The look then comes from your photos.

## 4. The photos (`stills/`)
Take five to eight frames out of the code film, spread over the whole length. Turn each into a photo with `templates/STILL-PROMPT.txt`.
- One first. Redo it until the person loves it, then give it as the second picture for all the others so they match.
- Check every one for things that shouldn't be there. A mistake in a picture comes back in the film.

## 5. The person in it
- Start from a **real clip** of them: three seconds, face to camera, not talking. A drawn face looks like their cousin.
- Say where the camera stands. "In the cab" gave us a man seen from outside through the window. "The camera is inside the cab with him" fixed it.
- Only their own face, or with a written yes.

## 6. The draft (Happy Wan, 480p)
One run of the whole film: the line drawing as the video, the photos in film order, `templates/DRAFT-PROMPT.txt`. One credit a second when we made ours.
- Look for what broke, not for what's pretty. Write down the second and what's wrong.
- **Fix only that part.** Cut those six seconds out, and ask for one change with `templates/FIX-PROMPT.txt`. "Make it better" does nothing. "At 14 seconds, the
  window is on the wrong side" works.

## 7. The final, piece by piece (Seedance 2.6, 720p)
- `python3 $SKILL/tools/film.py split draft.mp4 pieces/` cuts it in 6 second pieces of **145 frames**, where the last frame of one is the first frame of the next.
  145, because Seedance gives back a multiple of 8, plus 1. We sent 144 once, got 137, and that piece couldn't be joined anymore.
- Do **the hardest piece first**, and look at it before you pay for the rest.
- Mode: video edit, the piece as the video, **one** photo for the materials with `templates/PIECE-PROMPT.txt`. That photo must not match a moment in the piece, or the model
  freezes on it.
- `python3 $SKILL/tools/film.py check pieces/piece1.mp4 result1.mp4` finds a wrong length, a freeze or a hidden cut. Then look with your own eyes, frame by frame at the worst
  second.
- Read your exclusions twice. "No people" also emptied our train windows.
- Seedance copies what's underneath. Drawn outlines or blur in the draft come back in the final, whatever the prompt says. Clean the draft, not the prompt.
- `python3 $SKILL/tools/film.py join film.mp4 result0.mp4 result1.mp4 …`, then watch every join.

## 8. Upscale once
Only the finished, joined film, once. Compare the person's face before and after at full size. If the upscaler changed the face, keep the old frames there.

## 9. Hand over
The film, the code film, the plan, the photos, every prompt numbered in order, and the receipt with the total. Say what failed too.

## When not to use this
One nice clip: write a normal prompt, done in five minutes. This pays off when you see an exact shot in your head: the camera, the timing or the sizes have to be right.
