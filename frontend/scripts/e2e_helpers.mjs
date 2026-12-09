import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';
import { createRequire } from 'node:module';
import { writeFile, stat } from 'node:fs/promises';

export const { chromium } = createRequire('/app/package.json')('playwright');
export { assert };
export const shots = '/work/.state/e2e-shots';
export const artifacts = '/work/.state/runs/phase3-step4/artifacts';
export const results = [];
export async function poll(read, predicate = Boolean, label = 'condition') {
  const deadline = Date.now() + 20000;
  while (Date.now() < deadline) {
    const value = await read();
    if (predicate(value)) return value;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw new Error(`Timed out: ${label}`);
}
export async function visible(locator) {
  await locator.waitFor({ state: 'visible' });
}
export async function value(locator, expected) {
  await poll(() => locator.inputValue(), (v) => v === expected, `value ${expected}`);
}
export function totp(secret, seconds = Date.now() / 1000) {
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  const bits = [...secret.replace(/=|\s/g, '').toUpperCase()]
    .map((char) => {
      assert.ok(alphabet.includes(char), 'valid Base32');
      return alphabet.indexOf(char).toString(2).padStart(5, '0');
    }).join('');
  const bytes = bits.match(/.{8}/g).map((byte) => Number.parseInt(byte, 2));
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(Math.floor(seconds / 30)));
  const digest = createHmac('sha1', Buffer.from(bytes)).update(counter).digest();
  const offset = digest.at(-1) & 15;
  return String((digest.readUInt32BE(offset) & 0x7fffffff) % 1000000).padStart(6, '0');
}
// RFC 6238 SHA-1 test vector, reduced to six digits.
assert.equal(totp('GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ', 59), '287082');
export async function screenshot(page, name) {
  const path = `${shots}/phase3-${name}.png`;
  await page.screenshot({ path, animations: 'disabled' });
  const { size } = await stat(path);
  assert.ok(size > 0);
  results.push({ screenshot: path.split('/').at(-1), bytes: size });
}
export async function monitor(page) {
  const consoleErrors = [];
  const pageErrors = [];
  const overflows = [];
  page.on('console', (message) => {
    if (message.type() === 'error') consoleErrors.push(message.text());
  });
  page.on('pageerror', (error) => pageErrors.push(error.message));
  await page.exposeFunction('reportOverflow', (entry) => overflows.push(entry));
  await page.addInitScript(() => {
    const check = () => {
      const width = document.documentElement.scrollWidth;
      if (width > innerWidth) void window.reportOverflow({ width, viewport: innerWidth });
    };
    addEventListener('DOMContentLoaded', () => {
      new ResizeObserver(check).observe(document.documentElement);
      new MutationObserver(check).observe(document.body, { subtree: true, childList: true, attributes: true });
    });
    addEventListener('resize', check);
  });
  return { consoleErrors, pageErrors, overflows };
}
export async function check(page, label, action) {
  await action();
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), label);
  results.push({ check: label, status: 'PASS' });
  console.log(`PASS ${label}`);
}
export async function report(errors, error) {
  await writeFile(`${artifacts}/result.json`, JSON.stringify({ results, ...errors, error: error?.stack }, null, 2));
  console.table(results);
}

export async function verifyQuotas(page) {
  assert.equal(await page.locator('.q-chip').count(), 3);
  const response = await page.request.get('http://127.0.0.1:18099/api/quota');
  assert.equal(response.status(), 200);
  const { items } = await response.json();
  const quota = Object.fromEntries(items.map((item) => [item.cli, item]));
  assert.equal(quota.agy.h5_used_pct, 76);
  assert.equal(quota.codex.h5_used_pct, 18);
  assert.equal(quota.codex.week_used_pct, 9);
  assert.equal(quota.claude.source, 'claude local cost-state');
  assert.equal(quota.claude.cost_day_usd, 0.02);
  assert.equal(quota.claude.tokens_5h, 505);
}
