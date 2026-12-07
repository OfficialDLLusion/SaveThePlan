// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// Host simulator for the Whiteboard plugin: the host side of message protocol v1 with an
// in-memory store, a revision counter and generated test images. window.harness exposes the
// state for automated checks.

const PLUGIN_URL = 'http://127.0.0.1:5182/whiteboard/index.html';
const LOCALES = ['en', 'de', 'es', 'fr', 'it', 'pt', 'nl', 'pl', 'tr', 'ru', 'ja', 'zh'];
const DARK = { scheme: 'dark', fontFamily: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif', radius: 0, colors: {
  bg: '#1D1F24', surface: '#17181C', surfaceRaised: '#252830', input: '#292C35', border: '#2E323C', text: '#EBEDF2',
  textSecondary: '#B8BDC7', textMuted: '#858B98', accent: '#D8B252', accentSoft: 'rgba(216,178,82,0.16)',
  accentContrast: '#121316', danger: '#D4666B', success: '#4EA373', warning: '#D4A24C' } };
const LIGHT = { scheme: 'light', fontFamily: DARK.fontFamily, radius: 6, colors: {
  bg: '#F4F5F7', surface: '#FFFFFF', surfaceRaised: '#FFFFFF', input: '#EEF0F3', border: '#D5D9E0', text: '#1D1F24',
  textSecondary: '#4A505C', textMuted: '#7A8190', accent: '#B8892A', accentSoft: 'rgba(184,137,42,0.16)',
  accentContrast: '#FFFFFF', danger: '#C0444A', success: '#2E8A57', warning: '#B9822A' } };

const frame = document.getElementById('frame');
const logEl = document.getElementById('log');
const state = {
  doc: null, revision: null, theme: DARK, locale: 'en', saves: 0, log: [], flushDone: 0,
  conflictNext: false, failNext: 0,
  images: [],
};
window.harness = state;

function log(line) {
  state.log.push(line);
  logEl.textContent = state.log.slice(-60).join('\n');
}

function makeImage(id, color, label) {
  const canvas = document.createElement('canvas');
  canvas.width = 320;
  canvas.height = 200;
  const g = canvas.getContext('2d');
  g.fillStyle = color;
  g.fillRect(0, 0, 320, 200);
  g.fillStyle = '#ffffffcc';
  g.font = '600 28px Segoe UI, sans-serif';
  g.fillText(label, 20, 180);
  return { info: { id, name: `${label}.png`, mime: 'image/png', byteSize: 0, width: 320, height: 200 }, url: canvas.toDataURL('image/png') };
}
const generated = [makeImage('a'.repeat(32), '#3b6ea8', 'Mockup'), makeImage('b'.repeat(32), '#3f8f6b', 'Sketch')];
state.images = generated.map((g) => g.info);

function post(msg, transfer) {
  frame.contentWindow.postMessage({ stpPlugin: 1, ...msg }, '*', transfer ?? []);
  log(`-> ${msg.type}${msg.revision !== undefined ? ` r${msg.revision}` : ''}`);
}

function sendInit() {
  post({ type: 'init', api: 1, viewId: 'board', locale: state.locale, theme: state.theme,
    doc: state.doc ? JSON.parse(state.doc) : null, revision: state.revision, images: state.images, readOnly: false });
}

window.addEventListener('message', (event) => {
  if (event.source !== frame.contentWindow) return;
  const m = event.data;
  if (!m || m.stpPlugin !== 1) return;
  log(`<- ${m.type}`);
  switch (m.type) {
    case 'ready': sendInit(); break;
    case 'doc:save': {
      const json = JSON.stringify(m.doc);
      if (state.failNext > 0) { state.failNext -= 1; post({ type: 'doc:error', requestId: m.requestId, message: 'Simulated failure' }); break; }
      if (new TextEncoder().encode(json).length > 4 * 1024 * 1024) { post({ type: 'doc:error', requestId: m.requestId, message: 'too large' }); break; }
      if (state.conflictNext || m.baseRevision !== state.revision) {
        state.conflictNext = false;
        post({ type: 'doc:conflict', requestId: m.requestId, doc: state.doc ? JSON.parse(state.doc) : null, revision: state.revision });
        break;
      }
      state.revision = (state.revision ?? 0) + 1;
      state.doc = json;
      state.saves += 1;
      post({ type: 'doc:saved', requestId: m.requestId, revision: state.revision });
      break;
    }
    case 'image:get': {
      const g = generated.find((x) => x.info.id === m.imageId);
      if (!g) { post({ type: 'image:error', requestId: m.requestId, imageId: m.imageId, message: 'missing' }); break; }
      fetch(g.url).then((r) => r.arrayBuffer()).then((buf) => post({ type: 'image:data', requestId: m.requestId, imageId: m.imageId, mime: 'image/png', data: buf }, [buf]));
      break;
    }
    case 'images:pick': post({ type: 'images:pick:result', requestId: m.requestId, imageIds: [generated[1].info.id] }); break;
    case 'flush:done': state.flushDone += 1; break;
    default: break;
  }
});

/** Another window adds a sticky note and saves */
function externalUpdate() {
  const doc = state.doc ? JSON.parse(state.doc) : { format: 'stp-whiteboard', version: 1, items: [] };
  doc.items.push({ id: `ext${Date.now().toString(36)}`, kind: 'sticky', x: 300, y: -200, w: 160, h: 160, color: 'pink', text: 'From window 2' });
  state.doc = JSON.stringify(doc);
  state.revision = (state.revision ?? 0) + 1;
  post({ type: 'doc:external', doc, revision: state.revision });
}
window.harnessActions = {
  externalUpdate,
  forceConflict() {
    externalUpdate();
    state.conflictNext = true;
  },
  flush() { post({ type: 'flush', requestId: `flush-${Date.now()}` }); },
  theme(t) { state.theme = t === 'light' ? LIGHT : DARK; post({ type: 'theme', theme: state.theme }); },
  locale(l) { state.locale = l; post({ type: 'locale', locale: l }); },
  drop(x, y) { post({ type: 'image:dropped', imageIds: [generated[0].info.id], clientX: x, clientY: y }); },
  reinit: sendInit,
};

document.getElementById('bar').addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  const host = document.getElementById('host');
  if (b.dataset.size) {
    host.classList.toggle('full', b.dataset.size === 'full');
    if (b.dataset.size !== 'full') {
      const [w, h] = b.dataset.size.split('x');
      host.style.width = `${w}px`;
      host.style.height = `${h}px`;
    } else {
      host.style.width = '';
      host.style.height = '';
    }
    return;
  }
  const a = window.harnessActions;
  switch (b.dataset.act) {
    case 'external': a.externalUpdate(); break;
    case 'conflict': a.forceConflict(); break;
    case 'flush': a.flush(); break;
    case 'dark': a.theme('dark'); break;
    case 'light': a.theme('light'); break;
    case 'reinit': a.reinit(); break;
    case 'log': logEl.hidden = !logEl.hidden; break;
    default: break;
  }
});
const select = document.getElementById('locale');
for (const l of LOCALES) {
  const o = document.createElement('option');
  o.value = l;
  o.textContent = l;
  select.append(o);
}
select.addEventListener('change', () => window.harnessActions.locale(select.value));

frame.src = `${PLUGIN_URL}?view=board&lang=en`;
