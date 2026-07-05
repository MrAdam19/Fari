// ════════════════════════════════════════════════════════════════════════
//  Fari-Navigator — pont Electron/Blink
//  ------------------------------------------------------------------------
//  Ouvre une fenêtre Chromium (moteur Blink) et expose un serveur WebSocket
//  local. L'interpréteur Fari (Rust) envoie des commandes JSON ; ce processus
//  les exécute sur la page réelle et répond.
//
//  Protocole
//    Fari → ici : {"cmd": "<verbe>", "args": [ ... ]}
//    ici  → Fari : {"ok": true,  "result": <valeur>}
//                | {"ok": false, "error":  "<message>"}
//
//  Variables d'environnement
//    FARI_NAVIGATOR_PORT     port WebSocket (défaut 8477)
//    FARI_NAVIGATOR_HEADLESS "1" → fenêtre masquée (Blink rend hors-écran)
//  Lancement :  npm start   (ou : npx electron .)
// ════════════════════════════════════════════════════════════════════════

const { app, BrowserWindow } = require('electron');
const { WebSocketServer } = require('ws');

const PORT = process.env.FARI_NAVIGATOR_PORT ? Number(process.env.FARI_NAVIGATOR_PORT) : 8477;
const HEADLESS = process.env.FARI_NAVIGATOR_HEADLESS === '1';

// Le bac à sable Chromium et le GPU sont souvent indisponibles en conteneur
// (Crostini, CI…). On les désactive pour un démarrage fiable.
app.commandLine.appendSwitch('no-sandbox');
app.disableHardwareAcceleration();

let win = null;

function createWindow() {
  win = new BrowserWindow({
    width: 1200,
    height: 800,
    show: !HEADLESS,
    webPreferences: { sandbox: false },
  });
  win.loadURL('about:blank');
}

// Attend la fin du chargement de la page courante.
function waitForLoad() {
  return new Promise((resolve) => {
    const wc = win.webContents;
    if (!wc.isLoading()) return resolve();
    wc.once('did-finish-load', () => resolve());
    wc.once('did-fail-load', () => resolve());
  });
}

// Exécute une commande Fari et renvoie le résultat (valeur JSON simple).
async function handle(cmd, args) {
  if (!win || win.isDestroyed()) createWindow();
  const wc = win.webContents;

  switch (cmd) {
    case 'visita': {
      const url = String(args[0] || '');
      try {
        await wc.loadURL(url);
      } catch (e) {
        // ERR_ABORTED survient sur certaines redirections : on retombe sur
        // une attente de chargement plutôt que d'échouer.
        if (!String(e).includes('ERR_ABORTED')) throw e;
        await waitForLoad();
      }
      return wc.getURL();
    }

    case 'atende': {
      const what = String(args[0] || 'cargament');
      await waitForLoad();
      if (what && what !== 'cargament' && what !== 'chargement') {
        // Attend l'apparition d'un sélecteur CSS. Délai optionnel (ms) en 2e
        // argument (défaut 10 s). Échec = erreur (et non `faux` silencieux) :
        // le script s'arrête là où l'attente a réellement échoué.
        const timeoutMs = Number(args[1]) > 0 ? Number(args[1]) : 10000;
        const found = await wc.executeJavaScript(`new Promise((res) => {
          const sel = ${JSON.stringify(what)};
          if (document.querySelector(sel)) return res(true);
          const obs = new MutationObserver(() => {
            if (document.querySelector(sel)) { obs.disconnect(); res(true); }
          });
          obs.observe(document.documentElement, { childList: true, subtree: true });
          setTimeout(() => { obs.disconnect(); res(false); }, ${timeoutMs});
        })`);
        if (!found) {
          throw new Error('délai dépassé (' + timeoutMs + ' ms) en attendant le sélecteur : ' + what);
        }
      }
      return true;
    }

    case 'lit': {
      const what = String(args[0] || 'titre');
      if (what === 'titre' || what === 'title') return wc.getTitle();
      if (what === 'url') return wc.getURL();
      if (what === 'texte' || what === 'corps' || what === 'body') {
        return await wc.executeJavaScript('document.body ? document.body.innerText : ""');
      }
      // Sinon : sélecteur CSS → texte du premier élément (ou nul).
      return await wc.executeJavaScript(
        `(() => { const e = document.querySelector(${JSON.stringify(what)}); return e ? e.innerText : null; })()`
      );
    }

    case 'clic': {
      // On renvoie un booléen depuis la page, puis on lève l'erreur côté Node :
      // une exception jetée dans executeJavaScript est masquée par un message
      // générique d'Electron.
      const sel = String(args[0] || '');
      const found = await wc.executeJavaScript(
        `(() => { const e = document.querySelector(${JSON.stringify(sel)});
                  if (!e) return false; e.click(); return true; })()`
      );
      if (!found) throw new Error('élément introuvable : ' + sel);
      return true;
    }

    case 'escriu': {
      const sel = String(args[0] || '');
      const txt = String(args[1] != null ? args[1] : '');
      const found = await wc.executeJavaScript(
        `(() => { const e = document.querySelector(${JSON.stringify(sel)});
                  if (!e) return false;
                  e.focus();
                  if ('value' in e) e.value = ${JSON.stringify(txt)};
                  else e.textContent = ${JSON.stringify(txt)};
                  e.dispatchEvent(new Event('input',  { bubbles: true }));
                  e.dispatchEvent(new Event('change', { bubbles: true }));
                  return true; })()`
      );
      if (!found) throw new Error('élément introuvable : ' + sel);
      return true;
    }

    default:
      throw new Error('commande inconnue : ' + cmd);
  }
}

function startServer() {
  const wss = new WebSocketServer({ host: '127.0.0.1', port: PORT });

  wss.on('connection', (ws) => {
    ws.on('message', async (data) => {
      let msg;
      try {
        msg = JSON.parse(data.toString());
      } catch (e) {
        return ws.send(JSON.stringify({ ok: false, error: 'requête JSON illisible' }));
      }
      try {
        const result = await handle(msg.cmd, msg.args || []);
        ws.send(JSON.stringify({ ok: true, result: result === undefined ? null : result }));
      } catch (e) {
        ws.send(JSON.stringify({ ok: false, error: String(e && e.message ? e.message : e) }));
      }
    });
  });

  wss.on('listening', () => console.log(`[fari-navigator] écoute sur ws://127.0.0.1:${PORT}`));
  wss.on('error', (e) => console.error('[fari-navigator] erreur serveur :', e));
}

app.whenReady().then(() => {
  createWindow();
  startServer();
  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow();
  });
});

// On garde le processus vivant même sans fenêtre : c'est un service de fond
// pour Fari (une nouvelle fenêtre sera recréée à la commande suivante).
app.on('window-all-closed', () => { /* ne pas quitter */ });
