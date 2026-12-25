import { Fragment, type ReactNode, useId, useState } from 'react';
import { cx } from './cx';
import { Icon, type IconName } from './icon';

interface NoteProps {
  icon?: IconName;
  tone?: 'plain' | 'ok' | 'warn' | 'danger';
  title?: string;
  /** It tells what came of something that the person asked for, and comes into view by itself. */
  isAnswer?: boolean;
  children?: ReactNode;
}

const comeIntoView = (note: HTMLElement | null) => { note?.scrollIntoView({ block: 'nearest' }); };

export const Note = ({ icon = 'info', tone = 'plain', title, isAnswer = false, children }: NoteProps) => (
  <div ref={isAnswer ? comeIntoView : undefined} className={`note note-${tone}`}>
    <Icon name={icon} size={17} />
    <div>{title && <strong>{title}</strong>}{children}</div>
  </div>
);

/** A part of a sheet, with a name of its own. */
export function Section({ title, className, children }: { title: string; className?: string; children: ReactNode }) {
  const id = useId();
  return <section className={className} aria-labelledby={id}><h2 id={id} className="h-s">{title}</h2>{children}</section>;
}

/** Something that most people do not need to read. */
export function Details({ title, children, startOpen = false }: { title: string; children: ReactNode; startOpen?: boolean }) {
  const [open, setOpen] = useState(startOpen);
  return (
    <div className={cx('details', open && 'is-open')}>
      <button type="button" aria-expanded={open} onClick={() => { setOpen(!open); }}><span>{title}</span><Icon name="caret-down" size={14} /></button>
      {open && <div className="details-body">{children}</div>}
    </div>
  );
}

/** A way through the menus of the iPhone, such as "Settings > General". */
export const PathLine = ({ text }: { text: string }) => (
  <span className="path">
    {text.split(' > ').map((part, index) => (
      <Fragment key={part}>
        {index > 0 && <><span className="sr">,</span>{' '}</>}
        <span>{index > 0 && <Icon name="caret-right" size={11} />}{part}</span>
      </Fragment>
    ))}
  </span>
);

interface SheetProps {
  /** The name of the step. */
  label: string;
  title: string;
  lead?: ReactNode;
  children?: ReactNode;
  /** What to do next. The main button comes first. */
  foot?: ReactNode;
}

/** The sheet at the right, where the person reads and decides. */
export const Sheet = ({ label, title, lead, children, foot }: SheetProps) => (
  <aside className="sheet-panel" aria-label={label}>
    <div className="sp-body">
      <h1 tabIndex={-1}>{title}</h1>
      {lead && <p className="lead">{lead}</p>}
      {children}
    </div>
    {foot && <div className="sp-foot">{foot}</div>}
  </aside>
);
