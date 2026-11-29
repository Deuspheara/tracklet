// Loads the program and says so when it cannot start or stops. A file of its own so that the
// page's Content-Security-Policy needs no inline scripts.
import init from './tracklet-__HASH__.js';
const notice = document.getElementById('notice');
const [message, progress, reload] = notice.children;
reload.onclick = () => location.reload();
const fail = (text) => {
  message.textContent = text;
  progress.hidden = true;
  reload.hidden = false;
  notice.hidden = false;
};
// The app adds its canvas to the body once graphics are ready.
new MutationObserver((_, watch) => {
  if (document.querySelector('canvas')) { notice.hidden = true; watch.disconnect(); }
}).observe(document.body, { childList: true });
// A panic stops the whole program: say so instead of leaving a frozen picture.
window.addEventListener('error', (e) => {
  if (e.error instanceof WebAssembly.RuntimeError) fail('Tracklet stopped unexpectedly.');
});
// iOS lays its keyboard over the page: keep the app in the part that stays visible.
const view = window.visualViewport;
view?.addEventListener('resize', () => {
  if (view.scale !== 1) return; // a pinch zoom, not a keyboard
  document.body.style.height = `${view.height}px`;
  window.scrollTo(0, 0);
});
// While files are dragged over the page, say what dropping them does (the app takes the drop).
const hint = document.getElementById('drop-hint');
const hasFiles = (e) => e.dataTransfer && [...e.dataTransfer.types].includes('Files');
let depth = 0;
window.addEventListener('dragenter', (e) => { if (hasFiles(e)) { depth++; hint.hidden = false; } });
window.addEventListener('dragleave', (e) => {
  if (hasFiles(e) && --depth <= 0) { depth = 0; hint.hidden = true; }
});
window.addEventListener('drop', () => { depth = 0; hint.hidden = true; });
// The program is the large download: show how much of it has arrived. The size is written in by
// the build, because the length the server announces is that of the compressed file.
async function program() {
  const response = await fetch('./tracklet-__HASH__.wasm');
  if (!response.ok) throw new Error(`the server answered ${response.status}`);
  let received = 0;
  const counted = response.body.pipeThrough(new TransformStream({
    transform(chunk, out) {
      received += chunk.byteLength;
      progress.value = received / __WASM_BYTES__;
      out.enqueue(chunk);
    },
    flush() { message.textContent = 'Starting Tracklet…'; progress.hidden = true; },
  }));
  return new Response(counted, { headers: { 'Content-Type': 'application/wasm' } });
}
init({ module_or_path: program() })
  .then(() => {
    // Keeps the program for the next visit, so it opens at once and without the network. After
    // the start, so that the copy comes from the browser's cache and competes with nothing.
    navigator.serviceWorker?.register('sw.js').catch((e) => console.warn('no offline copy:', e));
  })
  .catch((e) => fail('Tracklet could not start: ' + (e && e.message ? e.message : e)));
