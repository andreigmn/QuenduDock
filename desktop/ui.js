"use strict";
const $ = (id) => document.getElementById(id);
const show = (id, on) => ($(id).hidden = !on),
  text = (id, value) => ($(id).textContent = value);
const on = (id, fn) => ($(id).onclick = fn);
const value = (id) => $(id).value;
const run = (op, args = {}) => qd.run({ op, ...args });
const tabs = [...document.querySelectorAll("nav button")];
const links = ["", "", "", ""],
  movie = $("movie"),
  media = matchMedia("(prefers-color-scheme: dark)");
let tab = 0,
  busy = false,
  operation = "",
  timer,
  info,
  selection = false,
  jobs = [],
  isChannel = false;
let raw = "",
  body = "",
  page = 0,
  bytes = 0,
  picked = false,
  initialized = false,
  after = "";
const link = () => value("link").trim();
const status = (s) => text("status", s);
const error = (e) => status(e.message || String(e));
window.onunhandledrejection = (e) => error(e.reason);
const clock = (ms) =>
  Math.floor(ms / 60000) +
  ":" +
  String(Math.floor(ms / 1000) % 60).padStart(2, "0") +
  (ms % 1000 ? "." + String(ms % 1000).padStart(3, "0") : "");
function time(id) {
  const parts = value(id).trim().split(":");
  if (parts.length > 3 || parts.some((x) => !/^\d+(\.\d{1,3})?$/.test(x)))
    return NaN;
  return Math.round(parts.reduce((v, n) => 60 * v + Number(n), 0) * 1000);
}
function theme() {
  localStorage.theme = value("theme");
  document.documentElement.classList.toggle(
    "dark",
    value("theme") === "Dark" || (value("theme") === "System" && media.matches),
  );
}
$("theme").value = localStorage.theme || "System";
$("theme").onchange = media.onchange = theme;
theme();
function goal() {
  const n = value("limit");
  return n === "all" ? 0 : n === "custom" ? +value("custom") : +n;
}
function buttons() {
  const n = goal(),
    job = jobs.find(([g]) => g === n);
  show("customLabel", value("limit") === "custom");
  text(
    "resume",
    job
      ? job[1] +
          " of " +
          n +
          " already saved. Resume saves " +
          (n - job[1]) +
          " more."
      : "",
  );
  text(
    "go",
    busy
      ? "Cancel"
      : [
          info
            ? {
                mp4: "Download MP4",
                silent: "Save silent MP4",
                mp3: "Save MP3",
              }[value("format")]
            : "Check link",
          isChannel
            ? job
              ? "Resume • " + (n - job[1]) + " left"
              : "Download transcripts"
            : "Download " + $("ext").selectedOptions[0].text,
          picked ? "Compress MP4" : "Choose video",
          "Download ZIP",
        ][tab],
  );
  $("go").classList.toggle("cancel", busy);
  for (const el of document.querySelectorAll(
    "nav button,section input,section button,section select,#batch,#change,#clearHistory",
  ))
    el.disabled = busy;
  $("quality").disabled = busy || !info || value("format") === "mp3";
  for (const id of ["from", "to", "start", "end", "reset", "selection"])
    $(id).disabled = busy || !info;
  $("go").disabled =
    !busy &&
    tab === 2 &&
    picked &&
    (!$("mb").checkValidity() ||
      +value("mb") < 1 ||
      bytes <= +value("mb") * 1e6);
  show("progress", busy);
}
function start(op, args = {}) {
  if (busy) return;
  clearTimeout(timer);
  busy = true;
  operation = op;
  buttons();
  $("progress").removeAttribute("value");
  if (op !== "jobs")
    status(
      {
        inspect: "Checking video…",
        channel: "Listing uploads…",
        preview: "Preparing preview…",
        frame: "Reading frame…",
        compress: "Checking file…",
        init: "Starting…",
      }[op] || "Working…",
    );
  run(op, { link: link(), ...args }).catch((e) => {
    busy = false;
    buttons();
    error(e);
  });
}
function renderHistory(paths) {
  $("list").replaceChildren();
  if (!paths.length) text("list", "No saved files yet.");
  paths.forEach((p, index) => {
    const row = document.createElement("div"),
      label = document.createElement("span"),
      button = document.createElement("button");
    label.textContent = p.split("/").pop();
    label.title = p;
    button.textContent = "Open";
    button.onclick = () => run("reveal", { index });
    row.append(label, button);
    $("list").append(row);
  });
}
function sidebar(open) {
  show("side", open);
  $("history").classList.toggle("active", open);
  if (innerWidth >= 1012) localStorage.historyOpen = String(open);
}
sidebar(innerWidth >= 1012 && localStorage.historyOpen !== "false");
on("history", () => sidebar($("side").hidden));
on("closeHistory", () => sidebar(false));
on("clearHistory", () => start("clearHistory"));
function reset() {
  if (!info) return;
  $("start").value = "0:00";
  $("end").value = clock(info.len);
  for (const id of ["from", "to"]) $(id).max = info.len;
  $("from").value = 0;
  $("to").value = info.len;
  trim();
}
function trim() {
  let a = time("start"),
    b = time("end");
  if (!info) return false;
  let ok = a >= 0 && a < b && b <= info.len;
  if (ok) {
    $("from").value = a;
    $("to").value = b;
  }
  text(
    "trimNote",
    !ok
      ? "Check the range within " + clock(info.len)
      : a || b < info.len
        ? "Trimming downloads the full video first."
        : "Drag the handles or enter times to trim a clip.",
  );
  return ok;
}
for (const id of ["start", "end"]) $(id).oninput = trim;
for (const id of ["from", "to"])
  $(id).oninput = () => {
    const first = id === "from",
      pos = first
        ? Math.min(+value(id), +value("to") - 1)
        : Math.max(+value(id), +value("from") + 1);
    $(first ? "start" : "end").value = clock(pos);
    trim();
    if (movie.src) movie.currentTime = pos / 1000;
  };
on("reset", reset);
function stop() {
  movie.pause();
  movie.removeAttribute("src");
  movie.load();
  show("tools", false);
  show("movie", false);
  show("cover", true);
  show("play", false);
  $("cover").src = "lake.png";
  text("title", "Your preview will appear here");
  text("note", "Paste a link to see the video and available qualities.");
  info = null;
  $("quality").replaceChildren(new Option("Best available"));
  $("start").value = $("end").value = "0:00";
  $("from").value = 0;
  $("to").value = $("to").max;
}
async function play(part) {
  if (!trim()) return;
  selection = part;
  if (!movie.src) return start("preview");
  movie.currentTime = part ? time("start") / 1000 : 0;
  await movie.play();
}
movie.ontimeupdate = () => {
  if (selection && movie.currentTime * 1000 >= time("end")) {
    movie.pause();
    selection = false;
  }
  if (info && movie.src)
    text(
      "note",
      clock(Math.floor(movie.currentTime * 1000)) +
        " · " +
        info.res[0] +
        "p PNG",
    );
};
on("selection", () => play(true));
on("play", () => play(false));
on("full", () =>
  document.fullscreenElement
    ? document.exitFullscreen()
    : $("screen").requestFullscreen(),
);
on("frame", () => {
  movie.pause();
  start("frame", {
    ms: Math.min(info.len - 1, Math.floor(movie.currentTime * 1000)),
  });
});
function renderText() {
  const q = value("search").trim().toLowerCase();
  const rows = body
    .split(/\r?\n/)
    .filter((s) => s && s.toLowerCase().includes(q));
  const pages = Math.max(1, Math.ceil(rows.length / 80));
  page = Math.max(0, Math.min(pages - 1, page));
  text(
    "body",
    rows.slice(page * 80, page * 80 + 80).join("\n") ||
      (body
        ? "No matches."
        : "Paste a YouTube video, Short or TikTok video.\n\nPreview, copy or save the available captions."),
  );
  text(
    "page",
    rows.length
      ? rows.length + " lines · Page " + (page + 1) + " of " + pages
      : "",
  );
  $("body").scrollTop = 0;
}
function transcript(ext) {
  after = ext;
  start("transcript", { ext, timed: $("timed").checked, raw });
}
$("search").oninput = () => {
  page = 0;
  renderText();
};
on("next", () => {
  page++;
  renderText();
});
on("prev", () => {
  page--;
  renderText();
});
on("copy", () => transcript("copy"));
on("previewText", () => transcript("preview"));
$("timed").onchange = () => {
  if (raw) transcript("preview");
};
function layout() {
  tabs.forEach((b, i) => b.classList.toggle("active", i === tab));
  show("links", tab !== 2);
  show("media", !tab);
  show("compress", tab === 2);
  show("slides", tab === 3);
  show("captions", tab === 1 && !isChannel);
  show("channel", tab === 1 && isChannel);
  text(
    "label",
    ["Video link", "Video or channel link", "", "Slideshow link"][tab],
  );
  text("hint", tab === 3 ? "TikTok photos" : "YouTube · Shorts · TikTok");
  $("link").placeholder = [
    "Paste a YouTube or TikTok link",
    "Paste a video link, YouTube channel or @handle",
    "",
    "Paste a TikTok photo post or share link",
  ][tab];
  show("clear", !!link());
  buttons();
}
function changed() {
  clearTimeout(timer);
  if (!tab && /tiktok\.com\/@[^/]+\/photo\//i.test(link())) {
    tab = 3;
    links[0] = "";
  }
  links[tab] = link();
  if (!tab) stop();
  if (tab === 1) {
    raw = body = "";
    jobs = [];
    isChannel = false;
    page = 0;
    $("search").value = "";
    renderText();
    text("saved", "Saved transcripts will appear here as they finish.");
  }
  layout();
  if (link() && (tab === 0 || tab === 1))
    timer = setTimeout(() => start(tab ? "jobs" : "inspect"), 550);
}
tabs.forEach(
  (b, i) =>
    (b.onclick = () => {
      clearTimeout(timer);
      movie.pause();
      tab = i;
      $("link").value = links[i];
      layout();
      if (link() && ((!tab && !info) || tab === 1))
        start(tab ? "jobs" : "inspect");
    }),
);
$("link").oninput = changed;
$("link").onkeydown = (e) => {
  if (e.key === "Enter" && !busy) $("go").click();
};
on("clear", () => {
  $("link").value = "";
  changed();
  $("link").focus();
});
on("paste", async () => {
  $("link").value = await run("paste");
  changed();
});
for (const id of ["limit", "custom", "format", "ext"]) $(id).oninput = buttons;
function estimate() {
  const n = +value("mb");
  $("size").value = n;
  text(
    "estimate",
    !Number.isInteger(n) || n < 1 || n > 2000
      ? "Enter a whole number from 1 to 2,000 MB."
      : !picked
        ? "Smaller files may lose detail."
        : bytes <= n * 1e6
          ? "Already within the limit. Original kept."
          : "Reduce size by at least " +
            Math.ceil(100 - (n * 1e8) / bytes) +
            "%.",
  );
  buttons();
}
$("mb").oninput = estimate;
$("size").oninput = () => {
  $("mb").value = value("size");
  estimate();
};
for (const b of $("presets").children)
  b.onclick = () => {
    $("mb").value = b.textContent;
    estimate();
  };
on("pick", async () => {
  const src = await run("pick");
  if (!src) return;
  picked = true;
  bytes = src.bytes;
  text("pick", "Change video");
  text("filename", src.name);
  text("bytes", (bytes / 1e6).toFixed(2) + " MB");
  estimate();
});
on("change", async () => {
  const dir = await run("choose");
  if (dir) {
    text("dir", dir);
    if (tab === 1 && link()) start("jobs");
  }
});
on("open", () => run("open", { channel: tab === 1 && isChannel }));
on("go", () => {
  if (busy) return run("cancel");
  if (tab === 2)
    return picked
      ? start("compress", { mb: +value("mb"), mode: value("mode") })
      : $("pick").click();
  if (!link()) return $("link").focus();
  if (tab === 3) return start("slides");
  if (tab === 1) {
    if (!isChannel) {
      if (/^@|youtube\.com\/(@|channel\/|c\/|user\/)/i.test(link()))
        return start("jobs");
      return transcript(value("ext"));
    }
    const limit = goal();
    if (
      value("limit") !== "all" &&
      (!Number.isSafeInteger(limit) || limit < 1 || limit > 4294967295)
    )
      return status("Choose a positive whole number.");
    text("saved", "");
    return start("channel", { limit });
  }
  if (!info) return start("inspect");
  if (trim())
    start("download", {
      format: value("format"),
      size: +value("quality"),
      start: value("start"),
      end: value("end"),
    });
});
$("batchFormat").replaceChildren(
  ...Array.from($("format").options, (o) => o.cloneNode(true)),
);
on("batch", () => {
  clearTimeout(timer);
  $("batchBox").showModal();
});
let batch = [];
on("runBatch", () => {
  batch = [
    ...new Set(
      value("lines")
        .split(/\r?\n/)
        .map((x) => x.trim())
        .filter(Boolean),
    ),
  ];
  if (!batch.length || batch.length > 100) {
    $("lines").setCustomValidity("Enter 1–100 different links.");
    $("lines").reportValidity();
    return;
  }
  $("batchBox").close();
  start("batch", { links: batch, format: value("batchFormat") });
});
$("lines").oninput = () => $("lines").setCustomValidity("");
on("discord", () => run("discord"));
on("settings", () => $("prefs").showModal());
on("releases", () => run("releases"));
async function update(manual) {
  try {
    text("updates", "Checking GitHub…");
    const result = await run("check");
    text(
      "updates",
      result
        ? "Available on GitHub · " + result
        : "No newer desktop preview found.",
    );
    if (result && !manual)
      status("New version · " + result + " · See Settings.");
  } catch {
    text("updates", "Could not check GitHub. Try again later.");
  }
}
$("auto").checked = localStorage.auto === "true";
$("auto").onchange = () => (localStorage.auto = $("auto").checked);
on("check", () => update(true));
qd.on((e) => {
  if (e.history) renderHistory(e.history);
  if (e.dir) {
    text("dir", e.dir);
    $("dir").title = e.dir;
  }
  if (e.encoding) {
    window.encodeSeconds = e.seconds;
    status("Encoding video…");
  }
  if (e.status) {
    const progress = e.status.match(/(\d+(?:\.\d+)?)%/);
    if (progress) $("progress").value = +progress[1];
    if (e.status.startsWith("out_time_us=")) {
      if (operation === "compress" && window.encodeSeconds)
        $("progress").value =
          Number(e.status.split("=")[1]) / 10000 / window.encodeSeconds;
      status("Encoding…");
    } else status(e.status);
  }
  if (e.position) status(e.position);
  if (e.saved) {
    $("saved").append(e.saved + "\n");
    $("saved").scrollTop = $("saved").scrollHeight;
  }
  if (e.transcriptProgress != null) $("progress").value = e.transcriptProgress;
  if (!e.done) return;
  busy = false;
  if (e.missing) {
    initialized = true;
    const s = e.missing.length
      ? "Missing tools · " + e.missing.join(", ") + ". See the setup guide."
      : "Ready";
    text("deps", s);
    status(s);
  }
  if (e.info) {
    info = e.info;
    if (e.cover) $("cover").src = e.cover;
    text("title", info.title);
    text("note", clock(info.len) + " · Preview uses a temporary copy.");
    $("quality").replaceChildren(
      ...info.res.map(
        (n, i) => new Option(n + "p" + (i ? "" : " · Best available"), n),
      ),
    );
    show("play", true);
    reset();
    status("Ready");
  }
  if (e.movie) {
    movie.src = e.movie;
    show("movie", true);
    show("tools", true);
    show("cover", false);
    show("play", false);
    play(selection);
    status("Preview ready");
  }
  if (e.jobs) {
    isChannel = !!e.folder;
    jobs = e.jobs;
    if (jobs.length) {
      const n = jobs[0][0];
      $("limit").value = [10, 25, 50, 100, 200].includes(n)
        ? String(n)
        : "custom";
      $("custom").value = n;
    }
    layout();
  }
  if (e.raw) {
    raw = e.raw;
    body = e.body;
    page = 0;
    renderText();
    if (after === "copy") {
      run("copy", { text: body });
      e.message = "Copied to clipboard.";
    }
  }
  if (operation === "batch" && !e.error) $("lines").value = "";
  if (e.failed) $("lines").value = e.failed.map((i) => batch[i - 1]).join("\n");
  if (e.error || e.message) status(e.error || e.message);
  else if (operation === "clearHistory") status("History cleared. Files kept.");
  const refresh = operation === "channel";
  buttons();
  if (refresh) start("jobs");
});
window.smokeTest = async () => {
  for (const [i, id] of ["media", "captions", "compress", "slides"].entries()) {
    tabs[i].click();
    if ($(id).hidden || !$(id).offsetWidth) throw Error(id);
  }
  tabs[0].click();
  $("history").click();
  $("history").click();
  $("settings").click();
  $("prefs").close();
  $("batch").click();
  $("batchBox").close();
  return {
    ok: initialized && !!value("format") && $("dir").textContent.length > 0,
    tools: $("deps").textContent,
  };
};
layout();
renderText();
estimate();
start("init");
if ($("auto").checked) update(false);
