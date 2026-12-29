// The window with the recordings. Rust holds the truth: `recordings` tells what runs and which texts there are.
const { core, event } = window.__TAURI__;
const $ = id => document.getElementById(id);
const make = (tag, set = {}, ...inside) => {
  const e = Object.assign(document.createElement(tag), set);
  e.append(...inside);
  return e;
};
const two = n => String(n).padStart(2, "0");
const clock = s => {
  const [h, m] = [Math.floor(s / 3600), Math.floor(s / 60) % 60];
  return h ? `${h}:${two(m)}:${two(Math.floor(s % 60))}` : `${m}:${two(Math.floor(s % 60))}`;
};

let now, open = null, running = null; // `open` and `running` are names of files
let shown = { file: null, lines: 0 };

async function look() {
  now = await core.invoke("recordings");
  const file = now.now?.file || null;
  if (file && file !== running) open = file; // a new recording comes to the front
  running = file;
  if (!now.all.some(w => w.file === open)) open = now.all[0]?.file ?? null;
  head();
  list();
  await text();
}

function head() {
  const { now: runs } = now;
  $("begin").hidden = !!runs;
  $("running").hidden = !runs;
  $("asks").hidden = now.mac !== "unasked";
  const what = now.microphone !== "given" ? "microphone" : now.mac === "refused" ? "mac" : null;
  $("remark").textContent = (runs ? what === "mac" ? null : runs.trouble : now.remark) ?? "";
  $("finish").disabled = !!runs?.ending;
  $("finish").textContent = runs?.ending ? "Writing down the rest…" : "Finish";
  if (!runs) $("time").textContent = "0:00";
  const names = runs?.kind === "meeting" ? ["Me", "Others"] : ["Microphone"];
  if ($("levels").childElementCount !== names.length || $("levels").textContent !== names.join("")) {
    $("levels").replaceChildren(...names.map(name => make("label", { textContent: name }, make("meter", { max: 1, value: 0 }))));
  }
  $("right").hidden = !what;
  if (!what) return;
  $("right").firstElementChild.textContent = what === "mac"
    ? "Talkthread may not hear this Mac, so the words of the others would be missing. Turn it on under System Audio Recording."
    : "Talkthread needs the microphone.";
  const button = $("right").lastElementChild;
  button.textContent = what === "microphone" && now.microphone === "unasked" ? "Allow the microphone" : "Open System Settings";
  button.onclick = () => core.invoke("allow", { what });
}

function list() {
  $("all").replaceChildren(...now.all.map(({ file, title, length }) => {
    const [kind, day, time] = title.split(/ on | at /);
    const about = file === running ? "Now" : length ?? "cut short";
    const button = make("button", { className: file === running ? "now" : "", onclick: () => { open = file; list(); text(); } },
      make("b", { textContent: kind }), make("span", { textContent: `${day}, ${time}` }), make("br"), make("span", { textContent: about }));
    button.setAttribute("aria-current", file === open);
    return button;
  }));
}

async function text() {
  const about = now.all.find(w => w.file === open);
  $("title").textContent = about?.title ?? "";
  $("acts").hidden = !about;
  document.querySelector("[data-act=trash]").hidden = open === running;
  const place = $("text");
  if (!about) {
    place.replaceChildren(make("p", { className: "none", textContent: "No recordings yet. Everything that you record is written down here and stays on this Mac. The sound is not kept." }));
    shown = { file: null, lines: 0 };
    return;
  }
  const file = open;
  const lines = file === running ? now.now.lines : (await core.invoke("read_recording", { file })).lines;
  if (file !== open) return; // another one was chosen meanwhile
  const below = place.scrollHeight - place.scrollTop - place.clientHeight < 40;
  // While it runs, lines are only added. What the user has marked or reads further up then stays as it is.
  const goes = file === running && shown.file === file && shown.lines && lines.length >= shown.lines;
  const said = lines.slice(goes ? shown.lines : 0).map(({ at, who, text }) =>
    make("div", { className: "said" }, make("time", { textContent: clock(at) }),
      make("div", {}, ...(who ? [make("b", { className: who, textContent: who })] : []), text)));
  if (goes) place.append(...said);
  else place.replaceChildren(...said);
  if (!lines.length) place.replaceChildren(make("p", { className: "none", textContent: file === running ? "The first words appear after about ten seconds." : "There are no words in it." }));
  shown = { file, lines: lines.length };
  if (file === running && (below || !goes)) place.scrollTop = place.scrollHeight;
  else if (!goes) place.scrollTop = 0;
}

document.querySelectorAll("#begin button").forEach(b => b.onclick = () => core.invoke("record", { kind: b.dataset.kind }));
$("finish").onclick = () => core.invoke("record", { kind: null });
document.querySelectorAll("[data-act]").forEach(b => b.onclick = async () => {
  try {
    await core.invoke("use_recording", { file: open, act: b.dataset.act });
    if (b.dataset.act !== "copy") return;
    b.textContent = "Copied";
    setTimeout(() => b.textContent = "Copy", 1500);
  } catch (problem) {
    $("remark").textContent = problem;
  }
});
event.listen("changed", look);
event.listen("moment", ({ payload: { seconds, levels } }) => {
  $("time").textContent = clock(seconds);
  document.querySelectorAll("meter").forEach((meter, i) => meter.value = levels[i] ?? 0);
});
addEventListener("focus", look);
look();
