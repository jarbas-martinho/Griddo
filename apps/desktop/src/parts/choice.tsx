import type { KeyboardEvent, ReactNode } from 'react';
import { cx } from './cx';
import { Icon } from './icon';
import { giveFocus } from './keyboard';

type Options<T> = readonly (readonly [T, string])[];

const STEPS: Partial<Record<string, number>> = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 };

/** Walks through a group of radio buttons with the arrows, as a list of native ones does. */
export function walk<T>(event: KeyboardEvent<HTMLElement>, options: readonly T[], value: T, onPick: (value: T) => void): void {
  const step = STEPS[event.key];
  if (step === undefined) return;
  event.preventDefault();
  const next = (options.indexOf(value) + step + options.length) % options.length;
  const chosen = options[next];
  if (chosen === undefined) return;
  onPick(chosen);
  giveFocus(event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]')[next]);
}

interface ChoiceProps<T> {
  label: string;
  value: T;
  options: readonly (readonly [T, ReactNode])[];
  onPick: (value: T) => void;
  className?: string;
}

/** One of a few options, all in sight. */
export function Choice<T extends string>({ label, value, options, onPick, className }: ChoiceProps<T>) {
  const values = options.map(([option]) => option);
  return (
    <div className={cx('seg', className)} role="radiogroup" aria-label={label} onKeyDown={(event) => { walk(event, values, value, onPick); }}>
      {options.map(([option, text]) => (
        <button
          key={option} type="button" role="radio" aria-checked={option === value} tabIndex={option === value ? 0 : -1}
          className={option === value ? 'is-on' : ''} onClick={() => { onPick(option); }}
        >
          {text}
        </button>
      ))}
    </div>
  );
}

interface CheckProps {
  on: boolean;
  onChange: (on: boolean) => void;
  /** For a box that stands for a group of which only some are checked. */
  mixed?: boolean;
  /** Its name, when there is no text next to it. */
  label?: string;
  disabled?: boolean;
  children?: ReactNode;
  className?: string;
}

export function Check({ on, onChange, mixed = false, label, disabled, children, className }: CheckProps) {
  return (
    <label className={cx('check', className)}>
      <input
        type="checkbox" checked={on} disabled={disabled} aria-label={label} onChange={(event) => { onChange(event.target.checked); }}
        ref={(input) => { if (input) input.indeterminate = mixed; }}
      />
      <span className="check-box"><Icon name={mixed ? 'minus' : 'check'} size={13} /></span>
      {children && <span className="check-text">{children}</span>}
    </label>
  );
}

export const Switch = ({ on, onChange, label }: { on: boolean; onChange: (on: boolean) => void; label: string }) => (
  <button type="button" role="switch" aria-checked={on} aria-label={label} className="switch" onClick={() => { onChange(!on); }}><span /></button>
);

interface SelectProps<T> {
  label: string;
  value: T;
  options: Options<T>;
  onPick: (value: T) => void;
  disabled?: boolean;
  className?: string;
}

/** One of many options, in a list of the system. */
export function Select<T extends string | number>({ label, value, options, onPick, disabled, className }: SelectProps<T>) {
  const pick = (text: string) => {
    const found = options.find(([option]) => String(option) === text);
    if (found) onPick(found[0]);
  };
  return (
    <span className={cx('select', className)}>
      <select aria-label={label} value={value} disabled={disabled} onChange={(event) => { pick(event.target.value); }}>
        {options.map(([option, text]) => <option key={option} value={option}>{text}</option>)}
      </select>
      <Icon name="caret-down" size={13} />
    </span>
  );
}
