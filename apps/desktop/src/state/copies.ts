import { ask, type ServiceError } from '../service';
import type { Backup, BackupLook } from '../service/types';
import { showDraft } from './draft';
import { asSource, contentOf } from './files';
import { complain, toast } from './messages';
import { go } from './navigation';
import { get, patch, set, texts, WRITING, type Writing } from './store';
import { stopThinking } from './suggest';

/** How much a copy holds, for the texts. A shortcut to a site is one more app for who looks at the screen. */
export const amountOf = ({ contents }: Backup): { p: number; n: number } => ({ p: contents.screens, n: contents.apps + contents.webClips });

/** Finds out what a copy would give on the iPhone of now. */
export async function lookAt(id: string): Promise<void> {
  const isAsked = () => id in get().copies.looks;
  const keep = (look: BackupLook | ServiceError | null) => { patch('copies', ({ looks }) => ({ looks: { ...looks, [id]: look } })); };
  if (isAsked()) return;
  keep(null);
  const look = await ask({ type: 'lookAtBackup', id }).catch((problem: unknown) => problem as ServiceError);
  // When the iPhone changed in the meantime, this is about how it was.
  if (isAsked()) keep(look);
}

export async function pickCopy(id: string): Promise<void> {
  patch('copies', { picked: id });
  await lookAt(id);
}

/** Reads the list of copies again and shows the one picked before, or the newest. */
export async function openCopies(): Promise<void> {
  try {
    const view = await ask({ type: 'backups' });
    patch('copies', { view, problem: null });
    const { picked } = get().copies;
    const one = view.backups.find(({ id }) => id === picked) ?? view.backups[0];
    if (one) await pickCopy(one.id);
  } catch (problem) {
    patch('copies', { view: null, problem: problem as ServiceError });
  }
}

/** Shows a copy that has just come to the list. */
async function welcome(copy: Backup, said: string): Promise<void> {
  toast(said);
  patch('copies', { picked: copy.id });
  await openCopies();
}

export async function saveCopy(): Promise<void> {
  if (get().copies.saving) return;
  patch('copies', { saving: true });
  try {
    const copy = await ask({ type: 'saveBackup' });
    set(({ home }) => ({ home: home && { ...home, copy: home.copy ?? copy } }));
    await welcome(copy, texts().t('cp.saved'));
  } catch (problem) {
    complain(problem as ServiceError);
  } finally {
    patch('copies', { saving: false });
  }
}

/** What the core says about screens that it cannot read, which here is about the file and not about the iPhone. */
const NOT_A_COPY = ['core.invalidPlist', 'core.unexpectedFormat'];

/** Brings a copy that was made by this or by another program. */
export async function importCopy(file: File): Promise<void> {
  try {
    const copy = await ask({ type: 'importBackup', file: contentOf(await asSource(file)) });
    await welcome(copy, texts().t('cp.brought'));
  } catch (error) {
    const problem = error as ServiceError;
    if (NOT_A_COPY.includes(problem.code)) toast(texts().t('cp.notCopy'));
    else complain(problem);
  }
}

/** Takes a copy to the draft. Returns what it did to the draft, or `null` when it could not be done. */
async function toDraft(id: string): Promise<Pick<Writing, 'undoable' | 'replaces'> | null> {
  stopThinking();
  const before = get().home?.draft;
  try {
    const { draft } = await ask({ type: 'restore', id });
    patch('suggestion', { state: 'idle', before: null });
    showDraft(draft, { big: true });
    const undoable = JSON.stringify(before?.layout) !== JSON.stringify(draft.layout);
    return { undoable, replaces: undoable && (before?.changed ?? false) };
  } catch (problem) {
    complain(problem as ServiceError);
    return null;
  }
}

/** Takes a copy to the review, which is the only way to the iPhone. */
export async function restoreCopy(id: string): Promise<void> {
  const done = await toDraft(id);
  if (!done) return;
  patch('writing', ({ written }): Partial<Writing> => ({ ...WRITING, ...done, written, job: 'restore' }));
  go('write');
}

/** Shows the copy with the screens from before the last write. */
export function openCopyFromBefore(): void {
  const { before } = get().writing;
  if (before !== null) patch('copies', { picked: before });
  go('copies');
}

/** Leaves the copy in the draft, for the person to go on from there. */
export async function openInDraft(id: string): Promise<void> {
  if (await toDraft(id) !== null) go('screens');
}
