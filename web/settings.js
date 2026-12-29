// The settings page. Rust holds the truth: the page shows what `look` returns and sends every change back whole.
const { core, event } = window.__TAURI__;
const $ = id => document.getElementById(id);
const make = (tag, set = {}, ...inside) => {
  const { data = {}, ...rest } = set;
  const e = Object.assign(document.createElement(tag), rest);
  Object.assign(e.dataset, data);
  e.append(...inside);
  return e;
};
// The languages that Whisper writes.
const LANGUAGES = "af am ar as az ba be bg bn bo br bs ca cs cy da de el en es et eu fa fi fo fr gl gu ha haw he hi hr ht hu hy id is it ja jw ka kk km kn ko la lb ln lo lt lv mg mi mk ml mn mr ms mt my ne nl nn no oc pa pl ps pt ro ru sa sd si sk sl sn so sq sr su sv sw ta te tg th tk tl tr tt uk ur uz vi yi yo zh yue".split(" ");
const names = new Intl.DisplayNames(["en"], { type: "language" });
const called = code => code === "jw" ? "Javanese" : names.of(code) ?? code;
const KEYS = { Alt: "⌥", CommandOrControl: "⌘", Command: "⌘", Super: "⌘", Control: "⌃", Ctrl: "⌃", Shift: "⇧", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Period: ".", Comma: ",", Slash: "/", Semicolon: ";", Quote: "'", Minus: "-", Equal: "=", Backquote: "`", Backslash: "\\", BracketLeft: "[", BracketRight: "]" };
const readable = key => key.split("+").map(part => KEYS[part] ?? part.replace(/^(Key|Digit)/, "")).join(" ");
const gigabytes = bytes => `${(bytes / 1e9).toFixed(1)} GB`;

let now, open = null, asks;

/** Sends the changed settings. A refusal is shown at `place`. */
async function save(change, place = $("problem")) {
  $("problem").textContent = "";
  const settings = structuredClone(now.settings);
  change(settings);
  let refused = "";
  try {
    await core.invoke("change", { settings });
  } catch (problem) {
    refused = problem;
  }
  await look();
  if (refused) place.textContent = refused;
}

async function look() {
  now = await core.invoke("look");
  const { settings } = now;
  $("hear").hidden = now.microphone === "given";
  $("insert").hidden = now.insert;
  $("rights").hidden = $("hear").hidden && $("insert").hidden;
  $("hear").querySelector("button").textContent = now.microphone === "refused" ? "Open System Settings" : "Allow the microphone";
  document.querySelector("kbd").textContent = readable(settings.shortcut);
  document.querySelectorAll("[data-key]:not(.waits)").forEach(b => b.textContent = readable(settings[b.dataset.key]) || "None");
  document.querySelectorAll("[data-trouble]").forEach(p => p.textContent = now.trouble[p.dataset.trouble] ?? "");
  options($("microphone"), [["", "The one this Mac uses"], ...now.microphones.map(m => [m, m])], settings.microphone);
  options($("language"), [["", `As this Mac: ${called(now.language || "en")}`], ["auto", "Find out each time"],
    ...LANGUAGES.map(code => [code, called(code)]).sort((a, b) => a[1].localeCompare(b[1]))], settings.language);
  $("button").checked = settings.button;
  $("start").checked = now.start_with_mac;
  $("words").replaceChildren(...settings.my_words.map((word, i) =>
    make("button", { textContent: word, ariaLabel: `Remove ${word}`, onclick: () => save(s => s.my_words.splice(i, 1)) })));
  $("version").textContent = `Talkthread ${now.version}. Everything stays on this Mac.`;
  if (!$("styles").contains(document.activeElement) || !document.activeElement.matches("textarea, input:not([type=radio])")) styles();
  model();
  // The rights and the loading change outside of this page, so it looks again while one of them is open.
  clearTimeout(asks);
  if (!$("rights").hidden || now.loading !== null) asks = setTimeout(look, now.loading !== null ? 500 : 2000);
}

function options(select, all, value) {
  if (value && !all.some(([v]) => v === value)) all.push([value, `${value} (not here now)`]);
  if (document.activeElement !== select || select.length !== all.length) select.replaceChildren(...all.map(([v, text]) => new Option(text, v)));
  select.value = value;
}

function styles() {
  const chosen = now.settings.styles.find(s => s.name === now.settings.style) ?? now.settings.styles[0];
  $("styles").replaceChildren(...now.settings.styles.map((style, i) => {
    const choose = () => save(s => s.style = style.name);
    const row = make("div", { className: style === chosen ? "style on" : "style" }, make("header", { onclick: choose },
      make("input", { type: "radio", name: "style", checked: style === chosen, ariaLabel: style.name }),
      make("b", { textContent: style.name }),
      make("p", { textContent: style.instruction || "Your own words, without a second model" }),
      make("button", { className: "quiet", textContent: open === i ? "Done" : "Change", ariaLabel: `Change ${style.name}`, onclick: e => {
        e.stopPropagation();
        open = open === i ? null : i;
        styles();
      } })));
    if (open === i) row.append(edit(style, i, style === chosen));
    return row;
  }));
}

function edit(style, i, chosen) {
  const name = make("input", { value: style.name, ariaLabel: "Name of the style", onchange: () => {
    const text = name.value.trim();
    if (!text || now.settings.styles.some((s, k) => k !== i && s.name === text)) {
      name.value = style.name;
      $("problem").textContent = text ? "Another style has this name already." : "A style needs a name.";
      return;
    }
    save(s => { s.styles[i].name = text; if (chosen) s.style = text; });
  } });
  const text = make("textarea", { value: style.instruction, rows: 3, ariaLabel: "Instruction", placeholder: "Say how the text should sound, for example: short and friendly, no greeting.", onchange: () => save(s => s.styles[i].instruction = text.value.trim()) });
  const box = make("div", { className: "edit" }, name, text);
  if (now.settings.styles.length > 1) box.append(make("button", { className: "quiet", textContent: "Delete this style", onclick: () => {
    open = null;
    save(s => s.styles.splice(i, 1));
  } }));
  return box;
}

function model() {
  const [text, button] = [$("model").querySelector("p"), $("model").querySelector("button")];
  $("loading").hidden = now.loading === null;
  $("loading").value = now.loading ?? 0;
  button.hidden = now.loading !== null;
  if (now.loading !== null) {
    text.textContent = `Downloading: ${gigabytes(now.loading * now.model_size)} of ${gigabytes(now.model_size)}`;
  } else if (now.model) {
    text.textContent = `The styles model is on this Mac and takes ${gigabytes(now.model_size)}.`;
    [button.textContent, button.className, button.onclick] = ["Delete the model", "quiet", () => tell("delete_model")];
  } else {
    text.textContent = `A style with an instruction needs a model that runs on this Mac. You download it once, ${gigabytes(now.model_size)}.`;
    [button.textContent, button.className, button.onclick] = ["Download", "main", () => { tell("fetch_model"); setTimeout(look, 300); }];
  }
}

async function tell(command, words) {
  $("problem").textContent = "";
  try {
    await core.invoke(command, words);
  } catch (problem) {
    $("problem").textContent = problem;
  }
  look();
}

$("microphone").onchange = e => save(s => s.microphone = e.target.value);
$("language").onchange = e => save(s => s.language = e.target.value);
$("button").onchange = e => save(s => s.button = e.target.checked);
$("start").onchange = e => tell("start_with_mac", { on: e.target.checked });
document.querySelectorAll("[data-allow]").forEach(b => b.onclick = () => tell("allow", { what: b.dataset.allow }));
$("add").onclick = async () => {
  let name = "New style";
  for (let n = 2; now.settings.styles.some(s => s.name === name); n++) name = `New style ${n}`;
  open = now.settings.styles.length;
  await save(s => s.styles.push({ name, instruction: "" }));
  $("styles").lastElementChild?.querySelector(".edit input")?.select();
};
$("word").onkeydown = e => {
  const word = e.target.value.trim();
  if (e.key !== "Enter" || !word) return;
  e.target.value = "";
  save(s => s.my_words.includes(word) || s.my_words.push(word));
};
$("recordings").onclick = () => core.invoke("show_recordings");
$("credits").onclick = async () => {
  $("list").querySelector("pre").textContent = await core.invoke("credits");
  $("list").showModal();
};

// A new shortcut: the next keys that are pressed together. It needs ⌘, ⌥ or ⌃, or a function key, because any other key
// is needed for typing. It counts when the keys are let go, or they would start at once what they are for.
let choosing = null, picked = null;
document.querySelectorAll("[data-key]").forEach(button => {
  button.onclick = async () => {
    button.focus(); // a click does not do this in macOS, and the shortcut that waited before ends with it
    [choosing, picked] = [button, null];
    button.classList.add("waits");
    button.textContent = "Press the new keys";
    await core.invoke("choosing_key", { on: true });
  };
  button.onblur = () => choosing === button && chosen(null);
});
async function chosen(keys) {
  const { key } = choosing.dataset;
  choosing.classList.remove("waits");
  choosing = null;
  await core.invoke("choosing_key", { on: false });
  if (keys === null) await look();
  else await save(s => s[key] = keys, document.querySelector(`[data-trouble=${key}]`));
}
addEventListener("keydown", e => {
  if (!choosing) return;
  e.preventDefault();
  if (e.key === "Escape") return chosen(null);
  if (/^(Alt|Meta|Control|Shift|OS|Fn|CapsLock)/.test(e.code)) return;
  const held = [e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Command"].filter(Boolean);
  if (held.some(k => k !== "Shift") || /^F\d+$/.test(e.code)) picked = [...held, e.code].join("+");
  else if (/^(Backspace|Delete)$/.test(e.code) && choosing.dataset.key !== "shortcut") picked = "";
  if (picked) choosing.textContent = readable(picked);
}, true);
addEventListener("keyup", () => choosing && picked !== null && chosen(picked), true);

event.listen("changed", look);
addEventListener("focus", look);
look();
$("try").focus(); // the first dictation then lands here
