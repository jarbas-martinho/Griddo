import { afterEach, expect, test } from 'vitest';
import { onBrowserMenu } from './clicks';

afterEach(() => { getSelection()?.removeAllRanges(); });

/** Asks for a menu there, and tells whether the browser would open its own. */
function opens(selector: string): boolean {
  document.body.innerHTML = '<main><p>Tela 1</p><label>Nome <input value="Trabalho"></label><textarea></textarea></main>';
  const place = document.querySelector(selector);
  if (selector === 'p' && place) getSelection()?.selectAllChildren(place);
  const asked = new MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  place?.dispatchEvent(asked);
  return !asked.defaultPrevented;
}

test('the menu of the browser only opens where there is text to copy or to paste', () => {
  document.addEventListener('contextmenu', onBrowserMenu);
  expect(['main', 'label', 'input', 'textarea', 'p'].filter(opens)).toEqual(['input', 'textarea', 'p']);
  document.removeEventListener('contextmenu', onBrowserMenu);
});
