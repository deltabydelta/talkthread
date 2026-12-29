"""Speaks sentences with the voices of the Mac and looks at what the program "ears" writes down. No sound is played.

Usage: python tools/speech_test.py [Talkthread.app], with the packed models of that app instead of those of the project.
It ends with an error if the first sentence comes back wrong or if silence gets words.
A computer voice is easier than a person, so this shows that the program works, how fast it is and what "My words" do.
"""
import json
import struct
import subprocess
import sys
import tempfile
import time
import wave
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
SAID = [
    ("Samantha", "I need the budget numbers for 2027 before Wednesday.", []),
    ("Daniel", "The doctor found a fracture of the left clavicle and recommended physiotherapy.", []),
    ("Samantha", "We use a Windkessel model in OpenFOAM, and I read the paper in Paperthread.", []),
    ("Samantha", "We use a Windkessel model in OpenFOAM, and I read the paper in Paperthread.",
     ["Windkessel", "OpenFOAM", "Paperthread"]),
    ("Samantha", "Yes.", ["Windkessel", "OpenFOAM", "Paperthread"]),
    ("Daniel", "Please comment on part two. The survey does not support the claim, because only nine gardens were "
     "measured, and the hedges were cut two weeks before the visit. I would ask for a second survey.", []),
]


def spoken(voice, text, folder):
    file = Path(folder) / "said.wav"
    subprocess.run(["say", "-v", voice, "-o", str(file), "--data-format=LEI16@16000", text], check=True)
    with wave.open(str(file)) as sound:
        frames = sound.readframes(sound.getnframes())
    return [s / 32768 for (s,) in struct.iter_unpack("<h", frames)]


def main():
    program, models = HOME / "target/release/ears", HOME / "third_party/whisper"
    if len(sys.argv) > 1:
        program, models = (Path(sys.argv[1]) / "Contents" / part for part in ("MacOS/ears", "Resources/whisper"))
    start = time.time()
    ears = subprocess.Popen([program, models / "whisper.bin", models / "silence.bin"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    assert json.loads(ears.stdout.readline())["ready"]
    print(f"ready after {time.time() - start:.2f} s")

    def hear(samples, language, words):
        start = time.time()
        ears.stdin.write(json.dumps({"samples": len(samples), "language": language, "words": words}).encode() + b"\n")
        ears.stdin.write(struct.pack(f"<{len(samples)}f", *samples))
        ears.stdin.flush()
        return json.loads(ears.stdout.readline()), time.time() - start

    heard = []
    with tempfile.TemporaryDirectory() as folder:
        for voice, text, words in SAID:
            samples = spoken(voice, text, folder)
            answer, seconds = hear(samples, "en", words)
            heard.append(answer["text"])
            print(f"{len(samples) / 16000:5.1f} s of speech, {seconds:.2f} s to write, my words {words}\n   said  {text}\n   heard {answer['text']}")
    quiet = [hear([0.0] * 32000, "auto", [])[0]["text"], hear([], "en", [])[0]["text"]]
    good = heard[0] == SAID[0][1] and quiet == ["", ""]
    print("It works" if good else f"FAILED: silence gave {quiet}")
    sys.exit(not good)


if __name__ == "__main__":
    main()
