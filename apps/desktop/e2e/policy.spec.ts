import { expect, test } from './support/test';

// Every other test fails when the policy refuses something. This one makes sure that they would notice.
test('the window has a strict policy, and what it refuses is seen', async ({ griddo, page, problems }) => {
  const [answer] = await Promise.all([page.waitForResponse((response) => new URL(response.url()).pathname === '/'), griddo.open()]);
  const policy = answer.headers()['content-security-policy'] ?? '';
  expect(policy).toContain("default-src 'none'");
  expect(policy).not.toContain('unsafe');
  expect(problems).toEqual([]);

  await page.evaluate(() => { document.body.setAttribute('style', 'color: red'); });
  await expect.poll(() => problems.splice(0).some((problem) => problem.startsWith('policy: style-src'))).toBe(true);
  // The browser writes the same refusal in the console.
  await expect.poll(() => problems.splice(0).length).toBe(0);
});
