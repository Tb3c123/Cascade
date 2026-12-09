import {
  chromium, assert, poll, visible, value, totp, screenshot, monitor, check, report, artifacts, verifyQuotas,
} from './e2e_helpers.mjs';

const browser = await chromium.launch({
  executablePath: '/ms-playwright/chromium-1255/chrome-linux64/chrome',
  headless: true, args: ['--no-sandbox'],
});
const context = await browser.newContext({ viewport: { width: 1280, height: 800 },
  permissions: ['clipboard-read', 'clipboard-write'] });
const page = await context.newPage();
page.setDefaultTimeout(60000);
const errors = await monitor(page);
const button = (name) => page.getByRole('button', { name, exact: true });
const close = async (id) => page.locator(id).getByRole('button', { name: 'Đóng', exact: true }).click();
const cli = page.getByRole('combobox', { name: 'CLI', exact: true });
const composer = page.locator('.composer textarea');
const send = async (text) => {
  await composer.fill(text);
  await page.locator('#send-btn').click();
};
try {
  await check(page, '1 Password setup and SVG QR', async () => {
    await page.goto('http://127.0.0.1:18099/');
    await visible(page.locator('#auth-modal'));
    await page.getByLabel('Mật khẩu', { exact: true }).fill('StrongPass#2026');
    await page.getByLabel('Nhập lại mật khẩu', { exact: true }).fill('StrongPass#2026');
    await button('Tiếp tục').click();
    await visible(page.locator('.qr-box svg'));
    await screenshot(page, 'setup-qr');
  });
  await check(page, '2 Real RFC 6238 TOTP authentication', async () => {
    await button('Nhập khóa thủ công').click();
    const code = totp(await page.locator('.qr-secret code').innerText());
    for (let i = 0; i < 6; i++) await page.locator('.otp input').nth(i).fill(code[i]);
    await page.locator('#auth-modal').waitFor({ state: 'hidden' });
    await visible(page.locator('#new-thread'));
  });
  await check(page, '3 Reload session and restored CSRF', async () => {
    await page.evaluate(() => sessionStorage.removeItem('omnichat_csrf'));
    await page.reload();
    await visible(page.locator('.composer'));
    assert.equal(await page.locator('#auth-modal').count(), 0);
    await poll(() => page.evaluate(() => sessionStorage.getItem('omnichat_csrf')));
  });
  await check(page, '4 Workspace tree, threads, role, skills, native sessions', async () => {
    await visible(page.locator('.proj-toggle').filter({ hasText: 'OmniChat' }));
    assert.ok(await page.locator('.proj-group').count() > 1);
    await page.locator('#new-thread').click();
    await visible(page.locator('.thread-list section .thread'));
    await page.getByRole('button', { name: 'Tạo hội thoại trong dự án: OmniChat', exact: true }).click();
    await visible(page.locator('.proj-items .thread[aria-current="true"]'));
    await page.locator('.thread[aria-current="true"]').hover();
    await button('Đổi tên hội thoại').click();
    await page.getByRole('textbox', { name: 'Đổi tên hội thoại' }).fill('Axum E2E Verification');
    await page.getByRole('textbox', { name: 'Đổi tên hội thoại' }).press('Enter');
    await visible(page.locator('h1').filter({ hasText: 'Axum E2E Verification' }));
    const role = page.locator('.context-strip select');
    await role.selectOption('dev-frontend');
    await value(role, 'dev-frontend');
    await page.locator('.context-strip button[aria-haspopup="dialog"]').click();
    await page.getByRole('checkbox').nth(0).click();
    await page.getByRole('checkbox').nth(1).click();
    await poll(() => page.locator('[role="checkbox"][aria-checked="true"]').count(), (n) => n === 2, 'two skills');
    await page.keyboard.press('Escape');
    await button('Gắn phiên CLI').click();
    await visible(page.locator('#attach-session-modal .thread').filter({ hasText: '[OmniChat] Phien cu' }));
    await close('#attach-session-modal');
    await role.selectOption('dev-pm-lead');
  });
  await check(page, '5 Composer, attachment, SSE, 429 failover, tool log, highlighted code copy', async () => {
    await value(cli, 'auto');
    await visible(page.getByRole('combobox', { name: 'Tầng', exact: true }));
    await cli.selectOption('claude');
    const model = page.getByRole('combobox', { name: 'Model', exact: true });
    await visible(model);
    await model.selectOption('sonnet');
    await visible(page.getByRole('combobox', { name: 'Effort', exact: true }));
    for (const name of ['Plan', 'Edit', 'Auto', 'Turbo', 'Auto']) {
      const mode = page.getByRole('radio', { name, exact: true });
      await mode.click();
      await poll(() => mode.getAttribute('aria-checked'), (v) => v === 'true', name);
    }
    await page.locator('input[type="file"]').setInputFiles({ name: 'note.txt', mimeType: 'text/plain', buffer: Buffer.from('Inspect Axum routes') });
    await visible(page.locator('.composer .att').filter({ hasText: 'note.txt' }));
    await cli.selectOption('auto');
    assert.equal(await page.getByRole('switch').getAttribute('aria-checked'), 'true');
    await send('Kiểm tra router Axum');
    await visible(page.locator('.switch-banner').filter({ hasText: 'agy → claude' }));
    await visible(page.locator('.code code .hljs-keyword').first());
    await page.locator('#stop-btn').waitFor({ state: 'hidden' });
    await page.locator('.tool-log-toggle').click();
    await visible(page.locator('.tool-log li').filter({ hasText: 'read_file' }));
    await button('Sao chép').click();
    await visible(button('Đã chép'));
    assert.match(await page.evaluate(() => navigator.clipboard.readText()), /pub fn health_ok/);
    await screenshot(page, 'desktop-dark');
  });
  await check(page, '6 Stop mid-stream', async () => {
    await send('SLOW_STOP_TEST');
    await visible(page.getByText('Đang phân tích hệ thống...', { exact: false }));
    await page.locator('#stop-btn').click();
    await visible(page.getByText('Đã dừng bởi bạn', { exact: true }));
  });
  await check(page, '7 Light theme and live quota popover', async () => {
    await page.locator('#theme-toggle').click();
    assert.equal(await page.locator('html').getAttribute('data-theme'), 'light');
    await verifyQuotas(page);
    await page.locator('.q-chip').first().click();
    await visible(page.getByRole('dialog', { name: 'Hạn mức agy' }));
    await screenshot(page, 'desktop-light');
    await page.keyboard.press('Escape');
    await page.locator('#theme-toggle').click();
  });
  await check(page, '8 Orchestrator save and reload persistence', async () => {
    await page.locator('#open-settings-btn').click();
    await page.getByLabel('Ngưỡng Gemini thấp (%)', { exact: true }).fill('25');
    await button('Lưu').click();
    await visible(page.getByText('Đã lưu', { exact: true }));
    await screenshot(page, 'desktop-settings');
    await close('#orchestrator-modal');
    await page.reload();
    await page.locator('#open-settings-btn').click();
    await value(page.getByLabel('Ngưỡng Gemini thấp (%)', { exact: true }), '25');
    await close('#orchestrator-modal');
  });
  await check(page, '9 Mobile 390x844, no overflow, sidebar and scrim', async () => {
    await page.setViewportSize({ width: 390, height: 844 });
    await screenshot(page, 'mobile-dark');
    await page.locator('#mobile-menu-btn').click();
    await visible(page.locator('.sidebar.open'));
    await page.locator('.scrim').click({ position: { x: 380, y: 400 } });
    await poll(() => page.locator('.sidebar.open').count(), (n) => n === 0);
  });
  await check(page, '10 Zero console errors, page errors and overflows throughout', async () => {
    for (const entries of Object.values(errors)) assert.deepEqual(entries, []);
  });
  await report(errors);
} catch (error) {
  await page.screenshot({ path: `${artifacts}/failure.png` });
  await report(errors, error);
  throw error;
} finally {
  await browser.close();
}
