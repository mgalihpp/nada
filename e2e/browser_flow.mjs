// Alur browser Nada dengan Playwright, di desktop (1280x800) dan mobile (390x844).
// Butuh backend yang menyajikan web (WEB_DIST) atau `dx serve`, dan data dari scripts/seed-dev.sh.
//
//   NADA_URL=http://localhost:3000 node e2e/browser_flow.mjs
//
// Screenshot disimpan di e2e/shots/ (tidak di-commit).
import { chromium } from 'playwright';
import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const BASE = (process.env.NADA_URL ?? 'http://localhost:3000').replace(/\/$/, '');
const LOGIN = process.env.NADA_LOGIN ?? 'nada_seed';
const PASSWORD = process.env.NADA_PASSWORD ?? 'nada-seed-2026';
const SHOTS = process.env.NADA_SHOTS ?? join(dirname(fileURLToPath(import.meta.url)), 'shots');
mkdirSync(SHOTS, { recursive: true });

// Console noise that is expected: the session check before login answers 401, and a debug
// build served without `dx serve` tries to open dx's hot-reload socket.
const IGNORED = [/status of 401/, /\/_dioxus/];

let failed = 0;
const check = (ok, msg) => { if (!ok) failed++; console.log((ok ? 'OK    ' : 'GAGAL ') + msg); };

const browser = await chromium.launch({ args: ['--autoplay-policy=no-user-gesture-required'] });
const viewports = [
  ['desktop', { width: 1280, height: 800 }, false],
  ['mobile', { width: 390, height: 844 }, true],
];

for (const [name, viewport, mobile] of viewports) {
  const ctx = await browser.newContext({ viewport, isMobile: mobile, hasTouch: mobile });
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push('pageerror: ' + e.message));
  page.on('console', m => { if (m.type() === 'error' && !IGNORED.some(re => re.test(m.text()))) errors.push(m.text()); });
  const shot = async n => { await page.waitForTimeout(900); await page.screenshot({ path: join(SHOTS, `${name}-${n}.png`) }); };
  const audio = () => page.evaluate(() => [...document.querySelectorAll('audio')].map(a => ({ t: a.currentTime, paused: a.paused })));
  const playing = list => list.some(a => !a.paused && a.t > 0.5);
  // Client-side navigation, so the player keeps running like it does for a real user.
  const go = async path => {
    await page.evaluate(p => { history.pushState({}, '', p); window.dispatchEvent(new PopStateEvent('popstate')); }, path);
    await page.waitForTimeout(2000);
  };

  try {
    await page.goto(BASE + '/login', { waitUntil: 'networkidle' });
    await page.waitForSelector('#login', { timeout: 30000 });
    await shot('01-masuk');
    await page.fill('#login', LOGIN);
    await page.fill('#password', PASSWORD);
    await page.getByRole('button', { name: 'Masuk', exact: true }).click();
    await page.waitForURL(u => !u.pathname.startsWith('/login'), { timeout: 15000 });
    await page.waitForTimeout(2500);
    check(true, `${name}: masuk lewat form`);
    await shot('02-beranda');

    await page.locator('[aria-label^="Putar "]:visible').first().click({ timeout: 10000 });
    await page.waitForTimeout(4000);
    check(playing(await audio()), `${name}: putar lagu dari Beranda`);
    await shot('03-sedang-putar');

    for (const label of ['Cari', 'Koleksi', 'Beranda']) {
      const link = page.getByRole('link', { name: label, exact: true }).locator('visible=true').first();
      if (await link.count()) { await link.click(); await page.waitForTimeout(1500); }
    }
    check(playing(await audio()), `${name}: musik tetap jalan saat pindah halaman`);

    const opener = mobile ? '[aria-label^="Buka pemutar"]:visible' : '[aria-label="Buka layar penuh"]:visible';
    await page.locator(opener).first().click({ timeout: 8000 });
    await page.waitForTimeout(1500);
    const full = page.locator('[aria-label="Pemutar layar penuh"]').first();
    check((await full.count()) > 0 && (await full.isVisible()), `${name}: pemutar penuh terbuka`);
    const spinning = await page.evaluate(() =>
      [...document.querySelectorAll('[aria-label="Pemutar layar penuh"] *')].some(e => {
        const s = getComputedStyle(e);
        return s.animationName !== 'none' && s.animationPlayState === 'running';
      }));
    check(spinning, `${name}: piringan di pemutar penuh berputar`);
    await shot('04-pemutar-penuh');
    await page.keyboard.press('Escape');
    await page.waitForTimeout(800);

    const pages = [
      ['05-cari', '/search?q=hujan'], ['06-koleksi', '/library'], ['07-disukai', '/liked'],
      ['08-upload', '/upload'], ['09-pengaturan', '/settings'], ['10-profil', `/user/${LOGIN}`], ['11-riwayat', '/history'],
    ];
    for (const [n, path] of pages) {
      await go(path);
      const broken = await page.getByText(/Coba lagi|Halaman nggak ketemu|Ada yang salah/).count();
      check(broken === 0, `${name}: halaman ${path} tampil tanpa error`);
      await shot(n);
    }

    await go('/library');
    for (const [n, prefix] of [['12-playlist', '/playlist/'], ['13-album', '/album/'], ['14-artis', '/artist/']]) {
      const link = page.locator(`a[href^="${prefix}"]:visible`).first();
      if (await link.count()) {
        await link.click();
        await page.waitForTimeout(2000);
        check(true, `${name}: buka ${prefix.replaceAll('/', '')} lewat link`);
        await shot(n);
      }
    }
    check(playing(await audio()), `${name}: musik masih jalan di akhir tes`);
    if (!mobile) { await page.keyboard.press('Shift+Slash'); await shot('15-pintasan'); }
  } catch (e) {
    check(false, `${name}: berhenti di tengah: ${e.message.split('\n')[0]}`);
    await page.screenshot({ path: join(SHOTS, `${name}-gagal.png`) });
  }
  const unique = [...new Set(errors)];
  check(unique.length === 0, `${name}: tidak ada error di console${unique.length ? ': ' + unique.slice(0, 5).join(' | ') : ''}`);
  await ctx.close();
}

await browser.close();
console.log(failed ? `\n${failed} cek gagal. Screenshot ada di ${SHOTS}` : `\nSemua cek lolos. Screenshot ada di ${SHOTS}`);
process.exit(failed ? 1 : 0);
