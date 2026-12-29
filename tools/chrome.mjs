// A Chrome without a window that shows the pages of the app, with a pretended app behind them. For pages.mjs and film.mjs.
import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";

const root = new URL("../", import.meta.url).pathname;
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };

/** `pretended` is a script that runs before every page. Folders are looked through for a page in their order. */
export async function start(pretended, folders = ["web"]) {
  const server = createServer((ask, answer) => {
    const file = normalize(new URL(ask.url, "http://x").pathname).slice(1);
    for (const folder of folders) {
      try {
        let body = readFileSync(join(root, folder, file));
        if (extname(file) === ".html") body = String(body).replace("<body", () => `<script>${pretended}</script><body`);
        return answer.writeHead(200, { "Content-Type": TYPES[extname(file)] ?? "application/octet-stream" }).end(body);
      } catch { /* not in this folder */ }
    }
    answer.writeHead(404).end();
  }).listen(0, "127.0.0.1");
  await new Promise(done => server.once("listening", done));

  const profile = mkdtempSync(join(tmpdir(), "talkthread-pages-"));
  const chrome = spawn("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--no-first-run", "--hide-scrollbars", "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  const address = await new Promise((done, fail) => {
    let said = "";
    chrome.stderr.on("data", piece => {
      said += piece;
      const found = said.match(/ws:\/\/\S+/);
      if (found) done(found[0]);
    });
    chrome.once("exit", () => fail(new Error("Chrome did not start: " + said)));
  });
  const socket = new WebSocket(address);
  await new Promise(done => socket.addEventListener("open", done));
  let count = 0;
  const waiting = new Map(), problems = [];
  socket.addEventListener("message", ({ data }) => {
    const message = JSON.parse(data);
    if (message.method === "Runtime.exceptionThrown") problems.push(message.params.exceptionDetails.exception?.description ?? "an error");
    if (message.id) waiting.get(message.id)(message);
  });
  const send = (method, params = {}, sessionId) => new Promise((done, fail) => {
    waiting.set(++count, m => m.error ? fail(new Error(`${method}: ${m.error.message}`)) : done(m.result));
    socket.send(JSON.stringify({ id: count, method, params, sessionId }));
  });
  const pause = ms => new Promise(done => setTimeout(done, ms));

  async function open(page, width, height, scale = 2) {
    const { targetId } = await send("Target.createTarget", { url: "about:blank" });
    const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
    await send("Runtime.enable", {}, sessionId);
    await send("Page.bringToFront", {}, sessionId); // a page behind another one draws no pictures of its bars
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false }, sessionId);
    await send("Page.navigate", { url: `http://127.0.0.1:${server.address().port}/${page}` }, sessionId);
    const run = async code => {
      const { result, exceptionDetails } = await send("Runtime.evaluate", { expression: `(async () => { ${code} })()`, awaitPromise: true, returnByValue: true }, sessionId);
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    };
    const press = async (code, key, modifiers = 0) => {
      for (const type of ["rawKeyDown", "keyUp"]) await send("Input.dispatchKeyEvent", { type, code, key, modifiers }, sessionId);
      await pause(60);
    };
    const picture = async () => Buffer.from((await send("Page.captureScreenshot", { format: "png" }, sessionId)).data, "base64");
    await pause(400);
    return { run, pause, press, picture, send: (method, params) => send(method, params, sessionId) };
  }

  async function close() {
    chrome.kill();
    await new Promise(done => chrome.exitCode === null ? chrome.once("exit", done) : done());
    server.close();
    socket.close();
    rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
  }
  return { open, close, problems };
}
