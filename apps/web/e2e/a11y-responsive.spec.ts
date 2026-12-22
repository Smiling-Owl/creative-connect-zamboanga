import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

const DEMO_PASSWORD = 'junto-demo-password-2026';

const VIEWPORTS = [
  { width: 320, height: 568 },
  { width: 360, height: 740 },
  { width: 768, height: 1024 },
  { width: 1280, height: 800 },
];

async function assertAccessibleAndNoOverflow(page: Page, route: string) {
  await page.goto(route);
  await page.waitForLoadState('networkidle');

  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth + 1,
  );
  expect(overflow, `Horizontal overflow on ${route} at ${page.viewportSize()?.width}px`).toBe(false);

  const results = await new AxeBuilder({ page }).analyze();
  const severe = results.violations.filter(
    (v) => v.impact === 'serious' || v.impact === 'critical',
  );
  expect(
    severe,
    `Axe serious/critical violations on ${route}: ${JSON.stringify(severe.map((v) => v.id))}`,
  ).toEqual([]);
}

async function signInAs(page: Page, email: string) {
  const signOutBtn = page.locator('header.site-header button', { hasText: 'Sign out' });
  if ((await signOutBtn.count()) > 0 && (await signOutBtn.isVisible())) {
    await signOutBtn.click();
    await expect(page.locator('header.site-header')).toContainText('Viewing as Guest');
  }
  await page.goto('/access');
  await page.locator('#signin-email').fill(email);
  await page.locator('#signin-password').fill(DEMO_PASSWORD);
  await page.locator('#panel-signin button[type="submit"]').click();
  await expect(page.locator('header.site-header button', { hasText: 'Sign out' })).toBeVisible();
}

test.describe('Accessibility and responsive overflow checks', () => {
  test('Public routes have 0 serious/critical axe violations and no overflow at 320-1280px', async ({
    page,
  }) => {
    const publicRoutes = ['/', '/directory', '/opportunities', '/guidance', '/access'];
    for (const vp of VIEWPORTS) {
      await page.setViewportSize(vp);
      for (const route of publicRoutes) {
        await assertAccessibleAndNoOverflow(page, route);
      }
    }
  });

  test('Authenticated role routes (/me, /coordinator, /council) pass axe and overflow checks', async ({
    page,
  }) => {
    const roleRoutes: { email: string; route: string }[] = [
      { email: 'jun@demo.invalid', route: '/me' },
      { email: 'coord-a@demo.invalid', route: '/coordinator' },
      { email: 'council@demo.invalid', route: '/council' },
    ];

    for (const { email, route } of roleRoutes) {
      await page.setViewportSize({ width: 1280, height: 800 });
      await signInAs(page, email);
      for (const vp of [
        { width: 320, height: 568 },
        { width: 1280, height: 800 },
      ]) {
        await page.setViewportSize(vp);
        await assertAccessibleAndNoOverflow(page, route);
      }
    }
  });

  test('Mobile menu Escape closes and restores focus, and 200% CSS zoom causes no overflow', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 360, height: 740 });
    await page.goto('/');

    const menuToggle = page.locator('header.site-header button.menu-toggle');
    await expect(menuToggle).toBeVisible();
    await menuToggle.click();
    await expect(menuToggle).toHaveAttribute('aria-expanded', 'true');
    await expect(page.locator('#primary-nav')).toHaveClass(/is-open/);

    await page.keyboard.press('Escape');
    await expect(menuToggle).toHaveAttribute('aria-expanded', 'false');
    await expect(menuToggle).toBeFocused();

    // 200% text-size zoom approximation at desktop width
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.evaluate(() => {
      document.documentElement.style.fontSize = '200%';
    });
    const zoomOverflow = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth + 1,
    );
    expect(zoomOverflow).toBe(false);
  });
});
