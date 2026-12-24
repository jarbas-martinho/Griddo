/** Reads a file as a `data:` address, which a picture can show. */
export const asSource = (file: File): Promise<string> => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onload = () => { resolve(typeof reader.result === 'string' ? reader.result : ''); };
  reader.onerror = () => { reject(reader.error ?? new Error('the file could not be read')); };
  reader.readAsDataURL(file);
});

/** What goes to the Rust side: the content alone, in base64. */
export const contentOf = (source: string): string => source.slice(source.indexOf(',') + 1);
