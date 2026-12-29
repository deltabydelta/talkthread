# Talkthread

Press a shortcut, speak, and clean text appears at your cursor, in any program on your Mac. Talkthread can also write down a
whole meeting or talk. It has no account and no subscription, and your voice never leaves your Mac.

[![A short film of Talkthread: spoken words appear in an email, and a call becomes a text with times](docs/pictures/film.webp)](docs/pictures/film.mp4)

*The strip and the window are the real ones, and both emails are what the app wrote. The mail program is drawn, the voice is a
computer voice, and the call is invented. Click for the sharper film.*

## What it does

- **Dictation anywhere.** Press Control+Shift+Space, speak, and press it again. The text appears where your cursor is: in an
  email, a Word comment, a browser or a terminal.
- **Clean text.** "Um" and "uh" are left out. Names and terms from your own list are spelled your way.
- **Styles in your own words.** For example "Write it as a short, polite email". A style may not change a fact: if a number, a
  name or a "not" gets lost, you get your own words back.
- **Record a meeting.** Your microphone and the sound of the Mac become a text with times, marked "Me" and "Others". It works with
  Teams, Zoom or a browser, because it listens to the Mac and not to one program.
- **Record a talk.** Only the microphone, for people in one room.

![The window for recordings](docs/pictures/recordings.png)

## How it works

```mermaid
flowchart TB
  key["You press the keys<br>and speak"] --> ears["Whisper writes down<br>your words"]
  ears --> rules["Fixed rules: no um or uh,<br>your names spelled your way"]
  rules --> choice{"A style?"}
  choice -- "As spoken" --> place["The text appears<br>at your cursor"]
  choice -- "Email, Clean<br>or your own" --> rewrite["Qwen rewrites it"]
  rewrite --> guard["Is every number, name<br>and not still there?"]
  guard -- "yes: the new text<br>no: your own words" --> place
```

Both models run on your Mac. There is one page of settings:

<img src="docs/pictures/settings.png" width="520" alt="The settings: shortcut, microphone, language, styles and my words">

## Install

You need a Mac with Apple silicon (M1 or newer) and macOS 14.2 or newer.

**With Homebrew**

```bash
brew install --cask kiwixiao/tap/talkthread
```

**Or as a download.** Get [Talkthread.dmg](https://github.com/kiwixiao/talkthread/releases/latest/download/Talkthread.dmg), open it, and drag Talkthread
to Applications.

**The first start.** Talkthread has no paid Apple signature, so macOS stops it once and says that it could not check the app:

1. Open Talkthread. Close the message with "Done".
2. Open System Settings, then Privacy & Security, and scroll down to Security.
3. Click "Open Anyway" and confirm. The button is there for about an hour after the first try.

After that Talkthread asks for the microphone, and for the permission to insert text (macOS calls it Accessibility). At the first
meeting macOS asks whether Talkthread may hear the Mac.

The styles need a second model of 1.3 GB. A button in the settings fetches it when you want it. Dictation works without it.

## What stays private

- Speech becomes text on your Mac. The only thing that Talkthread gets from the internet is the model for the styles.
- Sound is never written to the disk. The texts of recordings lie as plain files in the folder `Talkthread recordings`.
- A recording starts only when you start it, and a red sign shows until it ends.
- **Tell the others before you record.** In many places everybody has to agree.

## How good it is

Talkthread is new. It was tested with computer voices, and little with real people, rooms and calls.

- A sentence of ten seconds becomes text in about one second (measured on an M3 Max).
- In a pretended call of ten minutes without headphones, all 160 sentences were there and on the right side. 19 had a small slip.
- When two people speak at once over a loud speaker, about one word in five of yours is wrong. Headphones avoid that.
- Speakers in one room are not told apart, and there is no summary of a meeting.
- The model for the styles is small. In 80 test sentences it lost one word that mattered ("the share of the left field" became
  "the share"), and four came back as spoken because a fact was missing. Read a styled text before you send it.
- It knows many languages, but only English was tested.

Please tell about problems under [Issues](https://github.com/kiwixiao/talkthread/issues). Do not put private texts there.

## Build it

You need Rust, Apple's command line tools and CMake.

```bash
tools/fetch_models.sh       # the open models, once, 1.9 GB
tools/check.sh              # every check; the pages are tried in Google Chrome, with Node
tools/release_mac.sh        # the app and the disk image in target/
node tools/film.mjs         # the pictures and the film on this page
```

`docs/` says what was decided and why. The program is written in Rust with [Tauri](https://tauri.app).

## Thanks

Talkthread stands on the work of others: [Whisper](https://github.com/openai/whisper) by OpenAI and
[whisper.cpp](https://github.com/ggml-org/whisper.cpp) write down the speech, [Silero VAD](https://github.com/snakers4/silero-vad)
finds the pauses, [Qwen](https://github.com/QwenLM) and [llama.cpp](https://github.com/ggml-org/llama.cpp) run the styles, and
[Handy](https://github.com/cjpais/Handy) showed how to put text at the cursor. `THIRD_PARTY.txt` holds all licences.

Its sister is [Paperthread](https://github.com/kiwixiao/paperthread), for reading papers.

## Licence

[MIT](LICENSE)
