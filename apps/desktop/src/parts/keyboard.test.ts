import { fireEvent } from '@testing-library/react';
import { afterEach, expect, test, vi } from 'vitest';
import { giveFocus, onKeyboard } from './keyboard';

afterEach(() => { document.body.replaceChildren(); });

test('a focus given by a script shows where it is to who is on the keyboard, and only to them', () => {
  const button = document.body.appendChild(document.createElement('button'));
  const focus = vi.spyOn(button, 'focus');
  fireEvent.keyDown(document.body, { key: 'ArrowRight' });
  giveFocus(button, { preventScroll: true });
  expect(focus).toHaveBeenLastCalledWith({ preventScroll: true, focusVisible: true });
  fireEvent.pointerDown(document.body);
  giveFocus(button, { preventScroll: true });
  expect(focus).toHaveBeenLastCalledWith({ preventScroll: true });
  expect(button).toHaveFocus();
});

test('an order with Ctrl or ⌘ says nothing about who is on the mouse', () => {
  fireEvent.pointerDown(document.body);
  fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true });
  fireEvent.keyDown(document.body, { key: 'z', metaKey: true });
  expect(onKeyboard()).toBe(false);
  fireEvent.keyDown(document.body, { key: 'Tab' });
  fireEvent.keyDown(document.body, { key: 'z', ctrlKey: true });
  expect(onKeyboard()).toBe(true);
});
