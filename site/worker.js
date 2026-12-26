// Cloudflare sends a plain file whole, even when a browser asks for a piece of it.
// Safari does not play a video that way, so the videos are cut here.

/** The piece asked for, `null` for the whole file, or `undefined` when there is no such piece. */
export function piece(header, size) {
  const match = /^bytes=(\d*)-(\d*)$/.exec(header ?? '');
  if (!match || (!match[1] && !match[2])) return null;
  const [, from, to] = match;
  const start = from ? Number(from) : Math.max(0, size - Number(to));
  const end = from && to ? Math.min(Number(to), size - 1) : size - 1;
  if (from && to && Number(to) < start) return null;
  return start < size && start <= end ? { start, end } : undefined;
}

export default {
  async fetch(request, env) {
    const range = request.headers.get('Range');
    const headers = new Headers(request.headers);
    headers.delete('Range');
    const file = await env.ASSETS.fetch(new Request(request, { headers }));
    if (request.method !== 'GET' || file.status !== 200) return file;

    const answer = new Headers(file.headers);
    answer.set('Accept-Ranges', 'bytes');
    // With If-Range, the browser takes a piece only of the version that it already has.
    const known = request.headers.get('If-Range');
    if (!range || (known && known !== file.headers.get('ETag'))) return new Response(file.body, { headers: answer });

    const bytes = await file.arrayBuffer();
    const part = piece(range, bytes.byteLength);
    if (part === null) return new Response(bytes, { headers: answer });
    answer.delete('Content-Length');
    if (part === undefined) {
      answer.set('Content-Range', `bytes */${bytes.byteLength}`);
      return new Response(null, { status: 416, headers: answer });
    }
    answer.set('Content-Range', `bytes ${part.start}-${part.end}/${bytes.byteLength}`);
    return new Response(bytes.slice(part.start, part.end + 1), { status: 206, headers: answer });
  },
};
