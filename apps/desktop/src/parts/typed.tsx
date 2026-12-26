import { useState } from 'react';
import { cx } from './cx';

interface TypedProps {
  label: string;
  value: string | number;
  unit?: string;
  className?: string;
  disabled?: boolean;
  onSave: (text: string) => void;
}

/** Something to type, kept when the person leaves the field or presses Enter. Escape gives up. */
export function Typed({ label, value, unit, className, disabled, onSave }: TypedProps) {
  const [text, setText] = useState<string | null>(null);
  const save = () => {
    const typed = text?.trim();
    if (typed !== undefined && typed !== String(value)) onSave(typed);
    setText(null);
  };
  return (
    <span className={cx('typed', className)}>
      <input
        className="field" type="text" aria-label={label} spellCheck={false} autoComplete="off" disabled={disabled} value={text ?? value} onBlur={save}
        onChange={(event) => { setText(event.target.value); }}
        onKeyDown={({ key }) => {
          if (key === 'Enter') save();
          if (key === 'Escape') setText(null);
        }}
      />
      {unit && <i>{unit}</i>}
    </span>
  );
}
