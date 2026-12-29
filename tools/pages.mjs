// Tries the pages in a Chrome without a window, with a pretended app behind them.
// Usage: node tools/pages.mjs [folder for pictures]
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { start } from "./chrome.mjs";
import { pretended } from "./pretended.mjs";

const pictures = process.argv[2];
if (pictures) mkdirSync(pictures, { recursive: true });

const { open: show, close, problems } = await start(pretended);
/** Opens a page. Its pictures go into the folder that was named, if one was. */
async function open(...place) {
  const page = await show(...place);
  const picture = async name => pictures && writeFileSync(join(pictures, `${name}.png`), await page.picture());
  return { ...page, picture };
}

let failed = 0;
const check = (what, good, seen) => {
  if (!good) failed++;
  console.log(`${good ? "ok  " : "FAIL"} ${what}${good ? "" : `: ${JSON.stringify(seen)}`}`);
};

try {
  const page = await open("settings.html", 600, 1240);
  const settings = () => page.run("return state.settings");
  check("a new user sees both rights", await page.run("return !$('rights').hidden && !$('hear').hidden && !$('insert').hidden"));
  check("the first dictation would land in the field for it", await page.run("return document.activeElement.id") === "try");
  check("the shortcut is readable", await page.run("return $('key').textContent") === "⌃ ⇧ Space", await page.run("return $('key').textContent"));
  check("three styles, the first one chosen", await page.run("return [...document.querySelectorAll('.style b')].map(e => e.textContent).join() + document.querySelector('.style.on b').textContent") === "As spoken,Clean,EmailAs spoken");
  check("the page is not wider than its window", await page.run("return document.documentElement.scrollWidth <= innerWidth"));
  await page.picture("settings_new");
  await page.run("document.querySelectorAll('.style header')[2].click()");
  await page.pause(80);
  check("a style is chosen with one click", (await settings()).style === "Email", await settings());
  await page.run("document.querySelectorAll('.style header button')[2].click(); const t = document.querySelector('.edit textarea'); t.value = 'Short.'; t.dispatchEvent(new Event('change'))");
  await page.pause(80);
  check("its instruction can be changed", (await settings()).styles[2].instruction === "Short.", await settings());
  await page.run("const t = document.querySelector('.edit input'); t.value = 'Letter'; t.dispatchEvent(new Event('change'))");
  await page.pause(80);
  check("a new name stays the chosen one", (await settings()).style === "Letter" && (await settings()).styles[2].name === "Letter", await settings());
  await page.run("const t = document.querySelector('.edit input'); t.value = 'Clean'; t.dispatchEvent(new Event('change'))");
  check("two styles cannot have one name", (await settings()).styles[2].name === "Letter" && await page.run("return $('problem').textContent.includes('already')"));
  await page.run("$('add').click()");
  await page.pause(120);
  check("a style can be added", (await settings()).styles[3]?.name === "New style" && await page.run("return document.activeElement.value") === "New style", await settings());
  await page.picture("settings_edit");
  await page.run("[...document.querySelectorAll('.edit button')].at(-1).click()");
  await page.pause(80);
  check("and deleted", (await settings()).styles.length === 3, await settings());
  await page.run("$('word').focus(); $('word').value = ' Paperthread '");
  await page.press("Enter", "Enter");
  check("a word is added", (await settings()).my_words.join() === "Windkessel,OpenFOAM,Paperthread", await settings());
  await page.run("$('words').firstElementChild.click()");
  await page.pause(80);
  check("a word is removed", (await settings()).my_words.join() === "OpenFOAM,Paperthread", await settings());
  await page.run("$('word').focus(); $('word').value = 'refuse'");
  await page.press("Enter", "Enter");
  check("a refusal is shown", await page.run("return $('problem').textContent") === "This is too long.");
  await page.run("$('key').click()");
  await page.pause(80);
  await page.press("KeyA", "a");
  check("a plain letter is no shortcut", (await settings()).shortcut === "Control+Shift+Space" && await page.run("return $('key').classList.contains('waits')"));
  await page.press("KeyD", "d", 3); // Alt and Control
  check("a new shortcut is taken", (await settings()).shortcut === "Control+Alt+KeyD" && await page.run("return $('key').textContent") === "⌃ ⌥ D", await settings());
  check("the old one is off while choosing", await page.run("return asked.filter(a => a[0] === 'choosing_key').map(a => a[1].on).join()") === "true,false");
  await page.run("$('key').click()");
  await page.press("Escape", "Escape");
  check("Escape keeps the shortcut", (await settings()).shortcut === "Control+Alt+KeyD" && !await page.run("return $('key').classList.contains('waits')"));
  const offer = await page.run("const b = document.querySelector('#model button'); return [b.textContent, getComputedStyle(b).backgroundColor, $('model').textContent.includes('1.3 GB')].join('|')");
  check("a missing model has a clear button", offer === "Download|rgb(242, 180, 27)|true", offer);
  await page.run("document.querySelector('#model button').click()");
  check("the button downloads it", await page.run("return asked.at(-1)[0]") === "fetch_model", await page.run("return asked.at(-1)"));
  await page.run("state.loading = 0.4; await look()");
  check("the loading is shown", await page.run("return !$('loading').hidden && $('model').textContent.includes('0.5 GB of 1.3 GB')"), await page.run("return $('model').textContent"));
  await page.run("Object.assign(state, { loading: null, model: true, microphone: 'given', insert: true }); await look()");
  const kept = await page.run("const b = document.querySelector('#model button'); return b.textContent + '|' + b.className");
  check("a model that is there is not offered again", kept === "Delete the model|quiet", kept);
  check("with both rights the first part is gone", await page.run("return $('rights').hidden"));
  await page.picture("settings_ready");
  await page.run("asked.length = 0; $('recordings').click()");
  check("the settings lead to the recordings", await page.run("return asked[0]?.[0]") === "show_recordings", await page.run("return asked"));

  const small = await open("settings.html", 440, 700);
  check("it fits a small window", await small.run("return document.documentElement.scrollWidth <= innerWidth"));
  await small.picture("settings_small");

  const book = await open("recordings.html", 760, 700);
  const words = () => book.run("return [...document.querySelectorAll('#text .said')].map(e => e.innerText.replace(/\\s+/g, ' ')).join('|')");
  check("two ways to begin", await book.run("return [...document.querySelectorAll('#begin button b')].map(e => e.textContent).join()") === "Record a meeting,Record a talk", await book.run("return document.body.innerText"));
  check("the newest recording is open, with its times and sides", await words() === "0:02 Others Good morning. Can you hear me?|0:05 Me Yes, I can hear you <b>well</b>.", await words());
  check("one that did not come to its end says so", await book.run("return document.querySelectorAll('#all button')[1].innerText.includes('cut short')"), await book.run("return document.querySelector('#all').innerText"));
  check("it tells what macOS will ask", await book.run("return $('asks').textContent.includes('macOS will ask')"));
  await book.picture("recordings_ready");
  await book.run("document.querySelectorAll('#all button')[1].click()");
  await book.pause(80);
  check("another recording opens with a click", await book.run("return document.querySelector('#all [aria-current=true]').innerText.includes('Talk') && $('title').textContent.includes('Talk on')"), await book.run("return $('title').textContent"));
  await book.run("asked.length = 0; for (const act of ['copy', 'show', 'trash']) document.querySelector(`[data-act=${act}]`).click()");
  await book.pause(80);
  check("copy, Finder and Trash", await book.run("return asked.filter(a => a[0] === 'use_recording').map(a => a[1].act + a[1].file).join()") === ["copy", "show", "trash"].map(a => `${a}2026-12-27 15.30 Talk.md`).join(), await book.run("return asked"));
  await book.run("asked.length = 0; document.querySelector('#begin button').click()");
  check("a click records a meeting", await book.run("return JSON.stringify(asked)") === '[["record",{"kind":"meeting"}]]', await book.run("return asked"));
  await book.run("desk.now = { kind: 'meeting', file: '2026-12-28 22.15 Meeting.md', lines: said.slice(0, 1), ending: false, trouble: null }; desk.all.unshift({ file: desk.now.file, title: 'Meeting on 2026-12-28 at 22:15', length: null, lines: [] }); tell('changed'); await new Promise(d => setTimeout(d, 60)); tell('moment', { seconds: 754.2, levels: [0.7, 0.2] })");
  await book.pause(300);
  check("the running one is open and shows its time", await book.run("return $('time').textContent + $('title').textContent + $('begin').hidden") === "12:34Meeting on 2026-12-28 at 22:15true", await book.run("return $('time').textContent + $('title').textContent + $('begin').hidden"));
  check("both sides have a level", await book.run("return [...document.querySelectorAll('meter')].map(m => m.value).join()") === "0.7,0.2", await book.run("return document.querySelector('#running').innerText"));
  check("it cannot be thrown away while it runs", await book.run("return document.querySelector('[data-act=trash]').hidden"));
  await book.run("window.first = document.querySelector('#text .said'); desk.now.lines = said; tell('changed')");
  await book.pause(80);
  check("new words are added and the old ones stay", (await words()).split("|").length === 2 && await book.run("return first.isConnected"), await words());
  await book.run("desk.now.trouble = 'Talkthread may not hear this Mac, so the words of the others are missing.'; desk.mac = 'refused'; tell('changed')");
  await book.pause(80);
  await book.picture("recordings_running");
  await book.run("asked.length = 0; document.querySelector('#right button').click()");
  check("a refused right has a way out", await book.run("return JSON.stringify(asked)") === '[["allow",{"what":"mac"}]]', await book.run("return asked"));
  await book.run("desk.now.lines = Array.from({ length: 60 }, (_, i) => ({ at: i * 9, who: i % 2 ? 'Me' : 'Others', text: 'A sentence that somebody says in this meeting, number ' + i })); tell('changed')");
  await book.pause(120);
  check("the text follows the talk", await book.run("const t = $('text'); return t.scrollHeight - t.scrollTop - t.clientHeight < 4 && t.scrollTop > 0"), await book.run("return [$('text').scrollTop, $('text').scrollHeight, $('text').clientHeight]"));
  await book.run("$('text').scrollTop = 0; desk.now.lines.push({ at: 600, who: 'Me', text: 'More' }); tell('changed')");
  await book.pause(120);
  check("but not while somebody reads further up", await book.run("return $('text').scrollTop") === 0);
  await book.run("asked.length = 0; $('finish').click(); desk.now = null; desk.remark = 'Nobody spoke for 20 minutes.'; desk.mac = 'given'; desk.all[0].length = '12:40'; tell('changed')");
  await book.pause(120);
  check("the button finishes it, and the text stays open", await book.run("return JSON.stringify(asked[0]) + $('title').textContent") === '["record",{"kind":null}]Meeting on 2026-12-28 at 22:15', await book.run("return JSON.stringify(asked[0]) + $('title').textContent"));
  check("a remark is shown", await book.run("return $('remark').textContent") === "Nobody spoke for 20 minutes.");
  await book.run("desk.all = []; desk.remark = null; tell('changed')");
  await book.pause(80);
  check("the first time there is an empty page with one sentence", await book.run("return $('text').innerText.includes('No recordings yet') && $('acts').hidden"), await book.run("return $('text').innerText"));
  await book.picture("recordings_empty");
  const narrow = await open("recordings.html", 440, 620);
  check("the recordings fit a small window", await narrow.run("return document.documentElement.scrollWidth <= innerWidth && document.documentElement.scrollHeight <= innerHeight"), await narrow.run("return [document.documentElement.scrollWidth, document.documentElement.scrollHeight]"));
  await narrow.picture("recordings_small");

  const tab = await open("tab.html", 270, 150);
  await tab.run("document.documentElement.style.background = '#8fa6bb'");
  check("the tab rests as a thin strip", await tab.run("return document.getElementById('tab').offsetWidth") === 7);
  await tab.picture("tab_rest");
  await tab.run("tell('recording', true)");
  await tab.pause(300);
  const red = "return getComputedStyle(document.getElementById('tab')).backgroundColor";
  check("the strip is red during a recording", await tab.run(red) === "rgb(229, 72, 77)", await tab.run(red));
  await tab.picture("tab_recording");
  await tab.run("tell('recording', false); tell('face', { face: 'listen', style: 'As spoken' }); for (let i = 0; i < 40; i++) tell('loudness', Math.abs(Math.sin(i / 3)))");
  await tab.pause(400);
  check("it comes out with the name of the style", await tab.run("return document.getElementById('tab').offsetWidth + name.textContent") === "68As spoken", await tab.run("return document.getElementById('tab').offsetWidth + name.textContent"));
  const inked = "const c = document.querySelector('canvas'); return c.getContext('2d').getImageData(0, 0, c.width, c.height).data.filter((v, i) => i % 4 === 3 && v > 0).length";
  const loud = await tab.run(inked);
  check("the bars follow the voice", loud > 5000, loud);
  const seen = await tab.run("return ['canvas', '#name', '#text'].map(e => getComputedStyle(document.querySelector(e)).opacity).join()");
  check("the bars and the name can be seen, a message not", seen === "1,1,0", seen);
  check("the name fits", await tab.run("return name.scrollWidth <= name.clientWidth"));
  await tab.picture("tab_listen");
  await tab.run("tell('face', { face: 'write' })");
  await tab.pause(400);
  await tab.picture("tab_write");
  await tab.run("tell('face', { face: 'say', text: 'No place to type was found. The text waits in the clipboard: press ⌘V.' })");
  await tab.pause(400);
  check("a message fits", await tab.run("return text.scrollHeight <= 150 && document.getElementById('tab').offsetWidth === 268"));
  await tab.picture("tab_say");
  await tab.run("asked.length = 0; document.getElementById('tab').click()");
  check("a click talks", await tab.run("return JSON.stringify(asked)") === '[["tab",{"act":"click"}]]', await tab.run("return asked"));
  check("no errors in the pages", problems.length === 0, problems);
} finally {
  await close();
}
console.log(failed ? `${failed} checks failed` : "All checks of the pages passed");
process.exit(failed ? 1 : 0);
