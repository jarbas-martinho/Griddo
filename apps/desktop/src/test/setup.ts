import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

// What every browser has and jsdom does not. Nothing has a size there.
const nothing = () => undefined;
Element.prototype.scrollIntoView = nothing;
globalThis.ResizeObserver = class { observe = nothing; unobserve = nothing; disconnect = nothing; };

afterEach(cleanup);
