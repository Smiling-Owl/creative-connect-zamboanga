import { expect, test, type Page } from '@playwright/test';

const DEMO_PASSWORD = 'junto-demo-password-2026';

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

async function signUpAndSubmitIntake(
  page: Page,
  opts: {
    email: string;
    displayName: string;
    legalName: string;
    location: string;
  },
) {
  await signOutIfSignedIn(page);
  await page.goto('/access');
  await page.getByRole('tab', { name: 'Create account' }).click();
  await page.locator('#signup-display-name').fill(opts.displayName);
  await page.locator('#signup-email').fill(opts.email);
  await page.locator('#signup-password').fill(DEMO_PASSWORD);
  await page.locator('#panel-signup button[type="submit"]').click();
  await expect(page.locator('header.site-header button', { hasText: 'Sign out' })).toBeVisible();

  await page.goto('/apply');
  await page.locator('#intake-display-name').fill(opts.displayName);
  await page.locator('#intake-legal-name').fill(opts.legalName);
  await page.locator('#intake-followup-channel').fill(opts.email);
  await page.getByRole('button', { name: 'Continue to next step' }).click();

  await page.locator('#intake-domain').selectOption('Visual Arts');
  await page.locator('#intake-subsector').selectOption({ index: 1 });
  await page.locator('#intake-practice').fill('Community mural painting');
  await page.locator('#intake-skills').fill('painting, illustration');
  await page.locator('#intake-location').fill(opts.location);
  await page.getByRole('button', { name: 'Continue to next step' }).click();

  await page.locator('#evidence-label-0').fill('Community sample');
  await page.locator('#evidence-summary-0').fill('Acrylic mural painted at neighborhood hall.');
  await page.getByRole('button', { name: 'Review & privacy choices' }).click();

  await page.locator('#review-ack-info').check();
  await page.getByRole('button', { name: 'Submit application' }).click();
  await expect(page.getByRole('heading', { level: 1, name: 'My home' })).toBeVisible();
}

test.describe('Milestone 3D exception-path and keyboard journeys', () => {
  test('Decline -> Human review -> Council reopen returns record to Under review', async ({
    page,
  }) => {
    const suffix = Date.now().toString().slice(-6);
    const email = `exc-decline-${suffix}@demo.invalid`;
    const name = `Decline Creative ${suffix}`;

    await signUpAndSubmitIntake(page, {
      email,
      displayName: name,
      legalName: `Decline Legal ${suffix}`,
      location: `Area Decline ${suffix}`,
    });

    // Council starts review and declines with reason
    await signIn(page, 'council@demo.invalid');
    await page.goto('/council');
    await page.locator('#council-search').fill(name);
    await page.getByRole('button', { name: 'Search' }).click();
    await page.getByRole('link', { name: new RegExp(name) }).click();

    await page.getByRole('button', { name: 'Start review' }).click();
    await expect(page.getByText('Application moved to Under council review.')).toBeVisible();

    await page.locator('#m02-decline-reason').fill('Work sample description needs clearer detail.');
    await page.getByRole('button', { name: 'Decline application' }).click();
    await expect(page.getByText('Application declined.')).toBeVisible();

    // Creative sees Declined and requests human review
    await signIn(page, email);
    await page.goto('/me');
    await expect(page.locator('main')).toContainText('Declined — see reason; you can request a human review');
    await page.locator('#human-review-reason').fill('Added context about my neighborhood mural.');
    await page.getByRole('button', { name: 'Request human review' }).click();
    await expect(page.getByText('Human review request submitted to the council.')).toBeVisible();

    // Council reopens review
    await signIn(page, 'council@demo.invalid');
    await page.goto('/council');
    await page.locator('#council-search').fill(name);
    await page.getByRole('button', { name: 'Search' }).click();
    await page.getByRole('link', { name: new RegExp(name) }).click();

    const caseTextarea = page.locator('textarea[id^="case-note-"]').first();
    await caseTextarea.fill('Reopening review after creative clarification.');
    await page.getByRole('button', { name: 'Reopen review' }).click();
    await expect(page.getByText('Case resolved.')).toBeVisible();
    await expect(page.locator('main')).toContainText('under review');
  });

  test('Duplicate warning & non-merging link resolution preserves separate history', async ({
    page,
  }) => {
    const suffix = Date.now().toString().slice(-6);
    const sharedName = `Dup Artist ${suffix}`;
    const sharedLoc = `Dup Barangay ${suffix}`;

    await signUpAndSubmitIntake(page, {
      email: `dup-a-${suffix}@demo.invalid`,
      displayName: sharedName,
      legalName: `Dup Legal A ${suffix}`,
      location: sharedLoc,
    });

    await signUpAndSubmitIntake(page, {
      email: `dup-b-${suffix}@demo.invalid`,
      displayName: sharedName,
      legalName: `Dup Legal B ${suffix}`,
      location: sharedLoc,
    });

    await signIn(page, 'council@demo.invalid');
    await page.goto('/council');
    await page.locator('#council-search').fill(sharedName);
    await page.getByRole('button', { name: 'Search' }).click();

    const cards = page.locator('li.queue-card', { hasText: sharedName });
    await expect(cards).toHaveCount(2);

    const primaryCard = cards.filter({ hasNotText: 'Possible duplicate — council must resolve' }).first();
    const dupCard = cards.filter({ hasText: 'Possible duplicate — council must resolve' }).first();

    const primaryHref = await primaryCard.locator('h2 a').getAttribute('href');
    const primaryId = primaryHref!.split('/').pop()!;

    // Open the duplicate record (which has duplicateFlag = true)
    await dupCard.locator('h2 a').click();
    await expect(page.getByText('Possible duplicate — council must resolve')).toBeVisible();

    await page.locator('input[name="dupRes"][value="link_to_existing"]').check();
    await page.locator('#m02-dup-target').fill(primaryId);
    await page.locator('#m02-dup-reason').fill('Same creative submitted twice; linking alias.');
    await page.getByRole('button', { name: 'Resolve duplicate flag' }).click();
    await expect(page.getByText('Duplicate flag resolved.')).toBeVisible();

    // Verify primary record shows separately stored linked duplicate history
    await page.goto(`/council/applications/${primaryId}`);
    await expect(
      page.getByRole('heading', { level: 2, name: 'Separately stored linked duplicate records' }),
    ).toBeVisible();
  });

  test('Capacity=1 limit and opportunity cancellation cascade', async ({ page }) => {
    const suffix = Date.now().toString().slice(-6);
    const oppTitle = `Capacity-1 Clinic ${suffix}`;

    await signIn(page, 'council@demo.invalid');
    await page.goto('/council/opportunities/new');
    await page.locator('#opp-title').fill(oppTitle);
    await page.locator('#opp-kind').fill('Clinic');
    await page.locator('#opp-provider').fill('Council Desk (fictional)');
    await page.locator('#opp-description').fill('Single-seat mentoring clinic.');
    await page.locator('#opp-eligibility').fill('Verified creatives');
    await page.locator('#opp-cost').fill('Free');
    await page.locator('#opp-capacity').fill('1');
    await page.locator('#opp-deadline').fill('2027-10-15');
    await page.locator('#opp-location').fill('Demo Site A (fictional)');
    await page.locator('#opp-owner').fill('Council Admin');
    await page.locator('#opp-next-step').fill('Confirm attendance');
    await page.locator('#opp-contact').fill('demo-contact@demo.invalid');
    await page.getByRole('button', { name: 'Save draft opportunity' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Opportunity management' })).toBeVisible();
    const oppCard = page.locator('li.opp-row', { hasText: oppTitle });
    await oppCard.getByRole('button', { name: 'Publish' }).click();
    await expect(page.getByText(`Published "${oppTitle}".`)).toBeVisible();

    // Open Referral Tracker and invite Jun Reyes (fictional)
    await oppCard.getByRole('link', { name: 'Referral tracker' }).click();
    const trackerUrl = page.url();
    const junOpt = page.locator('#m05-candidate option', { hasText: 'Jun Reyes (fictional)' }).first();
    const junVal = await junOpt.getAttribute('value');
    expect(junVal).toBeTruthy();
    await page.locator('#m05-candidate').selectOption(junVal!);
    await page.getByRole('button', { name: 'Send invitation' }).click();
    await expect(page.getByText('Invitation sent to creative.')).toBeVisible();

    // Jun accepts offer on C03
    await signIn(page, 'jun@demo.invalid');
    await page.goto('/me/referrals');
    const junRefCard = page.locator('li.ref-card', { hasText: oppTitle });
    await expect(junRefCard).toContainText('Place offered — please respond');
    await junRefCard.getByRole('button', { name: 'Accept offer' }).click();
    await expect(junRefCard).toContainText('Accepted — waiting for council confirmation');

    // Council confirms Jun -> capacity 1/1 (0 remaining)
    await signIn(page, 'council@demo.invalid');
    await page.goto(trackerUrl);
    const trackerCard = page.locator('.referral-list article', { hasText: 'Jun Reyes (fictional)' });
    await trackerCard.locator('textarea').fill('Bring portfolio sketchpad at 10:00 AM.');
    await trackerCard.getByRole('button', { name: 'Confirm place' }).click();
    await expect(page.getByText('Place confirmed and practical instructions saved.')).toBeVisible();
    await expect(page.locator('main')).toContainText('1 / 1');
    await expect(page.locator('main')).toContainText('0 remaining');

    // Council cancels opportunity -> cascades Jun's referral to Cancelled
    await page.goto('/council/opportunities');
    const cancelCard = page.locator('li.opp-row', { hasText: oppTitle });
    await cancelCard.getByRole('button', { name: 'Cancel opportunity' }).click();
    await cancelCard.locator('textarea').fill('Facilitator unavailable due to weather.');
    await cancelCard.getByRole('button', { name: 'Confirm cancellation' }).click();
    await expect(page.getByText(`Cancelled "${oppTitle}" and updated all active referrals.`)).toBeVisible();

    await signIn(page, 'jun@demo.invalid');
    await page.goto('/me/referrals');
    await expect(page.locator('li.ref-card', { hasText: oppTitle })).toContainText('Cancelled — see reason');
  });

  test('Staff invite -> accept in separate context -> remote session revocation', async ({
    page,
    browser,
  }) => {
    const suffix = Date.now().toString().slice(-6);
    const staffEmail = `staff-e2e-${suffix}@demo.invalid`;
    const staffName = `E2E Coord ${suffix}`;

    await signIn(page, 'council@demo.invalid');
    await page.goto('/council/admin');
    await page.locator('#invite-email').fill(staffEmail);
    await page.locator('#invite-display-name').fill(staffName);
    await page.locator('#invite-role').selectOption('coordinator');
    await page.getByRole('button', { name: 'Send staff invite' }).click();

    await expect(page.getByText('One-time staff invite token ready')).toBeVisible();
    const tokenText = await page.locator('.notice-success code').first().innerText();
    expect(tokenText.length).toBeGreaterThan(10);

    // Separate browser context accepts staff invite
    const staffContext = await browser.newContext();
    const staffPage = await staffContext.newPage();
    await staffPage.goto('/access');
    await staffPage.getByRole('tab', { name: 'Staff invite' }).click();
    await staffPage.locator('#staff-token').fill(tokenText.trim());
    await staffPage.locator('#staff-password').fill(DEMO_PASSWORD);
    await staffPage.getByRole('button', { name: 'Activate staff account' }).click();
    await expect(staffPage.getByRole('heading', { level: 1, name: 'Coordinator workspace' })).toBeVisible();

    // Council revokes all device sessions for that staff member
    await page.reload();
    const staffRow = page.locator('li.admin-row', { hasText: staffEmail });
    await staffRow.getByRole('button', { name: 'Revoke all device sessions' }).click();
    await expect(page.getByText(/Revoked 1 active session/)).toBeVisible();

    // Staff context /auth/me returns 401 and reloading /coordinator shows AccessDenied
    const meResp = await staffPage.request.get('/api/v1/auth/me');
    expect(meResp.status()).toBe(401);
    await staffPage.reload();
    await expect(
      staffPage.getByRole('heading', { level: 1, name: 'This page is not available for your current role' }),
    ).toBeVisible();
    await staffContext.close();
  });

  test('RA 10173 DSAR export, withdrawal anonymization, and Guidance CMS publish toggle', async ({
    page,
  }) => {
    const suffix = Date.now().toString().slice(-6);
    const email = `dsar-${suffix}@demo.invalid`;
    const name = `DSAR Creative ${suffix}`;

    await signUpAndSubmitIntake(page, {
      email,
      displayName: name,
      legalName: `DSAR Private Legal ${suffix}`,
      location: `DSAR Barangay ${suffix}`,
    });

    // DSAR JSON export excludes internalNotes
    const exportResp = await page.request.get('/api/v1/records/me/export');
    expect(exportResp.status()).toBe(200);
    const exportJson = await exportResp.json();
    expect(exportJson.record.displayName).toBe(name);
    expect('internalNotes' in exportJson.record).toBe(false);

    // Submit withdrawal request on C02
    await page.goto('/me/profile');
    await page.locator('#c02-withdrawal-reason').fill('Requesting full RA 10173 erasure.');
    await page.getByRole('button', { name: 'Submit withdrawal request' }).click();
    await expect(page.getByText(/Withdrawal request submitted/)).toBeVisible();

    // Council anonymizes the withdrawn record
    await signIn(page, 'council@demo.invalid');
    await page.goto('/council');
    await page.locator('#council-search').fill(name);
    await page.getByRole('button', { name: 'Search' }).click();
    await page.getByRole('link', { name: new RegExp(name) }).click();

    await page.locator('#m02-anonymize-reason').fill('Creative requested erasure under RA 10173.');
    await page.locator('#m02-anonymize-confirm').check();
    await page.getByRole('button', { name: 'Permanently anonymize record' }).click();
    await expect(page.getByText('Anonymized (RA 10173)')).toBeVisible();

    // Council Guidance CMS: draft hidden from /guidance, published visible on /guidance
    const guideTitle = `CMS Guide ${suffix}`;
    await page.goto('/council/guidance');
    await page.locator('#cms-title').fill(guideTitle);
    await page.locator('#cms-summary').fill('Draft summary for E2E verification.');
    await page.locator('#cms-points').fill('First guidance bullet point.');
    await page.locator('#cms-source').fill('Council E2E note');
    await page.locator('#cms-published').uncheck();
    await page.getByRole('button', { name: 'Create guidance card' }).click();
    await expect(page.getByText(`Created guidance card "${guideTitle}".`)).toBeVisible();

    await page.goto('/guidance');
    await expect(page.getByText(guideTitle)).toHaveCount(0);

    await page.goto('/council/guidance');
    const cmsRow = page.locator('li.cms-row', { hasText: guideTitle });
    await cmsRow.getByRole('button', { name: 'Publish' }).click();
    await expect(page.getByText(`Published "${guideTitle}" to public guidance.`)).toBeVisible();

    await page.goto('/guidance');
    await expect(page.getByText(guideTitle)).toBeVisible();

    // Clean up test guidance card so seeded 8-card count stays intact
    await page.goto('/council/guidance');
    const deleteRow = page.locator('li.cms-row', { hasText: guideTitle });
    await deleteRow.getByRole('button', { name: 'Delete' }).click();
    await deleteRow.getByRole('button', { name: 'Confirm delete' }).click();
    await expect(page.getByText(`Deleted guidance card "${guideTitle}".`)).toBeVisible();
  });

  test('Keyboard-only navigation on /access tabs and /guidance topic filters', async ({ page }) => {
    await signOutIfSignedIn(page);
    await page.goto('/access');
    const signInTab = page.getByRole('tab', { name: 'Sign in' });
    await signInTab.focus();
    await page.keyboard.press('Tab');
    const createTab = page.getByRole('tab', { name: 'Create account' });
    await expect(createTab).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(createTab).toHaveAttribute('aria-selected', 'true');
    await expect(page.getByRole('heading', { level: 2, name: 'Create a creative account' })).toBeVisible();

    await page.goto('/guidance');
    const workRightsBtn = page.getByRole('button', { name: 'Work and rights' });
    await workRightsBtn.focus();
    await page.keyboard.press('Space');
    await expect(workRightsBtn).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByText('for Work and rights')).toBeVisible();
  });
});
