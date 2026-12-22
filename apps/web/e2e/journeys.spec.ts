import { expect, test, type Page } from '@playwright/test';

const DEMO_PASSWORD = 'junto-demo-password-2026';
const WORKSHOP_OPP_ID = '55555555-5555-4555-8555-555555555501';

async function signOutIfSignedIn(page: Page) {
  const signOutBtn = page.locator('header.site-header button', { hasText: 'Sign out' });
  if ((await signOutBtn.count()) > 0 && (await signOutBtn.isVisible())) {
    await signOutBtn.click();
    await expect(page.locator('header.site-header')).toContainText('Viewing as Guest');
  }
}

async function signIn(page: Page, email: string, password = DEMO_PASSWORD) {
  await signOutIfSignedIn(page);
  await page.goto('/access');
  await page.locator('#signin-email').fill(email);
  await page.locator('#signin-password').fill(password);
  await page.locator('#panel-signin button[type="submit"]').click();
  await expect(page.locator('header.site-header button', { hasText: 'Sign out' })).toBeVisible();
}

test.describe('Full-stack JUNTO journeys', () => {
  test('Public discovery (P01-P06) and privacy allow-list boundary', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('heading', { level: 1, name: 'Creative Connect Zamboanga' })).toBeVisible();

    await page.goto('/directory');
    await expect(page.getByRole('heading', { level: 1, name: 'Creative directory' })).toBeVisible();
    await expect(page.getByText('Jun Reyes (fictional)')).toBeVisible();
    await expect(page.getByText('Rhea Santos (fictional)')).toHaveCount(0);

    await page.getByRole('link', { name: 'Jun Reyes (fictional)' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Jun Reyes (fictional)' })).toBeVisible();
    const profileText = await page.locator('main').innerText();
    expect(profileText).not.toContain('Junberto Reyes');
    expect(profileText).not.toContain('jun@demo.invalid');

    await page.goto('/opportunities');
    await expect(page.getByText('Community Craft Documentation Workshop (fictional)')).toBeVisible();
    await page.getByRole('link', { name: 'Community Craft Documentation Workshop (fictional)' }).click();
    await expect(
      page.getByRole('heading', { level: 1, name: 'Community Craft Documentation Workshop (fictional)' }),
    ).toBeVisible();

    await page.goto('/guidance');
    await expect(page.getByRole('heading', { level: 1, name: 'Support & guidance' })).toBeVisible();
    await expect(page.getByText('Showing 8 guidance notes')).toBeVisible();
    await page.getByRole('button', { name: 'Work and rights' }).click();
    await expect(page.getByText('for Work and rights')).toBeVisible();
  });

  test('Role boundaries block guests from protected routes', async ({ page }) => {
    for (const restricted of ['/me', '/coordinator', '/council']) {
      await page.goto(restricted);
      await expect(
        page.getByRole('heading', { level: 1, name: 'This page is not available for your current role' }),
      ).toBeVisible();
      await expect(page.locator('main')).toContainText(`Restricted route: ${restricted}`);
    }
  });

  test('Full creative -> council review -> private referral -> outcome journey', async ({ page }) => {
    const suffix = Date.now().toString().slice(-6);
    const creativeEmail = `e2e-creative-${suffix}@demo.invalid`;
    const creativeName = `E2E Artist ${suffix}`;
    const privateLegalName = `E2E Private Legal ${suffix}`;

    // 1. Creative signs up
    await page.goto('/access');
    await page.getByRole('tab', { name: 'Create account' }).click();
    await page.locator('#signup-display-name').fill(creativeName);
    await page.locator('#signup-email').fill(creativeEmail);
    await page.locator('#signup-password').fill(DEMO_PASSWORD);
    await page.locator('#panel-signup button[type="submit"]').click();
    await expect(page.locator('header.site-header button', { hasText: 'Sign out' })).toBeVisible();

    // 2. Complete 3-step intake (keeping public listing OFF)
    await page.goto('/apply');
    await page.locator('#intake-display-name').fill(creativeName);
    await page.locator('#intake-legal-name').fill(privateLegalName);
    await page.locator('#intake-followup-channel').fill(creativeEmail);
    await page.getByRole('button', { name: 'Continue to next step' }).click();

    await page.locator('#intake-domain').selectOption('Visual Arts');
    await page.locator('#intake-subsector').selectOption({ index: 1 });
    await page.locator('#intake-practice').fill('Watercolor zine illustration');
    await page.locator('#intake-skills').fill('watercolor, printmaking');
    await page.locator('#intake-location').fill('Demo District North (fictional)');
    await page.getByRole('button', { name: 'Continue to next step' }).click();

    await page.locator('#evidence-label-0').fill('Neighborhood zine sample');
    await page.locator('#evidence-summary-0').fill('Hand-illustrated community zine produced in 2026.');
    await page.getByRole('button', { name: 'Review & privacy choices' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Review, privacy choices & submit' })).toBeVisible();
    await page.locator('#review-ack-info').check();
    await expect(page.locator('#review-opt-in')).not.toBeChecked();
    await page.getByRole('button', { name: 'Submit application' }).click();

    // 3. Creative Home (C01) shows CCZ- reference and Received status
    await expect(page.getByRole('heading', { level: 1, name: 'My home' })).toBeVisible();
    await expect(page.locator('main')).toContainText('CCZ-');
    await expect(page.locator('main')).toContainText('Received by the council — reference shown');

    // 4. Council reviews & approves while creative stays private
    await signIn(page, 'council@demo.invalid');
    await page.goto('/council');
    await expect(page.getByRole('heading', { level: 2, name: 'Council overview' })).toBeVisible();

    await page.locator('#council-search').fill(creativeName);
    await page.getByRole('button', { name: 'Search' }).click();
    await page.getByRole('link', { name: new RegExp(creativeName) }).click();

    await page.getByRole('button', { name: 'Start review' }).click();
    await expect(page.getByText('Application moved to Under council review.')).toBeVisible();
    await page.getByRole('button', { name: 'Approve membership' }).click();
    await expect(page.getByText('Application verified.')).toBeVisible();

    // Private verified creative must NOT appear in public directory
    await page.goto('/directory');
    await expect(page.getByText(creativeName)).toHaveCount(0);

    // 5. Council invites the private verified creative on M05 Referral Tracker
    await page.goto(`/council/referrals/${WORKSHOP_OPP_ID}`);
    await expect(page.getByRole('heading', { level: 1, name: /Referral tracker/ })).toBeVisible();
    const candidateOption = page
      .locator('#m05-candidate option')
      .filter({ hasText: creativeName })
      .first();
    const candidateVal = await candidateOption.getAttribute('value');
    expect(candidateVal).toBeTruthy();
    await page.locator('#m05-candidate').selectOption(candidateVal!);
    await page.getByRole('button', { name: 'Send invitation' }).click();
    await expect(page.getByText('Invitation sent to creative.')).toBeVisible();

    // 6. Creative accepts the offer on C03
    await signIn(page, creativeEmail);
    await page.goto('/me/referrals');
    await expect(page.getByText('Place offered — please respond')).toBeVisible();
    await page.getByRole('button', { name: 'Accept offer' }).click();
    await expect(page.getByText('Accepted — waiting for council confirmation')).toBeVisible();

    // 7. Council confirms with practical instructions & records completed outcome
    await signIn(page, 'council@demo.invalid');
    await page.goto(`/council/referrals/${WORKSHOP_OPP_ID}`);
    const refCard = page.locator('.referral-list article', { hasText: creativeName });
    await refCard.locator('textarea').fill('Bring one sample artwork to Demo Site A at 9:00 AM.');
    await refCard.getByRole('button', { name: 'Confirm place' }).click();
    await expect(page.getByText('Place confirmed and practical instructions saved.')).toBeVisible();

    const confirmedCard = page.locator('.referral-list article', { hasText: creativeName });
    await confirmedCard.getByRole('button', { name: 'Attended / completed (support received)' }).click();
    await expect(page.getByText('Support outcome recorded.')).toBeVisible();

    // 8. Overview and Notifications reflect the activity
    await page.goto('/council');
    await expect(page.getByRole('heading', { level: 2, name: 'Council overview' })).toBeVisible();
    await expect(page.getByRole('heading', { level: 2, name: 'In-app notifications' })).toBeVisible();
    await expect(page.getByText('In-app example — no SMS or email is sent.')).toBeVisible();
  });

  test('Coordinator encrypted offline queue sync and logout wipe (F01)', async ({
    page,
    context,
  }) => {
    const suffix = Date.now().toString().slice(-6);
    const assistedName = `Offline Creative ${suffix}`;

    await signIn(page, 'coord-a@demo.invalid');
    await page.goto('/coordinator');
    await page.getByRole('button', { name: 'Start assisted intake' }).click();

    await page.locator('#intake-display-name').fill(assistedName);
    await page.locator('#intake-legal-name').fill(`Offline Legal ${suffix}`);
    await page.getByRole('button', { name: 'Continue to next step' }).click();

    await page.locator('#intake-domain').selectOption('Performing Arts');
    await page.locator('#intake-subsector').selectOption({ index: 1 });
    await page.locator('#intake-practice').fill('Community acoustic drumming');
    await page.locator('#intake-skills').fill('percussion');
    await page.locator('#intake-location').fill('Demo Site A Area (fictional)');
    await page.getByRole('button', { name: 'Continue to next step' }).click();

    await page.locator('#evidence-label-0').fill('Barangay stage performance');
    await page.locator('#evidence-summary-0').fill('Coordinator witnessed community rehearsal.');
    await page.getByRole('button', { name: 'Review & privacy choices' }).click();

    await page.locator('#review-ack-info').check();

    // Go offline and submit -> should enqueue locally as DEV-001
    await context.setOffline(true);
    await page.getByRole('button', { name: 'Submit application' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Coordinator workspace' })).toBeVisible();
    await expect(page.getByText(`DEV-001 · ${assistedName}`)).toBeVisible();
    await expect(page.getByText('Queued on this device — the council has not received it')).toBeVisible();

    // Go back online and sync
    await context.setOffline(false);
    await page.getByRole('button', { name: /Sync all/ }).click();
    await expect(page.getByText('Delivered to council')).toBeVisible();

    // Sign out must wipe local queue
    await signOutIfSignedIn(page);
    await signIn(page, 'coord-a@demo.invalid');
    await page.goto('/coordinator');
    await expect(page.getByText('No items queued on this device.')).toBeVisible();
  });

  test('Council admin site creation, audited CSV export, and creative PNG upload (M06/C02)', async ({
    page,
  }) => {
    const suffix = Date.now().toString().slice(-6);
    const siteCode = `E2E-${suffix}`;
    const siteName = `Demo Hub ${suffix} (fictional)`;

    // 1. Council creates a new community hub site on /council/admin and checks CSV export
    await signIn(page, 'council@demo.invalid');
    await page.goto('/council/admin');
    await expect(page.getByRole('heading', { level: 1, name: 'Community hub sites & staff' })).toBeVisible();

    await page.locator('#site-code').fill(siteCode);
    await page.locator('#site-name').fill(siteName);
    await page.getByRole('button', { name: 'Add site' }).click();
    await expect(page.locator('strong', { hasText: siteName })).toBeVisible();

    await page.goto('/council');
    const csvResp = await page.request.get('/api/v1/council/export/records.csv');
    expect(csvResp.status()).toBe(200);
    expect(csvResp.headers()['content-type']).toContain('text/csv');
    const csvBody = await csvResp.text();
    expect(csvBody).toContain('council_reference,display_name');

    // 2. Creative uploads a valid tiny 1x1 PNG on /me/profile and sees EXIF stripping feedback
    await signIn(page, 'jun@demo.invalid');
    await page.goto('/me/profile');
    await expect(page.getByRole('heading', { level: 1, name: 'Profile & privacy' })).toBeVisible();

    const tinyPng = Buffer.from(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
      'base64',
    );
    await page.locator('#c02-file-upload').setInputFiles({
      name: `sample-${suffix}.png`,
      mimeType: 'image/png',
      buffer: tinyPng,
    });
    await expect(page.getByText(/EXIF metadata stripped/)).toBeVisible();
  });
});
