// resource-scheduler の代わり（手元で画面を試す時と、公開する写しを撮る時だけが使う。作り物の data）。答えは、定義
// （model/resource-scheduler/）の restJson1 の形で、resource-scheduler-view が読む操作と、手の卓が書く 3 つの操作だけに答える（ほかのパスは 404、ほかの method は 405）:
//   GET /healthz            ok
//   GET /state              今の状態。load は、時刻でゆっくり上下する（2〜26 ほど）
//   GET /lines              線の値
//   GET /permits            空けていない割り当て 4 つ（重なる軽い割り当て 2 つ・先の重い割り当て・その先の軽い割り当て）
//   GET /runs               流れている回 3 つ（割り当ての内・短い物・push の確かめ）
//   GET /asks               頼みの列 2 つ（環境の受け持ちの判じを待つ物・自動の順番を待つ物）
//   GET /notices            知らせ 1 つ
//   GET /scope              自動の範囲と入り切り
//   GET /records/history    過ぎた分（空けた割り当て 1 つ・終わった回 2 つ）。引数 from・until（RFC 3339）が無ければ 400
//   PUT /auto               自動の入り切りを替える（本文 {on, by}）。この process の memory の上だけで替わる
//   PUT /scope              自動の範囲を置く（本文 {scope, by}）。長さの上限が線の値（60 分）を越えれば 400（断りの見本）
//   POST /notices/{id}/take 知らせを受け取った事にする（本文 {by}）。在れば一覧から外して taken: true、無ければ false
// 本物と同じく、Host が 127.0.0.1・localhost（port は問わない）でない要求は 403 で断る。
// 割り当て・回・頼みの時刻は、起きた時刻から決める（起こしてから時がたつと、今の線が割り当ての上を進む。1 時間ほどで全て過ぎる）。
//   STUB_LISTEN  待ち受ける所（既定は 127.0.0.1:0。取れた port を、起きた行 `listen=127.0.0.1:<port>` に出す）
// 使い方: node e2e/stub.mjs
import { createServer } from 'node:http';

const MINUTE = 60_000;
const STARTED = Math.floor(Date.now() / 1000) * 1000;
const iso = (millis) => new Date(millis).toISOString().replace(/\.000Z$/, 'Z');
/** 起きた時刻から `minutes` 分後（負なら前）の時刻。 */
const at = (minutes) => iso(STARTED + minutes * MINUTE);

const LINES = {
  maxMinutes: 60, maxAheadHours: 24, loadLimit: 50, shortSeconds: 60, shortWindowMinutes: 30, shortCount: 3,
  shortLoad: 20, handLimit: 1, runningMaxMinutes: 90, lightMax: 2, lightLoad: 20, lightStopLoad: 40,
  lightRunSeconds: 300, maxRuns: 99, per30Minutes: 30, blenderRunSeconds: 600,
};

const permit = (id, key, what, from, until, more = {}) => ({
  id, key, project: 'example', what, from: at(from), until: at(until),
  light: false, raw: false, holdsPushes: false, kinds: [], ...more,
});
const PERMITS = [
  permit(41, 'member-a', '見本の試験（cargo test を 3 回まで）', -5, 10, { light: true, kinds: ['cargo'], runs: 3, per30: 3 }),
  permit(42, 'member-b', '見本の画面の試験（vitest）', -2, 13, { light: true, kinds: ['vitest'], runs: 4 }),
  permit(43, 'member-c', '見本の release build と image の build', 15, 50, { holdsPushes: true }),
  permit(44, 'member-d', '見本のブラウザの試験（playwright）', 55, 70, { light: true, kinds: ['playwright'], runs: 2 }),
];

const run = (id, key, kind, mode, from, shape, more = {}) => ({
  id, key, project: 'example', role: 'software-engineer', kind, mode, at: at(from), light: false,
  worktree: '/work/example', realWorktree: '/work/example', dir: '.', shape, print: '0123456789abcdef',
  command: shape, load1: 6.5, idle: false, stuck: false, ...more,
});
const RUNS = [
  run('run-example-0001', 'member-a', 'cargo', 'permit', -1, 'cargo test --locked', { permit: 41, permitFrom: at(-5), light: true }),
  run('run-example-0002', 'member-e', 'vitest', 'short', -0.5, 'vitest run test/example.test.ts'),
  run('run-example-0003', 'member-f', 'cargo', 'push', -2, 'cargo clippy --locked --all-targets'),
];

const ask = (id, key, what, minutes, more = {}) => ({
  id, key, project: 'example', what, minutes, light: false, kinds: [], state: 'waiting', keeper: false,
  outside: [], askedAt: at(-3), seenAt: at(0), auto: false, ...more,
});
const ASKS = [
  ask('ask-example-0001', 'member-g', '見本の重い build（40 分）', 40, {
    keeper: true, hold: 'outside', outside: ['notLight', 'minutes'], load1: 6.5, judgedAt: at(-1),
  }),
  ask('ask-example-0002', 'member-h', '見本の試験（cargo test）', 15, {
    light: true, kinds: ['cargo'], runs: 3, hold: 'busy', load1: 6.5, judgedAt: at(-1), askedAt: at(-1),
  }),
];

let NOTICES = [{ id: 7, kind: 'askExpired', at: at(-12), key: 'member-i' }];

let SCOPE = {
  auto: true,
  scope: { kinds: ['cargo', 'vitest', 'playwright'], maxMinutes: 20, maxRuns: 8, maxPer30: 8, loadBelow: 20, pollSeconds: 30, keeperWaitMinutes: 30 },
};

const HISTORY = {
  permits: [
    { key: 'member-d', project: 'example', what: '済んだ見本の試験', from: at(-19), until: at(-4), light: true, kinds: ['cargo'], removed: at(-9), removedHow: 'return' },
  ],
  runs: [
    { ...run('run-example-0090', 'member-d', 'cargo', 'permit', -18, 'cargo test --locked', { permitFrom: at(-19), light: true }), ended: at(-16), endedHow: 'end', seconds: 120, status: 0 },
    { ...run('run-example-0091', 'member-e', 'vitest', 'short', -7, 'vitest run test/example.test.ts'), ended: at(-6.5), endedHow: 'end', seconds: 30, status: 1 },
  ],
};

/** 今の状態。load は 10 分で 1 周、ゆっくり上下する。 */
function state(now) {
  const load1 = 14 + 12 * Math.sin(((now - STARTED) / (10 * MINUTE)) * 2 * Math.PI);
  return {
    now: iso(now), usable: true, load1: Math.round(load1 * 100) / 100, cores: 10,
    usedCores: Math.round(Math.min(10, load1 / 2.5) * 100) / 100, memoryPressure: 1,
    sources: ['host', 'container', 'pressure', 'process'].map((name, n) => ({ name, status: 'fresh', seconds: 10 + n * 8 })),
    containers: [{ name: 'example-a.box', cores: 0.42 }, { name: 'example-b.box', cores: 0.08 }],
    processes: [{ name: 'example-build', cores: 3.1 }, { name: 'example-test', cores: 1.4 }],
  };
}

function send(response, status, body, kind) {
  const headers = { 'content-type': 'application/json' };
  if (kind) headers['x-amzn-errortype'] = kind;
  response.writeHead(status, headers);
  response.end(JSON.stringify(body));
}
const error = (response, status, kind, message) => send(response, status, { message }, kind);

/** 書く 3 つの操作（手の卓の試しの相手。替わるのは、この process の memory の上だけ）。 */
function write(request, response, path) {
  const taking = /^\/notices\/(\d+)\/take$/.exec(path);
  const known = (request.method === 'PUT' && (path === '/auto' || path === '/scope')) || (request.method === 'POST' && taking);
  if (!known) return error(response, 405, 'MethodNotAllowed', '書けるのは PUT /auto・PUT /scope・POST /notices/{id}/take だけ');
  const chunks = [];
  request.on('data', (chunk) => chunks.push(chunk));
  request.on('end', () => {
    let body;
    try {
      body = JSON.parse(Buffer.concat(chunks).toString('utf8'));
    } catch {
      return error(response, 400, 'SerializationException', '読めない本文');
    }
    if (typeof body?.by !== 'string' || body.by === '') return error(response, 400, 'ValidationException', 'by が無い');
    console.log(`stub write ${request.method} ${path} by=${body.by}`);
    if (path === '/auto') {
      if (typeof body.on !== 'boolean') return error(response, 400, 'ValidationException', 'on が無い');
      SCOPE = { ...SCOPE, auto: body.on };
      return send(response, 200, { auto: SCOPE.auto });
    }
    if (path === '/scope') {
      const scope = body.scope;
      if (typeof scope !== 'object' || scope === null) return error(response, 400, 'ValidationException', 'scope が無い');
      if (!(scope.maxMinutes <= LINES.maxMinutes)) {
        return error(response, 400, 'ValidationException', `長さの上限は ${LINES.maxMinutes} 分まで（作り物の断り）`);
      }
      SCOPE = { ...SCOPE, scope };
      return send(response, 200, { scope: SCOPE.scope });
    }
    const id = Number(taking[1]);
    const taken = NOTICES.some((notice) => notice.id === id);
    NOTICES = NOTICES.filter((notice) => notice.id !== id);
    return send(response, 200, { taken });
  });
}

const server = createServer((request, response) => {
  const url = new URL(request.url ?? '/', 'http://127.0.0.1');
  const host = (request.headers.host ?? '').replace(/:\d+$/, '');
  if (host !== '127.0.0.1' && host !== 'localhost') {
    return error(response, 403, 'Forbidden', 'Host は 127.0.0.1 か localhost だけを受ける');
  }
  if (request.method !== 'GET') return write(request, response, url.pathname);
  const now = Date.now();
  switch (url.pathname) {
    case '/healthz': return send(response, 200, { status: 'ok', version: '0.0.0', now: iso(now) });
    case '/state': return send(response, 200, state(now));
    case '/lines': return send(response, 200, { lines: LINES });
    case '/permits': return send(response, 200, { permits: PERMITS, now: iso(now) });
    case '/runs': return send(response, 200, { runs: RUNS, now: iso(now) });
    case '/asks': return send(response, 200, { asks: ASKS, now: iso(now) });
    case '/notices': return send(response, 200, { notices: NOTICES, now: iso(now) });
    case '/scope': return send(response, 200, SCOPE);
    case '/records/history': {
      const times = ['from', 'until'].map((name) => Date.parse(url.searchParams.get(name) ?? ''));
      if (times.some(Number.isNaN)) return error(response, 400, 'ValidationException', '読めない引数');
      return send(response, 200, { ...HISTORY, now: iso(now) });
    }
    default: return error(response, 404, 'NotFound', '無いパス');
  }
});

const [host, port] = (process.env.STUB_LISTEN || '127.0.0.1:0').split(':');
server.listen(Number(port), host, () => {
  const address = server.address();
  // 起きた行。port の後に空白を置く。
  console.log(`stub listen=${address.address}:${address.port} ready`);
});
