"""A pretended call without headphones: does the text of "Me" hold my words only? No sound is played.

Usage: python tools/call_test.py [folder to keep the sounds]
Two computer voices talk. The microphone hears my voice, and out of the speaker the other one: through a room, distorted, late,
and by another clock. The app's own code takes the echo out, and the program "ears" writes down what is left.
It ends with an error if words of the other side come back, or if words of mine get lost while the other side is quiet.
The room and the voices are computed. A real room is harder.
"""
import json
import subprocess
import sys
import tempfile
import wave
from collections import Counter
from pathlib import Path

import numpy as np
from scipy.signal import butter, fftconvolve, sosfilt

HOME = Path(__file__).resolve().parent.parent
RATE = 16000
OTHERS, ME = "Samantha", "Daniel"
CALL = [  # who, seconds after the end of the last sentence, what
    (OTHERS, 0.5, "Good morning. Thank you for joining. I want to begin with the results of the garden survey."),
    (ME, 0.4, "Good morning. Yes, I have the numbers in front of me."),
    (OTHERS, 0.4, "We measured nine gardens, and the mean height of the hedges was forty two centimeters."),
    (ME, 0.2, "Sorry, one question. Was that before or after the rain?"),
    (OTHERS, 0.4, "Before the rain. After it the hedges were higher in two of them."),
    (ME, 0.4, "Then we should report both values in the paper."),
    (OTHERS, 0.4, "I agree. Can you send me the table by Friday? I will write the first part of the discussion."),
    (ME, 0.2, "Friday is fine. I will also add the picture with the two fences."),
    (OTHERS, 0.4, "Very good. Then we talk again next Tuesday at ten."),
    (ME, 0.4, "Perfect. Goodbye."),
]
# name, how loud the speaker is in the microphone, how late, my voice this much earlier so that both speak at once, words that may get lost
SCENES = [("headphones", 0.0, 0.0, 0, 0.05), ("soft speaker", 0.2, 0.09, 0, 0.05), ("loud speaker", 0.8, 0.09, 0, 0.1),
          ("very late", 0.5, 0.35, 0, 0.1), ("both at once, soft", 0.2, 0.09, 3.5, 0.15), ("both at once, loud", 0.8, 0.09, 3.5, 0.3)]


def spoken(voice, text, folder):
    file = folder / "said.wav"
    subprocess.run(["say", "-v", voice, "-o", str(file), "--data-format=LEI16@16000", text], check=True)
    return load(file)


def load(file):
    with wave.open(str(file)) as sound:
        return np.frombuffer(sound.readframes(sound.getnframes()), "<i2") / 32768


def save(file, sound):
    with wave.open(str(file), "wb") as out:
        out.setparams((1, 2, RATE, 0, "NONE", ""))
        out.writeframes((np.clip(sound, -1, 1) * 32767).astype("<i2").tobytes())


def room(seconds, chance):
    """The way of a sound through a room: the direct one, and a tail that dies away."""
    time = np.arange(int(seconds * RATE)) / RATE
    way = chance.standard_normal(len(time)) * np.exp(-6.9 * time / seconds) * 0.05
    way[:30], way[30] = 0, 1
    return way


def words(text):
    return Counter("".join(c for c in text.lower() if c.isalnum() or c == " ").split())


def main():
    subprocess.run(["cargo", "build", "--quiet", "--release", "-p", "ears"], cwd=HOME, check=True)
    subprocess.run(["cargo", "build", "--quiet", "--release", "-p", "talk-core", "--example", "without_echo"], cwd=HOME, check=True)
    models = HOME / "third_party/whisper"
    ears = subprocess.Popen([HOME / "target/release/ears", models / "whisper.bin", models / "silence.bin"],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    ears.stdout.readline()

    def hear(sound):
        question = {"samples": len(sound), "language": "en", "words": [], "parts": True}
        ears.stdin.write(json.dumps(question).encode() + b"\n" + sound.astype("<f4").tobytes())
        ears.stdin.flush()
        return json.loads(ears.stdout.readline()).get("parts", [])

    bad = []
    with tempfile.TemporaryDirectory() as temporary:
        folder = Path(sys.argv[1] if len(sys.argv) > 1 else temporary)
        folder.mkdir(parents=True, exist_ok=True)
        sides, end = {ME: np.zeros(RATE * 60), OTHERS: np.zeros(RATE * 60)}, 0
        for who, after, text in CALL:
            sound, at = spoken(who, text, folder), end + int(after * RATE)
            sides[who][at:at + len(sound)] += sound
            end = at + len(sound)
        me, others = (sides[who][:end + RATE] for who in (ME, OTHERS))
        save(folder / "mac.wav", others)
        chance = np.random.default_rng(1)
        speaker = sosfilt(butter(2, [200, 7000], "bandpass", fs=RATE, output="sos"), np.tanh(1.5 * others) / 1.5)
        speaker, near = (fftconvolve(sound, room(0.35, chance))[:len(me)] for sound in (speaker, me))
        mine = words(" ".join(text for who, _, text in CALL if who == ME))
        for name, loud, late, earlier, may_lose in SCENES:
            echo = np.concatenate([np.zeros(int(late * RATE)), speaker])[:len(me)]
            echo = np.interp(np.arange(len(me)) * (1 + 60e-6), np.arange(len(me)), echo)  # the two clocks run apart
            voice = np.concatenate([near[int(earlier * RATE):], np.zeros(int(earlier * RATE))])
            file, clean = (folder / f"{name.replace(', ', ' ').replace(' ', '_')}{end}.wav" for end in ("", "_clean"))
            save(file, voice + loud * echo + 0.0008 * chance.standard_normal(len(me)))
            cuts = subprocess.run([HOME / "target/release/examples/without_echo", file, folder / "mac.wav", clean],
                                  check=True, capture_output=True, text=True).stdout.split()
            pieces = np.split(load(clean), [int(cut) for cut in cuts[:-1]])
            parts = [part for piece in pieces for part in hear(piece)]
            heard = words(" ".join(part["text"] for part in parts))
            lost, extra = (sum((a - b).values()) / sum(mine.values()) for a, b in ((mine, heard), (heard, mine)))
            good = lost <= may_lose and extra <= may_lose
            bad += [] if good else [name]
            print(f"{'ok  ' if good else 'FAIL'} {name}: {lost:.0%} of my words lost or changed, {extra:.0%} others")
            if not good:
                print(*(f"       {part['from']:5.1f} {part['text']}" for part in parts), sep="\n")
    ears.stdin.close()
    sys.exit(f"These scenes went wrong: {', '.join(bad)}" if bad else 0)


if __name__ == "__main__":
    main()
