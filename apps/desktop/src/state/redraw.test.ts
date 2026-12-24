import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { redraw } from './redraw';

// jsdom draws nothing. This is about what the canvas is told, and not about what comes out of it.
const close = vi.fn();
const drawImage = vi.fn();
const toDataURL = vi.fn();
let size: { width: number; height: number };

beforeEach(() => {
  vi.stubGlobal('createImageBitmap', vi.fn(() => Promise.resolve({ ...size, close })));
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ drawImage } as unknown as RenderingContext & GPUCanvasContext);
  vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockImplementation(function draw(this: HTMLCanvasElement, type, quality) {
    toDataURL(this.width, this.height, type, quality);
    return `data:${type};base64,AQID`;
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

const file = (type: string) => new File([new Uint8Array([9])], 'one', { type });

test.each([
  [{ width: 1290, height: 2796 }, 1600, [738, 1600]],
  [{ width: 4000, height: 3000 }, 800, [800, 600]],
  [{ width: 600, height: 300 }, 1600, [600, 300]],
  [{ width: 10_000, height: 1 }, 800, [800, 1]],
])('a picture of %o with at most %i pixels on a side becomes one of %o', async (picture, longestSide, [width, height]) => {
  size = picture;
  await redraw(file('image/png'), longestSide);
  expect(drawImage).toHaveBeenCalledExactlyOnceWith(expect.objectContaining(picture), 0, 0, width, height);
  expect(toDataURL).toHaveBeenCalledExactlyOnceWith(width, height, 'image/png', expect.any(Number));
  expect(close).toHaveBeenCalledOnce();
});

test.each(['image/png', 'image/jpeg', 'image/webp'])('%s stays of the same kind, and what goes is what was drawn', async (type) => {
  size = { width: 10, height: 10 };
  expect(await redraw(file(type), 1600)).toBe(`data:${type};base64,AQID`);
});

test('a file that is not a picture is refused', async () => {
  vi.stubGlobal('createImageBitmap', () => Promise.reject(new DOMException('no', 'InvalidStateError')));
  await expect(redraw(file('image/png'), 1600)).rejects.toThrow();
});
