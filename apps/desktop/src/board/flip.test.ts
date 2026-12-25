import { beforeEach, expect, test } from 'vitest';
import { ABOUT, AI, layoutOf, SETTINGS } from '../test/fake';
import { open } from '../state/store';
import { capture, play } from './flip';

const layout = layoutOf([], ['mail']);
const draw = (...keys: string[]) => {
  document.body.innerHTML = `<div class="board">${keys.map((key) => `<button data-item="${key}">${key}</button>`).join('')}</div><button id="other">Other</button>`;
};
const focused = () => (document.activeElement as HTMLElement | null)?.dataset.item;

beforeEach(() => { open({ about: ABOUT, settings: SETTINGS, ai: AI }); });

test('what had the focus still has it after being drawn somewhere else', () => {
  draw('item:mail', 'folder:Play#1');
  document.querySelector<HTMLElement>('[data-item="folder:Play#1"]')?.focus();
  capture(layout);
  draw('folder:Play#1', 'item:mail');
  expect(focused()).toBeUndefined();
  play(layout);
  expect(focused()).toBe('folder:Play#1');
});

test('the focus is left alone when it is somewhere else', () => {
  draw('item:mail');
  document.querySelector<HTMLElement>('[data-item]')?.focus();
  capture(layout);
  draw('item:mail');
  document.getElementById('other')?.focus();
  play(layout);
  expect(document.activeElement?.id).toBe('other');

  document.getElementById('other')?.focus();
  capture(layout);
  draw('item:mail');
  play(layout);
  expect(focused()).toBeUndefined();
});
