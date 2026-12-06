/**
 * Offers `blob` as a file to save. The object URL is revoked only after the
 * click has been handled, since some browsers read it asynchronously.
 */
export function saveBlob(blob: Blob, name: string) {
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}
