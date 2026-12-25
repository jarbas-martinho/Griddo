import { expect, type Page } from '@playwright/test';
import { keys } from './texts';

const USUAL = { width: 1280, height: 832 };
/** The window cannot be made smaller than this. */
const SMALLEST = { width: 940, height: 640 };

/** Runs inside the page: everything that is wrong in how it looks now, in words. */
function wrongLooks(textKeys: string[]): string[] {
  const wrong: string[] = [];
  const say = (what: string, element: Element) => {
    const name = element.classList.length ? `.${[...element.classList].join('.')}` : element.tagName.toLowerCase();
    wrong.push(`${what}: ${name} "${element.textContent.trim().slice(0, 60)}"`);
  };

  const titles = document.querySelectorAll('h1');
  if (titles.length !== 1) wrong.push(`${String(titles.length)} titles`);

  const page = document.documentElement;
  if (page.scrollWidth > page.clientWidth) wrong.push(`the page is ${String(page.scrollWidth - page.clientWidth)} px too wide`);
  if (page.scrollHeight > page.clientHeight) wrong.push(`the page is ${String(page.scrollHeight - page.clientHeight)} px too tall`);
  for (const box of document.querySelectorAll('.sheet-panel, .sp-body, .sp-foot, .side, .dialog, .dialog-body, .dialog-foot, .settings, .toolbar, .menu, .note')) {
    if (box.scrollWidth > box.clientWidth + 1) say(`${String(box.scrollWidth - box.clientWidth)} px too wide`, box);
  }

  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  while (walker.nextNode()) {
    const { currentNode: node } = walker;
    const { parentElement: parent } = node;
    if (!parent || !node.textContent?.trim() || parent.closest('.sr, [aria-hidden="true"]')) continue;
    range.selectNodeContents(node);
    const words = range.getBoundingClientRect();
    if (!words.width) continue;
    // How far the words go is only a matter of the first box that cuts them or lets them scroll, in each direction.
    let [across, down] = [true, true];
    for (let box: Element | null = parent; box && (across || down); box = box.parentElement) {
      const { overflowX, overflowY, textOverflow } = getComputedStyle(box);
      const { left, right, top, bottom } = box.getBoundingClientRect();
      const cuts = overflowX !== 'visible' || box.matches('button');
      // The board and the lists scroll, and a long name of an app ends in three dots on purpose.
      if (['auto', 'scroll'].includes(overflowX) || (cuts && textOverflow === 'ellipsis')) across = false;
      if (['auto', 'scroll'].includes(overflowY)) down = false;
      if ((across && cuts && (words.right > right + 1 || words.left < left - 1))
        || (down && overflowY !== 'visible' && (words.bottom > bottom + 2 || words.top < top - 2))) {
        say('cut', parent);
        break;
      }
    }
  }

  for (const box of document.querySelectorAll('.facts dd, .sp-foot button, .dialog-foot button')) {
    range.selectNodeContents(box);
    const lines = new Map<number, number>();
    for (const { top, width } of range.getClientRects()) lines.set(Math.round(top), (lines.get(Math.round(top)) ?? 0) + width);
    const widths = [...lines.entries()].sort(([one], [other]) => one - other).map(([, width]) => width);
    if (widths.length > 1 && (widths.at(-1) ?? 0) < Math.max(...widths) / 3) say('a word or a unit left alone on its line', box);
  }

  for (const box of document.querySelectorAll('.dialog, .menu, .toast, .selbar, .sp-foot button')) {
    const { left, right, top, bottom } = box.getBoundingClientRect();
    if (left < 0 || top < 0 || right > innerWidth || bottom > innerHeight) say('out of the window', box);
  }

  const text = document.body.innerText;
  const known = new Set(textKeys);
  for (const word of text.split(/\s+/)) if (known.has(word)) wrong.push(`a text key: ${word}`);
  for (const [hole] of text.matchAll(/\{\w+[|}]/g)) wrong.push(`a text without its value: ${hole}`);
  return wrong;
}

/** One wrong step does not hide the ones after it. */
const every = expect.configure({ soft: true });

/** Looks at the page as it is now, without changing the window. */
export async function looksRightHere(page: Page, where: string): Promise<void> {
  // On its way in, a dialog is smaller than it is.
  await page.waitForFunction(() => document.querySelector('.dialog')?.getAnimations().every(({ playState }) => playState !== 'running') ?? true);
  // The board measures itself after the window changes.
  await every.poll(() => page.evaluate(wrongLooks, keys), { message: `${where}, ${JSON.stringify(page.viewportSize())}`, timeout: 2_500 }).toEqual([]);
}

/** Changes the size of the window and waits until the page knows about it, or the old size would be the one looked at. */
async function resize(page: Page, size: { width: number; height: number }): Promise<void> {
  await page.setViewportSize(size);
  await page.waitForFunction(async (width) => {
    for (let frame = 0; frame < 3; frame += 1) await new Promise(requestAnimationFrame);
    return innerWidth === width;
  }, size.width);
}

export const makeSmallest = (page: Page): Promise<void> => resize(page, SMALLEST);

/** Does the same in each size of the window, and leaves the usual one. */
export async function inEachSize(page: Page, work: () => Promise<void>): Promise<void> {
  for (const size of [SMALLEST, USUAL]) {
    await resize(page, size);
    await work();
  }
}
