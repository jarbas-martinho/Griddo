import { asServiceError, type Bridge } from './bridge';
import type { Provider, Replies, ServiceEvent, ServiceRequest } from './types';

export { ServiceError } from './bridge';

let bridge: Bridge | undefined;

/** Chooses who answers. It happens once, before the first request. */
export function connectBridge(chosen: Bridge): void {
  bridge = chosen;
}

function connected(): Bridge {
  if (!bridge) throw new Error('connectBridge was not called');
  return bridge;
}

/** Asks for something. What goes wrong comes as a `ServiceError`. */
export async function ask<R extends ServiceRequest>(request: R): Promise<Replies[R['type']]> {
  try {
    return (await connected().ask(request)) as Replies[R['type']];
  } catch (problem) {
    throw asServiceError(problem);
  }
}

/** Hears what is being done during a write or a removal. Returns what stops it. */
export const listen = (handler: (event: ServiceEvent) => void): (() => void) => connected().listen(handler);

/** Hears that the window did not close because something is being changed. Returns what stops it. */
export const onCloseRefused = (handler: () => void): (() => void) =>
  connected().onCloseRefused?.(handler) ?? (() => undefined);

/** Opens the page where a provider gives keys. */
export async function openKeyPage(provider: Provider): Promise<void> {
  try {
    await connected().openKeyPage(provider);
  } catch (problem) {
    throw asServiceError(problem);
  }
}

/** Shows the folder with the copies in the file manager. */
export async function openCopiesFolder(): Promise<void> {
  try {
    await connected().openCopiesFolder();
  } catch (problem) {
    throw asServiceError(problem);
  }
}

/** The same for the copies of the contacts of the open account. */
export async function openContactCopiesFolder(): Promise<void> {
  try {
    await connected().openContactCopiesFolder();
  } catch (problem) {
    throw asServiceError(problem);
  }
}

/** Opens the page where the person makes a password only for Griddo. */
export async function openPasswordPage(): Promise<void> {
  try {
    await connected().openPasswordPage();
  } catch (problem) {
    throw asServiceError(problem);
  }
}

/** Opens the page where the person starts a chat with Claude. */
export async function openClaudePage(): Promise<void> {
  try {
    await connected().openClaudePage();
  } catch (problem) {
    throw asServiceError(problem);
  }
}

/** Lets the person pick the folder that gets the copies of the photos. */
export async function chooseExportFolder(): Promise<string | null> {
  try {
    return await connected().chooseExportFolder();
  } catch (problem) {
    throw asServiceError(problem);
  }
}
