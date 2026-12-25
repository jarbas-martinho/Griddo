/** Enough for small letters to stay sharp. A PNG does not lose anything and has no use for it. */
const QUALITY = 0.9;

/**
 * Draws a picture again, no larger than asked, as a `data:` address. Nothing else that the file holds goes along, such
 * as the place where it was taken, so it is done with a small picture too. A kind that the system cannot write becomes
 * PNG.
 */
export async function redraw(file: File, longestSide: number): Promise<string> {
  const picture = await createImageBitmap(file);
  const scale = Math.min(1, longestSide / Math.max(picture.width, picture.height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(picture.width * scale));
  canvas.height = Math.max(1, Math.round(picture.height * scale));
  const context = canvas.getContext('2d');
  if (!context) throw new Error('there is nothing to draw on');
  context.imageSmoothingQuality = 'high';
  context.drawImage(picture, 0, 0, canvas.width, canvas.height);
  picture.close();
  return canvas.toDataURL(file.type, QUALITY);
}
