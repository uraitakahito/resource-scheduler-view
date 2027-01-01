// ほかの試験より先に 1 度だけ: 起こした resource-scheduler-view-server が画面を埋め込んだ物か（/healthz）を確かめる。
import { expect, test as setup } from '@playwright/test';
import { SERVER } from './helpers';

setup('画面を埋め込んだ resource-scheduler-view-server が起きている', async ({ request }) => {
  const health = await request.get(`${SERVER}/healthz`);
  expect(health.status()).toBe(200);
  expect((await health.json()).web, 'resource-scheduler-view-server が画面を埋め込んでいる（先に ci/build-web.sh を流す）').toBe('built');
});
