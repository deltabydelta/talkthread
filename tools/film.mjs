// Makes the pictures and the short film for the page on GitHub, into docs/pictures. Needs Google Chrome, ffmpeg and Python with Pillow.
// Usage: node tools/film.mjs [seconds, to stop early]
//
// The strip and the window with the recordings are the real pages of the app. The mail program is drawn. The two texts in it are what
// Whisper and the style "Email" made of these sentences, spoken by a computer voice, on 2026-12-29; voice.json is the loudness of
// that voice. The call is invented. Everything runs slower than it will be shown, so that no picture is missed.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { start } from "./chrome.mjs";
import { pretended } from "./pretended.mjs";

const SLOW = 4, RATE = 25;
const out = new URL("../docs/pictures/", import.meta.url).pathname;
const voice = JSON.parse(readFileSync(new URL("film/voice.json", import.meta.url)));
mkdirSync(out, { recursive: true });

const CALL = [
  ["Others", "Good morning. Can everybody hear me?"], ["Me", "Yes, very well. Shall we begin with the poster?"],
  ["Others", "Please. The text has 300 words now, and the printer needs it by Friday."],
  ["Me", "Then I will cut the second part and send it to you on Wednesday."],
  ["Others", "Perfect. And who books the room for the talk?"], ["Me", "I will do that today."]];
const AT = [2, 6, 11, 18, 24, 29];
const example = `
  Object.assign(state, { model: true, microphone: "given", insert: true, version: "0.2.0" });
  state.settings.my_words = ["Talkthread", "Siobhan", "OpenStreetMap"];
  Object.assign(desk, { mac: "given", all: [{ file: "a", title: "Meeting on 2027-01-12 at 09:00", length: "42:10", lines: [] }, { file: "b", title: "Talk on 2027-01-11 at 15:30", length: "18:25", lines: [] }] });
  window.said = ${JSON.stringify(CALL.map(([who, text], i) => ({ at: AT[i], who, text })))};
  { const real = performance.now.bind(performance); if (location.search !== "?still") performance.now = () => real() / ${SLOW}; }`;

const { open, close, problems } = await start(pretended + example, ["web", "tools/film"]);
const work = mkdtempSync(join(tmpdir(), "talkthread-film-"));
try {
  // The pictures
  for (const [page, width, height] of [["settings", 640, 900], ["recordings", 860, 560]]) {
    const still = await open(`${page}.html?still`, width, height);
    await still.pause(300);
    writeFileSync(join(out, `${page}.png`), await still.picture());
  }

  // The film
  const stage = await open("stage.html", 960, 600);
  await stage.send("Animation.enable");
  await stage.send("Animation.setPlaybackRate", { playbackRate: 1 / SLOW });
  const begin = Date.now(), shots = [], longest = Number(process.argv[2] ?? Infinity);
  let runs = true;
  const camera = (async () => {
    while (runs && (Date.now() - begin) / 1000 / SLOW < longest) {
      const at = (Date.now() - begin) / 1000 / SLOW;
      const file = join(work, `${String(shots.length).padStart(5, "0")}.png`);
      writeFileSync(file, await stage.picture());
      shots.push({ at, file });
    }
  })();
  const wait = seconds => stage.pause(seconds * 1000 * SLOW);
  const strip = code => stage.run(`const w = document.querySelector("#strip").contentWindow; ${code}`);
  const book = code => stage.run(`const w = document.querySelector("#book iframe").contentWindow; ${code}`);
  const line = html => stage.run(`$("line").innerHTML = ${JSON.stringify(html)}`);
  const press = async () => {
    await stage.run(`$("foot").classList.add("down")`);
    await wait(0.3);
    await stage.run(`$("foot").classList.remove("down")`);
  };
  /** Somebody speaks: the words come one after the other, and the bars follow the voice. */
  const speak = async (sound, style, words) => {
    await press();
    await strip(`w.tell("face", { face: "listen", style: ${JSON.stringify(style)} })`);
    await line("");
    await wait(0.2);
    const parts = words.split(" "), from = Date.now(), long = sound.length * 0.033;
    let shown = 0;
    for (let i = 0; i < sound.length; i++) {
      await strip(`w.tell("loudness", ${sound[i]})`);
      const due = Math.min(parts.length, Math.ceil((i + 1) / sound.length * parts.length * 1.03));
      if (due > shown) await stage.run(`$("line").insertAdjacentHTML("beforeend", ${JSON.stringify(parts.slice(shown, due).map(p => `<span class="new">${p.replace(/^_(.*)_$/, "<u>$1</u>")} </span>`).join(""))})`);
      shown = due;
      const left = from + (i + 1) * 33 * SLOW - Date.now();
      if (left > 0) await stage.pause(left);
    }
    await wait(0.35);
    await press();
    await strip(`w.tell("face", { face: "write" })`);
    await wait(0.9);
  };
  const insert = async text => {
    await stage.run(`$("body").textContent = ${JSON.stringify(text)}`);
    await strip(`w.tell("face", { face: "rest" })`);
  };

  await line("Press the shortcut and speak.");
  await wait(1.6);
  await speak(voice.anna, "As spoken", "_Um,_ hi Anna, can you, _uh,_ send me the numbers for the budget by Friday?");
  await insert("Hi Anna, can you send me the numbers for the budget by Friday?");
  await wait(0.5);
  await line("Your words are at the cursor. “Um” and “uh” are gone.");
  await wait(2.8);
  await stage.run(`$("body").textContent = ""; $("to").textContent = "Ben"`);
  await line("With a style, it writes the way you want.");
  await wait(1.9);
  await speak(voice.ben, "Email", "Tell Ben that, _uh,_ the meeting is moved to Thursday at three, and that he should bring the second report.");
  await insert("Hi Ben,\n\nI am writing to let you know that the meeting has been moved to Thursday at 3. Please bring the second report.\n\nBest regards,\n");
  await wait(0.5);
  await line("The style is an instruction in your own words.");
  await wait(3);

  await stage.run(`$("keys").hidden = true; $("mail").classList.add("away"); $("book").classList.remove("away")`);
  await line("Record a meeting. Both sides become text, with times.");
  await wait(2);
  await book(`w.desk.now = { kind: "meeting", file: "now", lines: [], ending: false, trouble: null }; w.desk.all.unshift({ file: "now", title: "Meeting on 2027-01-13 at 10:00", length: null, lines: [] }); w.tell("changed")`);
  await strip(`w.tell("recording", true)`);
  for (let i = 0, shown = 0; i < 33 * 4; i++) { // four moments for each second of the call, and the call runs four times as fast
    const now = i / 4, who = CALL[AT.findLastIndex(at => at <= now)]?.[0], loud = 0.55 + 0.35 * Math.sin(i * 1.7) * Math.cos(i * 0.6);
    await book(`w.tell("moment", { seconds: ${now}, levels: [${who === "Me" ? loud : 0.04}, ${who === "Others" ? loud : 0.03}] })`);
    const due = AT.filter(at => at + 3 <= now).length;
    if (due > shown) await book(`w.desk.now.lines = w.said.slice(0, ${due}); w.tell("changed")`);
    shown = due;
    await wait(0.0625);
  }
  await line("No account. No subscription. Your voice stays on your Mac.");
  await wait(3);
  runs = false;
  await camera;
  if (problems.length) throw new Error(problems.join("\n"));

  // The same time for every picture, then the two files: one that shows itself on the page, and one with every detail
  const end = shots.at(-1).at, list = [];
  for (let i = 0, k = 0; i / RATE < end; i++) {
    while (k + 1 < shots.length && shots[k + 1].at <= i / RATE) k++;
    list.push(shots[k].file);
  }
  writeFileSync(join(work, "list"), list.map(f => `file '${f}'\nduration ${1 / RATE}`).join("\n"));
  const tool = (name, ...words) => {
    const done = spawnSync(name, words, { encoding: "utf8" });
    if (done.status) throw new Error(`${name}: ${done.stderr}`);
    return done.stdout;
  };
  tool("ffmpeg", "-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", join(work, "list"), "-r", String(RATE), "-c:v", "libx264", "-crf", "20", "-preset", "slow", "-pix_fmt", "yuv420p", "-movflags", "+faststart", join(out, "film.mp4"));
  console.log(tool("python", new URL("film/moving.py", import.meta.url).pathname, join(out, "film.mp4"), join(out, "film.webp")));
  console.log(`${shots.length} pictures were taken for ${end.toFixed(1)} s, ${(shots.length / end).toFixed(0)} for each second`);
} finally {
  await close();
  rmSync(work, { recursive: true, force: true });
}
process.exit();
