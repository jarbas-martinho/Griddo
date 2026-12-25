import { crc32 } from 'node:zlib';

const PNG = 'data:image/png;base64,';

const bytesOf = (address: string): Buffer => {
  if (!address.startsWith(PNG)) throw new Error(`This is not a PNG: ${address.slice(0, 40)}`);
  return Buffer.from(address.slice(PNG.length), 'base64');
};

/** One dot, which is all that a made-up picture of the storage screen needs. */
export const DOT = bytesOf(`${PNG}iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==`);

/** Writes in a PNG what a camera or a program may leave there, beside what is seen. */
export function withNote(picture: Buffer, note: string): Buffer {
  const chunk = Buffer.from(`tEXtComment\0${note}`, 'latin1');
  const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
  length.writeUInt32BE(chunk.length - 4);
  sum.writeUInt32BE(crc32(chunk));
  // The last chunk of a PNG has no content and takes 12 bytes.
  return Buffer.concat([picture.subarray(0, -12), length, chunk, sum, picture.subarray(-12)]);
}

/** The width and the height, which a PNG tells at its start. */
export function sizeOf(address: string): [number, number] {
  const bytes = bytesOf(address);
  return [bytes.readUInt32BE(16), bytes.readUInt32BE(20)];
}

export const holds = (address: string, note: string): boolean => bytesOf(address).includes(note, 0, 'latin1');
