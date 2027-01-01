// 画面（WebAssembly）を起こす。screen.js と screen_bg.wasm は、crates/screen を build した物（ci/build-web.sh）。
// 起こせなかった時（まだ build されていない・ブラウザが WebAssembly か WebGL2 を使えない など）は、訳を出し、
// body の data-state を error にする。
import init, { start } from './screen.js';

try {
  await init();
  start();
} catch (error) {
  console.error(error);
  document.getElementById('main').hidden = true;
  const message = document.getElementById('message');
  message.textContent = `画面を起こせません / Cannot start the screen: ${error?.message ?? error}`;
  message.hidden = false;
  document.body.dataset.state = 'error';
}
