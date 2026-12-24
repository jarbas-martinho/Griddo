import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

// What every browser has and jsdom does not. Nothing has a size there.
const nothing = () => undefined;
Element.prototype.scrollIntoView = nothing;
globalThis.ResizeObserver = class { observe = nothing; unobserve = nothing; disconnect = nothing; };
/** Everything that is watched is in sight from the start. */
globalThis.IntersectionObserver = class {
  readonly #tell: IntersectionObserverCallback;
  readonly root = null;
  readonly rootMargin = '';
  readonly scrollMargin = '';
  readonly thresholds = [];
  constructor(tell: IntersectionObserverCallback) { this.#tell = tell; }
  observe = (target: Element) => { this.#tell([{ isIntersecting: true, target } as IntersectionObserverEntry], this); };
  takeRecords = () => [];
  unobserve = nothing;
  disconnect = nothing;
};

afterEach(cleanup);
