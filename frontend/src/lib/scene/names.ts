/** Readable piece name from a kind: "KstCurveCatch" becomes "SkyTrax curve catch". */
export function pieceLabel(kind: string): string {
  const skytrax = kind.startsWith('Kst');
  const words = kind
    .replace(/^Kst/, '')
    .replace(/([a-z])([A-Z0-9])/g, '$1 $2')
    .replace(/([0-9])([A-Z])/g, '$1 $2')
    .toLowerCase();
  if (skytrax) return `SkyTrax ${words}`;
  return words.charAt(0).toUpperCase() + words.slice(1);
}
