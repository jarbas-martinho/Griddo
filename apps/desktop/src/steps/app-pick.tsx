import { type KeyboardEvent, useRef, useState } from 'react';
import { AppIcon } from '../parts/app-icon';
import { Icon } from '../parts/icon';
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
    box.current?.querySelector<HTMLElement>('.pick-add')?.focus();
  };
  const remove = (id: string) => {
    onToggle(id);
    // The button that was used is gone, and the next app must not leave with one more press of the key.
    box.current?.querySelector<HTMLElement>('.pick-add')?.focus();
  };

  return (
    <div ref={box} role="group" aria-label={label} className="app-pick" onKeyDown={onKeyDown}>
      <div className="picks">
        {picked.map(({ id, name, icon }) => (
          <button key={id} type="button" className="pick" title={name} aria-label={t('usage.pickA', { a: name })} onClick={() => { remove(id); }}>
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
              <button key={id} type="button" onClick={() => { onToggle(id); }}><AppIcon id={icon} /><span>{name}</span></button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
