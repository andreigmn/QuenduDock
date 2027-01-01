const { contextBridge, ipcRenderer } = require("electron");
contextBridge.exposeInMainWorld("qd", {
  run: (data) => ipcRenderer.invoke("action", data),
  on: (fn) => ipcRenderer.on("event", (_, data) => fn(data)),
});
