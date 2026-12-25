import { crc32, deflateSync } from 'node:zlib';

const PNG = 'data:image/png;base64,';

const bytesOf = (address: string): Buffer => {
  if (!address.startsWith(PNG)) throw new Error(`This is not a PNG: ${address.slice(0, 40)}`);
  return Buffer.from(address.slice(PNG.length), 'base64');
};

/** One dot, which is all that a made-up picture of the storage screen needs. */
export const DOT = bytesOf(`${PNG}iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==`);

/** One part of a PNG: how long it is, its name, what it has, and a sum to check them. */
function chunk(name: string, content: Buffer): Buffer {
  const named = Buffer.concat([Buffer.from(name, 'latin1'), content]);
  const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
  length.writeUInt32BE(content.length);
  sum.writeUInt32BE(crc32(named));
  return Buffer.concat([length, named, sum]);
}

/** A black picture. Taking one from the page is no way to have it: that writes a style, which the page refuses. */
export function blackOf(width: number, height: number): Buffer {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  // How many bits each dot has. The kind of picture that comes next is a zero: only grays.
  header.writeUInt8(8, 8);
  // One byte before each line tells how it is written.
  const dots = deflateSync(Buffer.alloc((1 + width) * height));
  return Buffer.concat([DOT.subarray(0, 8), chunk('IHDR', header), chunk('IDAT', dots), chunk('IEND', Buffer.alloc(0))]);
}

/** Writes in a PNG what a camera or a program may leave there, beside what is seen. */
export function withNote(picture: Buffer, note: string): Buffer {
  // The last chunk of a PNG has no content and takes 12 bytes.
  return Buffer.concat([picture.subarray(0, -12), chunk('tEXt', Buffer.from(`Comment\0${note}`, 'latin1')), picture.subarray(-12)]);
}

/** The width and the height, which a PNG tells at its start. */
export function sizeOf(address: string): [number, number] {
  const bytes = bytesOf(address);
  return [bytes.readUInt32BE(16), bytes.readUInt32BE(20)];
}

export const holds = (address: string, note: string): boolean => bytesOf(address).includes(note, 0, 'latin1');
