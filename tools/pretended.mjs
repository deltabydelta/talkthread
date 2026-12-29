// What main.rs would do, in a few lines. `state` can be changed by a test.
export const pretended = `
  const listeners = {};
  window.state = {
    settings: { shortcut: "Control+Shift+Space", shortcut_talk: "Control+Shift+KeyR", shortcut_meeting: "Control+Shift+KeyM", microphone: "", language: "", style: "As spoken", button: true, height: 0.4, my_words: ["Windkessel", "OpenFOAM"],
      styles: [{ name: "As spoken", instruction: "" }, { name: "Clean", instruction: "Remove filler words, false starts and repeated words. Keep the wording." }, { name: "Email", instruction: "Write it as a short, polite email." }] },
    trouble: {}, microphones: ["MacBook Pro Microphone"], microphone: "unasked", insert: false, language: "en", model: false, loading: null, model_size: 1280835840, start_with_mac: false, version: "0.1.0" };
  window.desk = { now: null, remark: null, folder: "/Users/you/Talkthread recordings", microphone: "given", mac: "unasked", all: [
    { file: "2026-12-28 09.00 Meeting.md", title: "Meeting on 2026-12-28 at 09:00", length: "42:10", lines: [] },
    { file: "2026-12-27 15.30 Talk.md", title: "Talk on 2026-12-27 at 15:30", length: null, lines: [] }] };
  window.said = [{ at: 2, who: "Others", text: "Good morning. Can you hear me?" }, { at: 5, who: "Me", text: "Yes, I can hear you <b>well</b>." }];
  window.asked = [];
  window.tell = (name, payload) => listeners[name]?.({ payload });
  window.__TAURI__ = {
    core: { invoke: async (command, words) => {
      if (!["look", "recordings"].includes(command)) asked.push([command, words]);
      if (command === "recordings") return structuredClone(desk);
      if (command === "read_recording") return { ...desk.all.find(w => w.file === words.file), lines: structuredClone(said) };
      if (command === "look") return structuredClone(state);
      if (command === "change") { if (words.settings.my_words.includes("refuse")) throw "This is too long."; if (words.settings.shortcut_talk === words.settings.shortcut_meeting && words.settings.shortcut_talk) throw "Another action has these keys already."; state.settings = words.settings; }
      if (command === "credits") return "The list";
      if (command === "tab") return { face: "rest" };
    } },
    event: { listen: async (name, act) => { listeners[name] = act; } },
  };`;
