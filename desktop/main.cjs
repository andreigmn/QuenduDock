const {
  app,
  BrowserWindow,
  dialog,
  ipcMain,
  clipboard,
  shell,
  session,
} = require("electron");
const { spawn } = require("node:child_process"),
  fs = require("node:fs"),
  path = require("node:path");
const { pathToFileURL } = require("node:url");
const readline = require("node:readline");
const home = app.getPath("home"),
  data = app.getPath("userData"),
  root = path.join(process.resourcesPath, "tools");
const config = path.join(data, "destination.json"),
  smoke = process.env.QD_TEST === "1";
let win,
  worker,
  source,
  temp,
  history = [],
  busy = false,
  folder,
  dir = path.join(app.getPath("downloads"), "QuenduDock");
if (!smoke)
  try {
    const p = JSON.parse(fs.readFileSync(config));
    if (path.isAbsolute(p) && fs.statSync(p).isDirectory()) dir = p;
  } catch {}
if (!smoke && !app.requestSingleInstanceLock()) app.quit();
app.on("second-instance", () => {
  win?.restore();
  win?.focus();
});
app.on("window-all-closed", () => app.quit());
app.on("before-quit", () => {
  if (worker?.stdin.writable) worker.stdin.end();
});
function send(event) {
  if (win && !win.isDestroyed()) win.webContents.send("event", event);
}
function start() {
  const env = {
    ...process.env,
    QD_DATA: data,
    PATH: [
      root,
      "/opt/homebrew/bin",
      "/usr/local/bin",
      path.join(home, ".local/bin"),
      process.env.PATH,
    ].join(":"),
  };
  worker = spawn(path.join(root, "engine"), [], {
    env,
    stdio: ["pipe", "pipe", "inherit"],
  });
  worker.once("error", (e) => send({ error: e.message, done: true }));
  worker.stdin.on("error", () => {});
  worker.on("exit", () => {
    busy = false;
    send({ done: true, error: "The media engine closed. Restart QuenduDock." });
  });
  readline.createInterface({ input: worker.stdout }).on("line", (line) => {
    let e;
    try {
      e = JSON.parse(line);
    } catch {
      return;
    }
    if (e.temp) {
      temp = e.temp;
      return;
    }
    if (e.done) busy = false;
    if (e.history) history = e.history;
    if ("folder" in e) folder = e.folder;
    if (e.info?.cover)
      e.cover =
        pathToFileURL(path.join(temp, "cover")).href + "?t=" + Date.now();
    if (e.play)
      e.movie =
        pathToFileURL(path.join(temp, "preview.mp4")).href + "?t=" + Date.now();
    send({ ...e, dir });
  });
}
async function action(e, v) {
  if (
    e.sender !== win.webContents ||
    e.senderFrame !== win.webContents.mainFrame
  )
    return;
  const op = v.op;
  if (op === "paste") return clipboard.readText();
  if (op === "copy") return clipboard.writeText(String(v.text));
  if (op === "discord")
    return shell.openExternal("https://discord.gg/jqWfQ6aTCs");
  if (op === "releases")
    return shell.openExternal(
      "https://github.com/andreigmn/QuenduDock/releases",
    );
  if (op === "check") {
    const r = await fetch(
      "https://api.github.com/repos/andreigmn/QuenduDock/releases",
      { signal: AbortSignal.timeout(10000) },
    );
    if (!r.ok) throw Error("GitHub is unavailable.");
    const latest = (await r.json()).find((x) =>
      /^desktop-v\d+\.\d+\.\d+$/.test(x.tag_name),
    );
    return latest &&
      latest.tag_name !== "desktop-v" + app.getVersion() &&
      latest.tag_name.localeCompare("desktop-v" + app.getVersion(), "en", {
        numeric: true,
      }) > 0
      ? latest.tag_name
      : "";
  }
  if (op === "open") {
    const p = v.channel && folder && fs.existsSync(folder) ? folder : dir;
    fs.mkdirSync(p, { recursive: true });
    const err = await shell.openPath(p);
    if (err) throw Error(err);
    return;
  }
  if (op === "reveal") {
    const p = history[v.index];
    if (!p || !fs.existsSync(p)) throw Error("File no longer available.");
    shell.showItemInFolder(p);
    return;
  }
  if (op === "cancel") {
    worker.stdin.write('{"op":"cancel"}\n');
    return;
  }
  if (busy) throw Error("Please wait for the current task.");
  if (op === "choose" || op === "pick") {
    const picking = op === "pick";
    const result = await dialog.showOpenDialog(
      win,
      picking
        ? {
            properties: ["openFile"],
            filters: [
              {
                name: "Video",
                extensions: [
                  "mp4",
                  "m4v",
                  "mov",
                  "mkv",
                  "avi",
                  "webm",
                  "wmv",
                  "mts",
                  "m2ts",
                ],
              },
            ],
          }
        : { properties: ["openDirectory", "createDirectory"] },
    );
    if (result.canceled) return;
    const p = result.filePaths[0];
    if (picking) {
      source = p;
      return { name: path.basename(p), bytes: fs.statSync(p).size };
    }
    dir = p;
    folder = null;
    fs.writeFileSync(config, JSON.stringify(p));
    return dir;
  }
  if (
    ![
      "init",
      "jobs",
      "clearHistory",
      "compress",
      "batch",
      "inspect",
      "frame",
      "download",
      "preview",
      "slides",
      "transcript",
      "channel",
    ].includes(op)
  )
    throw Error("Invalid operation");
  if (!worker.stdin.writable) throw Error("Restart QuenduDock.");
  busy = true;
  worker.stdin.write(JSON.stringify({ ...v, dir, source }) + "\n");
}
if (smoke) app.disableHardwareAcceleration();
if (smoke)
  process.on("uncaughtException", (e) => {
    console.error(e);
    app.exit(1);
  });
app.whenReady().then(async () => {
  session.defaultSession.setPermissionRequestHandler((wc, p, cb) =>
    cb(p === "fullscreen"),
  );
  win = new BrowserWindow({
    width: 1150,
    height: 800,
    minWidth: 750,
    minHeight: 685,
    title: "QuenduDock",
    autoHideMenuBar: true,
    icon: path.join(__dirname, "icon.png"),
    webPreferences: {
      preload: path.join(__dirname, "preload.cjs"),
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
    },
  });
  win.setMenuBarVisibility(false);
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("will-navigate", (e) => e.preventDefault());
  ipcMain.handle("action", action);
  start();
  await win.loadFile("index.html");
  if (smoke) {
    try {
      await new Promise((r) => setTimeout(r, 1400));
      const report =
        await win.webContents.executeJavaScript("window.smokeTest()");
      console.log("Desktop checks", report);
      if (!report.ok) throw Error("UI check failed");
      app.exit(0);
    } catch (error) {
      console.error(error);
      app.exit(1);
    }
  }
});
