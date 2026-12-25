import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { AppIcon } from '../parts/app-icon';
import { Icon } from '../parts/icon';
import { giveFocus } from '../parts/keyboard';
import { says } from '../state/search';
import { useTexts } from '../state/store';

export interface Pickable {
  id: string;
  name: string;
  icon: string | null;
}

interface AppPickProps {
  /** The question that the apps answer. */
  label: string;
  picked: readonly Pickable[];
  /** What can still be added. */
  others: readonly Pickable[];
  onToggle: (id: string) => void;
  /** How many fit. */
  most?: number;
}

/** A few apps that answer a question, and a list to add more from. */
export function AppPick({ label, picked, others, onToggle, most = Infinity }: AppPickProps) {
  const { t, compare } = useTexts();
  const [open, setOpen] = useState(false);
  const [words, setWords] = useState('');
  const box = useRef<HTMLDivElement>(null);
  const room = picked.length < most;
  const found = others.filter(({ name }) => says(name, words)).sort((one, other) => compare(one.name, other.name));

  const close = () => {
    setOpen(false);
    setWords('');
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== 'Escape' || !open) return;
    event.stopPropagation();
    close();
    giveFocus(box.current?.querySelector<HTMLElement>('.pick-add'));
  };
  const now = picked.map(({ id }) => id).join();
  const used = useRef(false);
  const toggle = (id: string) => {
    used.current = true;
    onToggle(id);
  };
  // The button that was used is gone once the answer changes, and the next app must not leave with one more press of the key.
  useEffect(() => {
    if (!used.current) return;
    used.current = false;
    if (document.activeElement !== document.body) return;
    const find = (what: string) => box.current?.querySelector<HTMLElement>(what);
    giveFocus(find('.picker input') ?? find('.pick-add') ?? box.current);
  }, [now]);

  return (
    <div ref={box} role="group" aria-label={label} tabIndex={-1} className="app-pick" onKeyDown={onKeyDown}>
      <div className="picks">
        {picked.map(({ id, name, icon }) => (
          <button key={id} type="button" className="pick" title={name} aria-label={t('usage.pickA', { a: name })} onClick={() => { toggle(id); }}>
            <AppIcon id={icon} /><i><Icon name="minus" size={10} /></i>
          </button>
        ))}
        {room && (
          <button
            type="button" className="pick pick-add" aria-expanded={open} aria-label={t('usage.add')} title={t('usage.add')}
            onClick={() => { if (open) close(); else setOpen(true); }}
          >
            <Icon name={open ? 'x' : 'plus'} size={15} />
          </button>
        )}
      </div>
      {open && room && (
        <div className="picker">
          <input
            className="field" type="search" autoFocus placeholder={t('scr.find')} aria-label={t('scr.find')} value={words}
            onChange={(event) => { setWords(event.target.value); }}
          />
          <div>
            {found.map(({ id, name, icon }) => (
              <button key={id} type="button" onClick={() => { toggle(id); }}><AppIcon id={icon} /><span>{name}</span></button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
