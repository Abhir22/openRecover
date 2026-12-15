const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('openRecover', Object.freeze({
  invoke: (operation, payload = {}) => ipcRenderer.invoke('openrecover:invoke', { operation, payload }),
  selectFile: () => ipcRenderer.invoke('openrecover:select-file'),
  selectDirectory: () => ipcRenderer.invoke('openrecover:select-directory'),
  defaultPaths: () => ipcRenderer.invoke('openrecover:default-paths'),
  readImageDataUrl: (filePath) => ipcRenderer.invoke('openrecover:read-image-data-url', filePath),
  revealFile: (filePath) => ipcRenderer.invoke('openrecover:reveal-file', filePath)
}));
