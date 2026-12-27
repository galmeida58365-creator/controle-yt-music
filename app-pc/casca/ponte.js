// Liga a barra lateral e o painel ao app, só com o necessário
const { contextBridge, ipcRenderer } = require('electron');
const pedir = (canal) => (...args) => ipcRenderer.invoke(canal, ...args);
contextBridge.exposeInMainWorld('app', {
  config: pedir('config'), painel: pedir('painel'), tema: pedir('tema'), fonte: pedir('fonte'), tentar: pedir('tentar'),
  irPara: pedir('ir-para'), abrirLetras: pedir('abrir-letras'), salvarLetra: pedir('salvar-letra'),
  celular: pedir('celular'), bandeja: pedir('bandeja'), inicio: pedir('inicio'),
  aoMudarCelular: (f) => ipcRenderer.on('celular', (_e, x) => f(x)),
  opcao: pedir('opcao'), sono: pedir('sono'), janelinha: pedir('janelinha'),
  aoMudarCores: (f) => ipcRenderer.on('cores', (_e, x) => f(x)),
  aoMudarSono: (f) => ipcRenderer.on('sono', (_e, x) => f(x)),
  aoMudarLetra: (f) => ipcRenderer.on('letra', (_e, x) => f(x)),
  aoMudarPosicao: (f) => ipcRenderer.on('posicao', (_e, x) => f(x)),
});
