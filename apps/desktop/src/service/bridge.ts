import type { Failure, Provider, ServiceEvent, ServiceRequest } from './types';

/** What takes the requests to the Rust side and brings its replies and its events. */
export interface Bridge {
  ask: (request: ServiceRequest) => Promise<unknown>;
  /** Returns what stops the events. */
  listen: (handler: (event: ServiceEvent) => void) => () => void;
  openKeyPage: (provider: Provider) => Promise<void>;
  openCopiesFolder: () => Promise<void>;
  /** The copies of the contacts of the open account. */
  openContactCopiesFolder: () => Promise<void>;
  /** The page of the Apple Account, where a password only for Griddo is made. */
  openPasswordPage: () => Promise<void>;
  /** Where a chat with Claude starts. Nothing goes along: the person pastes the request there. */
  openClaudePage: () => Promise<void>;
  /** Asks the person for the folder of the copies of the photos. Gives it, or `null` when they gave up. */
  chooseExportFolder: () => Promise<string | null>;
  /**
   * Hears that the person tried to close the window and it stayed, because something is being changed.
   * Returns what stops it. A browser does not have it.
   */
  onCloseRefused?: (handler: () => void) => () => void;
}

/** Why something could not be done. The code picks the text that the person reads. */
export class ServiceError extends Error {
  override readonly name = 'ServiceError';
  readonly code: string;
  /** Technical, in English. It may name apps and folders, so it goes to the screen and never to a log. */
  readonly detail: string;

  constructor({ code, detail }: Failure) {
    super(code);
    this.code = code;
    this.detail = detail;
  }
}

const isFailure = (value: unknown): value is Failure =>
  typeof value === 'object' && value !== null && 'code' in value && 'detail' in value
  && typeof value.code === 'string' && typeof value.detail === 'string';

/** Gives every problem the same shape, wherever it comes from. */
export function asServiceError(problem: unknown): ServiceError {
  if (problem instanceof ServiceError) return problem;
  if (isFailure(problem)) return new ServiceError(problem);
  const detail = problem instanceof Error ? problem.message : typeof problem === 'string' ? problem : '';
  return new ServiceError({ code: 'app.unreachable', detail });
}
