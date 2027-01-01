// 画面を、本物の resource-scheduler-view-server を相手に、作り物の上流（stub.mjs。今の割り当て 2 つ・先の割り当て 2 つ・
// 流れている回 3 つ・頼み 2 つ・知らせ 1 つ）を読ませて、本物のブラウザで開く。
// 字は HTML なので、一覧の行は DOM の要素として引ける。絵は canvas（WebGL2）なので、画面が `document.body` に書く
// `data-` の欄（crates/screen/src/web.rs の write）を見る。
import { expect, test } from '@playwright/test';
import { body, collectProblems, openReady } from './helpers';

const group = (id: string) => `#list section[data-group="${id}"]`;

test('入口は時計の輪で、/api/board を読み、一覧に全ての節を出す（WebGL2 で描き、console の誤りと CSP の違反は 0）', async ({ page, request }) => {
  const problems = collectProblems(page);
  const board = await (await request.get('/api/board')).json();
  await openReady(page);
  await expect(page).toHaveTitle('resource-scheduler-view');
  await expect(body(page)).toHaveAttribute('data-view', 'ring');
  await expect(body(page)).toHaveAttribute('data-lang', 'ja');
  await expect(body(page)).toHaveAttribute('data-canvas', 'on');
  await expect(page.locator('#no-canvas')).toBeHidden();
  await expect(body(page)).toHaveAttribute('data-board', 'ready');
  await expect(body(page)).toHaveAttribute('data-permits', '2');
  await expect(body(page)).toHaveAttribute('data-upcoming', '2');
  await expect(body(page)).toHaveAttribute('data-runs', String(board.runs.data.length));
  await expect(body(page)).toHaveAttribute('data-asks', String(board.asks.data.length));
  await expect(body(page)).toHaveAttribute('data-notices', '1');
  await expect(body(page)).toHaveAttribute('data-load', /^\d+\.\d$/);
  // 時計の輪: 輪 2 本（線の値の lightMax）・弧にした割り当て 4 つ（今の 2 つ・先の 1 つ・過ぎた 1 つ。55 分先の 1 つは
  // 針の先の 45 分の外）・頼みの点線 2 つ・回の粒 3 つ。
  await expect(body(page)).toHaveAttribute('data-ring-tracks', '2');
  await expect(body(page)).toHaveAttribute('data-ring-permits', '4');
  await expect(body(page)).toHaveAttribute('data-ring-asks', '2');
  await expect(body(page)).toHaveAttribute('data-ring-runs', '3');
  expect(Number(await body(page).getAttribute('data-quads'))).toBeGreaterThan(20);
  // 絵に重ねた字: 目盛り 4 つ・割り当ての Key 4 つ・頼みの Key 2 つ・中心の load。
  await expect(page.locator('#labels .tag-tick')).toHaveText(['00', '15', '30', '45']);
  await expect(page.locator('#labels .tag-key')).toHaveCount(4);
  await expect(page.locator('#labels .tag-ask')).toHaveText(['member-g', 'member-h']);
  await expect(page.locator('#labels .tag-load')).toHaveText(/^\d+\.\d$/);
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
  // 一覧の節の並びと、数。
  await expect(page.locator('#list section')).toHaveCount(8);
  expect(await page.locator('#list section').evaluateAll((all) => all.map((s) => (s as HTMLElement).dataset.group))).toEqual([
    'now', 'permits', 'upcoming', 'runs', 'asks', 'notices', 'auto', 'lines',
  ]);
  await expect(page.locator(`${group('permits')} h2`)).toHaveText('今の割り当て2');
  await expect(page.locator(`${group('permits')} .row .body`)).toHaveText(['member-a（example）', 'member-b（example）']);
  await expect(page.locator(`${group('upcoming')} .row .body`)).toHaveText(['member-c（example）', 'member-d（example）']);
  await expect(page.locator(`${group('upcoming')} .row`).first().locator('.mark')).toHaveText(['重い', 'push を待たせる']);
  await expect(page.locator(`${group('runs')} .row .sub`)).toHaveText([
    'cargo test --locked', 'vitest run test/example.test.ts', 'cargo clippy --locked --all-targets',
  ]);
  await expect(page.locator(`${group('notices')} .row .body`)).toHaveText('頼みが期限切れになった');
  await expect(page.locator(`${group('now')} .row`).first()).toContainText('割り当てない線 50');
  await expect(page.locator(`${group('auto')} .row`).first()).toHaveText('入り切り入');
  await expect(page.locator('#note')).toBeHidden();
  const contexts = await page.locator('canvas#screen').evaluate((canvas: HTMLCanvasElement) => ({
    webgl2: canvas.getContext('webgl2') !== null,
    width: canvas.width > 0 && canvas.height > 0,
    label: canvas.getAttribute('aria-label'),
  }));
  expect(contexts).toEqual({ webgl2: true, width: true, label: expect.stringContaining('CPU の割り当て') });
  expect(problems).toEqual([]);
});

test('見方の tab を押すと、読み込み直さずに見方と URL が替わり、戻るで戻る。/lanes を直に開いても同じ', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page);
  await expect(page.locator('#band a[data-view]')).toHaveText(['時計の輪', '時間の帯', '奥行きの道']);
  await expect(page.locator('#band a[data-view="ring"]')).toHaveAttribute('aria-current', 'page');
  // 読み込み直したら消える印を置く。
  await page.evaluate(() => { (window as unknown as { kept: boolean }).kept = true; });
  await page.locator('#band a[data-view="lanes"]').click();
  await expect(body(page)).toHaveAttribute('data-view', 'lanes');
  await expect(page).toHaveURL(/\/lanes$/);
  await expect(page.locator('#band a[data-view="lanes"]')).toHaveAttribute('aria-current', 'page');
  expect(await page.evaluate(() => (window as unknown as { kept?: boolean }).kept)).toBe(true);
  await page.goBack();
  await expect(body(page)).toHaveAttribute('data-view', 'ring');
  await expect(page).toHaveURL(/\/$/);
  // キーボードでも替えられる（tab は link）。
  await page.locator('#band a[data-view="lanes"]').focus();
  await page.keyboard.press('Enter');
  await expect(body(page)).toHaveAttribute('data-view', 'lanes');
  // 直に開く。
  await openReady(page, '/lanes');
  await expect(body(page)).toHaveAttribute('data-view', 'lanes');
  await expect(body(page)).toHaveAttribute('data-board', 'ready');
  await expect(page.locator('#list section')).toHaveCount(8);
  // 時間の帯: 列 2 本（線の値の lightMax）・帯にした割り当て 5 つ（今の 2 つ・先の 2 つ・過ぎた 1 つ）・頼みの点線 2 つ・
  // 回の帯 5 つ（流れている 3 つ・終わった 2 つ）。輪の物の数は空。
  await expect(body(page)).toHaveAttribute('data-lanes-tracks', '2');
  await expect(body(page)).toHaveAttribute('data-lanes-permits', '5');
  await expect(body(page)).toHaveAttribute('data-lanes-asks', '2');
  await expect(body(page)).toHaveAttribute('data-lanes-runs', '5');
  await expect(body(page)).toHaveAttribute('data-ring-permits', '');
  // 絵に重ねる字: 時刻の目盛り（HH:MM）と線の値 3 つ・割り当ての Key・頼みの Key。
  await expect(page.locator('#labels .tag-key')).toHaveCount(5);
  await expect(page.locator('#labels .tag-ask')).toHaveText(['member-g', 'member-h']);
  await expect(page.locator('#labels .tag-tick').first()).toHaveText(/^\d\d:\d\d$/);
  await expect(page.locator('#labels .tag-tick').filter({ hasText: /^\d+$/ })).toHaveText(['20', '40', '50']);
  expect(problems).toEqual([]);
});

test('奥行きの道: 割り当て・頼み・回を描き、絵を掴んで動かすと目の向きが替わり、2 度続けて押すと戻る', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page, '/road');
  await expect(body(page)).toHaveAttribute('data-view', 'road');
  await expect(body(page)).toHaveAttribute('data-board', 'ready');
  await expect(page.locator('#band a[data-view="road"]')).toHaveAttribute('aria-current', 'page');
  await expect(page.locator('#list section')).toHaveCount(8);
  // 列 2 本（線の値の lightMax）・割り当て 4 つ（今の 2 つ・先の 2 つ。過ぎた 1 つは門の手前の 6 分より前なので描かない）・
  // 頼みの点線 2 つ・回の粒 3 つ。ほかの見方の物の数は空。
  await expect(body(page)).toHaveAttribute('data-road-tracks', '2');
  await expect(body(page)).toHaveAttribute('data-road-permits', '4');
  await expect(body(page)).toHaveAttribute('data-road-asks', '2');
  await expect(body(page)).toHaveAttribute('data-road-runs', '3');
  await expect(body(page)).toHaveAttribute('data-ring-permits', '');
  await expect(body(page)).toHaveAttribute('data-lanes-permits', '');
  // 絵に重ねる字: 手前の箱 3 つの Key（いちばん奥の割り当ては、字を出さない）・頼みの Key・時刻の目盛り・load。
  await expect(page.locator('#labels .tag-key')).toHaveText(['member-a', 'member-b', 'member-c']);
  await expect(page.locator('#labels .tag-ask')).toHaveText(['member-g', 'member-h']);
  await expect(page.locator('#labels .tag-tick').first()).toHaveText(/^\d\d:\d\d$/);
  await expect(page.locator('#labels .tag-load')).toHaveText(/^\d+\.\d$/);
  // 絵を右へ掴んで動かすと、目は左を向く（度は負）。Key の字も右へ動く。
  await expect(body(page)).toHaveAttribute('data-road-yaw', '0');
  const canvas = page.locator('canvas#screen');
  const box = (await canvas.boundingBox())!;
  const key = page.locator('#labels .tag-key').first();
  const before = (await key.boundingBox())!.x;
  const from = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + 80, from.y, { steps: 4 });
  await page.mouse.up();
  await expect(body(page)).toHaveAttribute('data-road-yaw', /^-\d+$/);
  expect((await key.boundingBox())!.x).toBeGreaterThan(before);
  // 離した後は、動かしても替わらない。
  const turned = await body(page).getAttribute('data-road-yaw');
  await page.mouse.move(from.x - 200, from.y);
  await expect(body(page)).toHaveAttribute('data-road-yaw', turned!);
  await canvas.dblclick();
  await expect(body(page)).toHaveAttribute('data-road-yaw', '0');
  // ほかの見方では、掴んでも何も替わらない。
  await page.locator('#band a[data-view="ring"]').click();
  await expect(body(page)).toHaveAttribute('data-road-yaw', '');
  expect(problems).toEqual([]);
});

test('字は HTML なので選べる（一覧の行を選んで、選んだ字を読める）', async ({ page }) => {
  const problems = collectProblems(page);
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-board', 'ready');
  const what = page.locator(`${group('permits')} .row .sub`).first();
  await expect(what).toHaveText('見本の試験（cargo test を 3 回まで）');
  await what.selectText();
  expect(await page.evaluate(() => window.getSelection()?.toString())).toContain('見本の試験');
  expect(problems).toEqual([]);
});

test.describe('英語のブラウザ', () => {
  test.use({ locale: 'en-US' });

  test('字は英語になる', async ({ page }) => {
    const problems = collectProblems(page);
    await openReady(page);
    await expect(body(page)).toHaveAttribute('data-lang', 'en');
    await expect(body(page)).toHaveAttribute('data-board', 'ready');
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await expect(page.locator('#band a[data-view]')).toHaveText(['Clock ring', 'Time lanes', 'Road ahead']);
    await expect(page.locator(`${group('permits')} h2`)).toHaveText('Current permits2');
    await expect(page.locator(`${group('notices')} .row .body`)).toHaveText('A request expired');
    expect(problems).toEqual([]);
  });
});

test('WebGL2 を使えないブラウザでも起き、絵の代わりに訳を出して、一覧は全て出す', async ({ page }) => {
  const problems = collectProblems(page);
  // WebGL2 を取れないブラウザの代わり。
  await page.addInitScript(() => {
    HTMLCanvasElement.prototype.getContext = (() => null) as typeof HTMLCanvasElement.prototype.getContext;
  });
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-canvas', 'off');
  await expect(body(page)).toHaveAttribute('data-board', 'ready');
  await expect(page.locator('#no-canvas')).toHaveText(/このブラウザでは絵を描けません/);
  await expect(page.locator('canvas#screen')).toBeHidden();
  await expect(page.locator('#list section')).toHaveCount(8);
  await expect(page.locator('#band a[data-view]')).toHaveCount(3);
  expect(problems).toEqual([]);
});

test('画面のサーバーが答えなくなると、前に読めた物を残して訳を出し、戻れば消える', async ({ page }) => {
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-board', 'ready');
  await page.route('**/api/board', (route) => route.fulfill({ status: 503, body: '' }));
  await expect(body(page)).toHaveAttribute('data-board', 'stale');
  await expect(page.locator('#note')).toHaveText('読み直せません（画面のサーバーが 503 を返した）。前に読めた物を出しています');
  await expect(page.locator('#list section')).toHaveCount(8);
  await page.unroute('**/api/board');
  await expect(body(page)).toHaveAttribute('data-board', 'ready');
  await expect(page.locator('#note')).toBeHidden();
});

test('WebGL の context を取り上げられても、戻れば page を読み込み直して絵を描き直す', async ({ page }) => {
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-canvas', 'on');
  const loaded = page.waitForEvent('load');
  // 取り上げの知らせが画面に届いた後でないと、ブラウザは戻すのを断る。
  await page.evaluate(async () => {
    const canvas = document.querySelector<HTMLCanvasElement>('canvas#screen');
    const ext = canvas?.getContext('webgl2')?.getExtension('WEBGL_lose_context');
    if (!canvas || !ext) throw new Error('WEBGL_lose_context が無い');
    await new Promise<void>((resolve) => {
      canvas.addEventListener('webglcontextlost', () => setTimeout(resolve, 0), { once: true });
      ext.loseContext();
    });
    ext.restoreContext();
  });
  await loaded;
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(body(page)).toHaveAttribute('data-canvas', 'on');
  await expect(body(page)).toHaveAttribute('data-ring-permits', '4');
});
