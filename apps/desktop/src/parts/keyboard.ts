let typing = false;
addEventListener('keydown', ({ ctrlKey, metaKey }) => { if (!ctrlKey && !metaKey) typing = true; }, true);
addEventListener('pointerdown', () => { typing = false; }, true);

/** Whether the person is on the keyboard, and not on the mouse. An order like Ctrl+Z is for both. */
export const onKeyboard = (): boolean => typing;

/** Takes the focus to an element, and shows it to who is on the keyboard. After a click, WebKit only does it when asked. */
export function giveFocus(element: HTMLElement | null | undefined, options?: FocusOptions): void {
  element?.focus(typing ? { ...options, focusVisible: true } : options);
}
