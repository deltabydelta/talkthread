// The tab: thirteen bars that follow the voice, the name of the style, or a short message.
const { core, event } = window.__TAURI__;
const [tab, canvas, name, text] = ["tab", null, "name", "text"].map(id => id ? document.getElementById(id) : document.querySelector("canvas"));
const BARS = 13;
const STEP = 2; // each bar shows the voice two moments later than the bar above it, so the voice runs down the tab
const still = matchMedia("(prefers-reduced-motion: reduce)");
let voice = [], face = "rest", since = 0, drawing = false;

function show(now) {
  if (now.face !== face) {
    [since, voice] = [performance.now(), []];
  }
  face = now.face;
  document.body.className = face;
  name.textContent = face === "write" ? "Writing" : now.style ?? "";
  if (now.text) text.textContent = now.text;
  if (!drawing && moving()) {
    drawing = true;
    requestAnimationFrame(draw);
  }
}

const moving = () => face === "listen" || face === "write";

function draw(time) {
  const [w, h, d] = [canvas.clientWidth, canvas.clientHeight, devicePixelRatio];
  if (canvas.width !== w * d) [canvas.width, canvas.height] = [w * d, h * d];
  const c = canvas.getContext("2d");
  c.setTransform(d, 0, 0, d, 0, 0);
  c.clearRect(0, 0, w, h);
  c.lineCap = "round";
  c.lineWidth = 3.6;
  const runs = still.matches ? 6 : Math.floor((time - since) / 70) % BARS;
  for (let i = 0; i < BARS; i++) {
    const on = face === "listen" || i === runs;
    const loud = voice[voice.length - 1 - i * STEP] ?? 0;
    const half = face === "listen" ? 2.5 + 18.5 * loud ** 1.8 : on ? 13 : 2.5;
    const y = 8 + i * (h - 16) / (BARS - 1);
    c.strokeStyle = on ? "#f2b41b" : "#6a7178";
    c.beginPath();
    c.moveTo(w / 2 - half, y);
    c.lineTo(w / 2 + half, y);
    c.stroke();
  }
  drawing = moving();
  if (drawing) requestAnimationFrame(draw);
}

event.listen("face", e => show(e.payload));
event.listen("recording", e => document.documentElement.classList.toggle("rec", e.payload)); // a red strip all the time
event.listen("loudness", e => voice = [...voice.slice(-BARS * STEP), e.payload]);
const act = what => core.invoke("tab", { act: what });
act("look").then(show);

// A click talks, a drag moves the tab up or down, a right click opens the menu.
let from = null, dragged = false;
tab.addEventListener("pointerdown", e => {
  if (e.button !== 0) return;
  [from, dragged] = [e.screenY, false];
  tab.setPointerCapture(e.pointerId);
});
tab.addEventListener("pointermove", e => {
  if (from === null || face !== "rest" || (!dragged && Math.abs(e.screenY - from) < 5)) return;
  dragged = true;
  act("drag");
});
tab.addEventListener("pointerup", () => from = null);
tab.addEventListener("click", () => dragged || act("click"));
tab.addEventListener("contextmenu", e => {
  e.preventDefault();
  act("menu");
});
