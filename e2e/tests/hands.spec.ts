// 手の卓（resource-scheduler へ書く 3 つの操作）: 既定（切）の画面には押す物が無く、書く要求は通らない。
// 入れて起こした画面では、名と訳を書いて押した 3 つの操作だけが通る。相手は、どちらも代わり（stub.mjs）。
import { expect, test, type Page } from '@playwright/test';
import { HANDS, SERVER, body, collectProblems, openReady } from './helpers';

const group = (id: string) => `#list section[data-group="${id}"]`;
const result = (page: Page) => page.locator('#hands-result');

/** 画面の中（同じ origin）から、書く要求を送る。答えの状態を返す。 */
const send = (page: Page, method: string, path: string, headers: Record<string, string>) =>
  page.evaluate(
    async ([method, path, headers]) => {
      const response = await fetch(path as string, {
        method: method as string,
        headers: headers as Record<string, string>,
        body: JSON.stringify({ on: false, by: 'member-a', why: 'example' }),
      });
      return response.status;
    },
    [method, path, headers] as const,
  );

const SCREEN = { 'content-type': 'application/json', 'x-resource-scheduler-view': 'hands' };

test('既定（切）: 押す物も書く欄も無く、見るだけと出す。書く要求は、画面と同じ形でも通らない', async ({ page, request }) => {
  const problems = collectProblems(page);
  await openReady(page);
  await expect(body(page)).toHaveAttribute('data-hands', 'off');
  await expect(page.locator('#hands')).toHaveText('この画面は見るだけです（手の卓は切）');
  await expect(page.locator('button')).toHaveCount(0);
  await expect(page.locator('input, textarea, select, form')).toHaveCount(0);
  expect((await (await request.get(`${SERVER}/healthz`)).json()).hands).toBe('off');
  // 画面の中から、手の卓と同じ形で送っても断る（Origin の付いた書く要求）。
  for (const [method, path] of [['PUT', '/api/hands/auto'], ['PUT', '/api/hands/scope'], ['POST', '/api/hands/notices/7/take']]) {
    expect(await send(page, method, path, SCREEN), `${method} ${path}`).toBe(403);
  }
  // 一覧は替わっていない。
  await expect(page.locator(`${group('auto')} .row`).first()).toHaveText('入り切り入');
  await expect(page.locator(`${group('notices')} .row`)).toHaveCount(1);
  // 断られた fetch の 403 は console に出るので、それだけは数えない。
  expect(problems.filter((problem) => !problem.includes('403'))).toEqual([]);
});

test('入: 名と訳を書いてから押した 3 つの操作だけが通り、結果と今の様子が替わる', async ({ page, request }) => {
  const problems = collectProblems(page);
  expect((await (await request.get(`${HANDS}/healthz`)).json()).hands).toBe('on');
  await openReady(page, `${HANDS}/`);
  await expect(body(page)).toHaveAttribute('data-hands', 'on');
  const hands = page.locator('#hands');
  await expect(hands.locator('h2')).toHaveText('手の卓');
  // 押す物は 3 種だけ（自動の入り切り・範囲を置く・知らせごとの受け取る）。
  await expect(hands.locator('button[data-hand="auto"]')).toHaveText('自動を止める');
  await expect(hands.locator('button[data-hand="scope"]')).toHaveText('範囲を置く');
  await expect(hands.locator('button[data-hand="take"]')).toHaveCount(1);
  await expect(page.locator('button')).toHaveCount(3);
  // 範囲の欄には、今の値が入っている。
  await expect(page.locator('#hands-minutes')).toHaveValue('20');
  await expect(page.locator('#hands-kinds')).toHaveValue('cargo, vitest, playwright');

  // 名と訳が無ければ、送らずに訳を出す。
  await hands.locator('button[data-hand="auto"]').click();
  await expect(result(page)).toHaveText('名を書く（40 字まで）');
  await expect(result(page)).toHaveAttribute('data-ok', 'false');
  await page.locator('#hands-by').fill('member-a');
  await hands.locator('button[data-hand="auto"]').click();
  await expect(result(page)).toHaveText('訳を書く（200 字まで）');
  await expect(page.locator(`${group('auto')} .row`).first()).toHaveText('入り切り入');
  await page.locator('#hands-why').fill('見本の試し');

  // 1. 自動を止める → 一覧の入り切りが切になり、釦は戻す向きになる。書いた名と訳は残る。
  await hands.locator('button[data-hand="auto"]').click();
  await expect(result(page)).toHaveText('送りました');
  await expect(result(page)).toHaveAttribute('data-ok', 'true');
  await expect(page.locator(`${group('auto')} .row`).first()).toHaveText('入り切り切');
  await expect(hands.locator('button[data-hand="auto"]')).toHaveText('自動を戻す');
  await expect(page.locator('#hands-by')).toHaveValue('member-a');

  // 2. 自動の範囲を置く → 一覧の長さの上限が替わる。
  await page.locator('#hands-minutes').fill('15');
  await hands.locator('button[data-hand="scope"]').click();
  await expect(result(page)).toHaveText('送りました');
  await expect(page.locator(`${group('auto')} .row`).nth(2)).toContainText('15');
  // 数でない欄は、送らずに訳を出す。
  await page.locator('#hands-runs').fill('abc');
  await hands.locator('button[data-hand="scope"]').click();
  await expect(result(page)).toHaveText('範囲の数は、1 から 100000 までの整数で書く');
  await page.locator('#hands-runs').fill('8');
  // 相手（resource-scheduler の代わり）が断った訳は、そのまま出す。
  await page.locator('#hands-minutes').fill('90');
  await hands.locator('button[data-hand="scope"]').click();
  await expect(result(page)).toHaveText('断られました（長さの上限は 60 分まで（作り物の断り））');
  await expect(result(page)).toHaveAttribute('data-ok', 'false');
  await expect(page.locator(`${group('auto')} .row`).nth(2)).toContainText('15');

  // 3. 知らせを受け取る → 一覧から消え、受け取る釦も無くなる。
  await hands.locator('button[data-hand="take"]').click();
  await expect(result(page)).toHaveText('送りました');
  await expect(page.locator(`${group('notices')} .row`)).toHaveCount(0);
  await expect(hands.locator('button[data-hand="take"]')).toHaveCount(0);

  // 3 つのほかの書く要求と、画面の header の無い要求は、入でも通らない。
  for (const [method, path] of [['POST', '/api/hands/permits'], ['PUT', '/api/hands/lines'], ['DELETE', '/api/hands/auto'], ['POST', '/api/board']]) {
    expect(await send(page, method, path, SCREEN), `${method} ${path}`).toBe(403);
  }
  expect(await send(page, 'PUT', '/api/hands/auto', { 'content-type': 'application/json' })).toBe(403);
  expect(await send(page, 'PUT', '/api/hands/auto', { 'content-type': 'text/plain', 'x-resource-scheduler-view': 'hands' })).toBe(403);
  // Origin の無い要求（ブラウザの外から）も通らない。
  const outside = await request.put(`${HANDS}/api/hands/auto`, { headers: SCREEN, data: { on: true, by: 'member-a', why: 'example' } });
  expect(outside.status()).toBe(403);
  await page.reload();
  await expect(body(page)).toHaveAttribute('data-state', 'ready');
  await expect(page.locator(`${group('auto')} .row`).first()).toHaveText('入り切り切');

  // 断られた要求（400・403）は console に出るので、それだけは数えない。
  expect(problems.filter((problem) => !/40[03]/.test(problem))).toEqual([]);
});
