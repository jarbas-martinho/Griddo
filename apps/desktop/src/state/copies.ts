import { ask, type ServiceError } from '../service';
import type { Backup } from '../service/types';
import { showDraft } from './draft';
import { asSource, contentOf } from './files';
import { complain, toast } from './messages';
import { go } from './navigation';
import { get, patch, set, texts, WRITING, type Writing } from './store';
import { stopThinking } from './suggest';

/** Shows what a copy would give on the iPhone of now. */
export async function pickCopy(id: string): Promise<void> {
  patch('copies', { picked: id, problem: null });
  if (id in get().copies.looks) return;
  try {
    const look = await ask({ type: 'lookAtBackup', id });
    patch('copies', ({ looks }) => ({ looks: { ...looks, [id]: look } }));
  } catch (problem) {
    if (get().copies.picked === id) patch('copies', { problem: problem as ServiceError });
  }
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
    patch('copies', { problem: problem as ServiceError });
  }
}

/** Shows a copy that has just come to the list. */
async function welcome(copy: Backup, said: string): Promise<void> {
  toast(said);
  patch('copies', { picked: copy.id });
  await openCopies();
}

export async function saveCopy(): Promise<void> {
  try {
    const copy = await ask({ type: 'saveBackup' });
    set(({ home }) => ({ home: home && { ...home, copy: home.copy ?? copy } }));
    await welcome(copy, texts().t('cp.saved'));
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Brings a copy that was made by this or by another program. */
export async function importCopy(file: File): Promise<void> {
  try {
    const copy = await ask({ type: 'importBackup', file: contentOf(await asSource(file)) });
    await welcome(copy, texts().t('cp.brought'));
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Takes a copy to the draft. Returns whether the draft changed, or `null` when it could not be done. */
async function toDraft(id: string): Promise<boolean | null> {
  stopThinking();
  const before = get().home?.draft.layout;
  try {
    const { draft } = await ask({ type: 'restore', id });
    patch('suggestion', { state: 'idle', before: null });
    showDraft(draft, { big: true });
    return JSON.stringify(before) !== JSON.stringify(draft.layout);
  } catch (problem) {
    complain(problem as ServiceError);
    return null;
  }
}

/** Takes a copy to the review, which is the only way to the iPhone. */
export async function restoreCopy(id: string): Promise<void> {
  const changed = await toDraft(id);
  if (changed === null) return;
  patch('writing', ({ written }): Partial<Writing> => ({ ...WRITING, written, job: 'restore', undoable: changed }));
  go('write');
}

/** Shows the copy with the screens from before the last write. */
export function openCopyFromBefore(): void {
  const before = get().writing.result?.backup.id;
  if (before !== undefined) patch('copies', { picked: before });
  go('copies');
}

/** Leaves the copy in the draft, for the person to go on from there. */
export async function openInDraft(id: string): Promise<void> {
  if (await toDraft(id) !== null) go('screens');
}
