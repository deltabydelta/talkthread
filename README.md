# Talkthread

Press a shortcut, speak, and your words appear at the cursor in any program on your Mac. Talkthread can also write down a whole
meeting. It runs on your Mac alone: no account, no subscription, and your voice stays with you.

[![A short film of Talkthread: spoken words appear in an email, and a call becomes a text with times](docs/pictures/film.webp)](docs/pictures/film.mp4)

*The app in this film is real, and it wrote both emails. The mail program is a drawing, the voice comes from a computer, and the
call is invented. Click the film for a sharper version.*

## What it does

Press Control+Shift+Space, speak, and press it again. The text goes to your cursor, in an email, a Word comment, a browser or a
terminal. "Um" and "uh" are left out, and names from your own list are spelled the way you want.

You can add a style in your own words, such as "Write it as a short, polite email". A style may not change the facts. If a
number, a name or a "not" goes missing, Talkthread drops the new version and gives you what you said.

It also records:

- Control+Shift+M records a meeting. It writes down your microphone and the sound of the Mac, with times, marked "Me" and
  "Others". Teams, Zoom and calls in a browser all work, because it listens to the sound of the Mac itself.
- Control+Shift+R records a talk in one room. It uses only the microphone.

Press the same keys again to finish. You can also start and finish a recording from the menu, and change all keys in the
settings.

![The window for recordings](docs/pictures/recordings.png)

## How it works

```mermaid
flowchart TB
  key["You press the keys and speak"] --> ears["Whisper writes it down"]
  ears --> choice{"A style?"}
  choice -- "As spoken" --> place["The text appears<br>at your cursor"]
  choice -- "Email or your own" --> rewrite["Qwen rewrites it"]
  rewrite --> guard["Are the facts still there?"]
  guard -- "yes: the new text<br>no: your own words" --> place
```

Whisper and Qwen are open models, and both run on your Mac. Fixed rules remove "um" and "uh" and correct your names. All
settings fit on one page:

<img src="docs/pictures/settings.png" width="520" alt="The settings: shortcuts, microphone, language, styles and my words">

## Install

You need a Mac with Apple silicon (M1 or newer) and macOS 14.2 or newer. With Homebrew:

```bash
brew install --cask deltabydelta/tap/talkthread
```

Without Homebrew, download
[Talkthread.dmg](https://github.com/deltabydelta/talkthread/releases/latest/download/Talkthread.dmg), open it, and drag
Talkthread to Applications.

### The first start

Talkthread has no paid Apple signature, so macOS blocks it once and says that it could not check the app.

1. Open Talkthread and close the message with "Done".
2. Open System Settings, then Privacy & Security, and scroll down to Security.
3. Click "Open Anyway" and confirm. The button stays for about an hour after the first try.

Talkthread then asks for the microphone and for permission to insert text, which macOS calls Accessibility. At your first meeting,
macOS also asks whether Talkthread may hear the Mac.

Styles need a second model of 1.3 GB. You can download it with a button in the settings. Dictation works without it.

## Privacy

- Your speech becomes text on your Mac. Talkthread downloads one thing from the internet, the model for the styles.
- Sound is never saved to the disk. The texts of recordings are plain files in the folder `Talkthread recordings`.
- A recording starts only when you start it, and a red sign stays on the screen until it ends.
- Tell people before you record them. In many places everyone has to agree.

## How good it is

Talkthread is new. It was tested mostly with computer voices, and little with real people, rooms and calls.

- Ten seconds of speech become text in about one second on an M3 Max.
- In a simulated call of ten minutes without headphones, it caught all 160 sentences and marked every one correctly as "Me" or
  "Others". 19 of them had a small mistake.
- If two people speak at once and the call plays through a loudspeaker, about one in five of your words is wrong. Headphones
  prevent this.
- It cannot tell the speakers in one room apart, and it does not summarize meetings.
- The model for the styles is small. In 80 test sentences it lost one word that mattered: "the share of the left field" became
  "the share". Four more came back as spoken because a fact was missing. Read a styled text before you send it.
- It knows many languages, but only English was tested.

Found a problem? Open an [issue](https://github.com/deltabydelta/talkthread/issues), but leave private texts out of it.

## Build it yourself

You need Rust, Apple's command line tools and CMake.

```bash
tools/fetch_models.sh       # the open models, once, 1.9 GB
tools/check.sh              # every check; the pages are tried in Google Chrome, with Node
tools/release_mac.sh        # the app and the disk image in target/
node tools/film.mjs         # the pictures and the film on this page
```

Talkthread is written in Rust with [Tauri](https://tauri.app). The reasons behind its design are in `docs/`.

## Thanks

[Whisper](https://github.com/openai/whisper) by OpenAI and [whisper.cpp](https://github.com/ggml-org/whisper.cpp) turn speech
into text, and [Silero VAD](https://github.com/snakers4/silero-vad) finds the pauses. [Qwen](https://github.com/QwenLM) and
[llama.cpp](https://github.com/ggml-org/llama.cpp) run the styles. [Handy](https://github.com/cjpais/Handy) showed how to put text
at the cursor. All licences are in `THIRD_PARTY.txt`.

I also make [Paperthread](https://github.com/deltabydelta/paperthread), an app for reading papers.

## Licence

[MIT](LICENSE)
