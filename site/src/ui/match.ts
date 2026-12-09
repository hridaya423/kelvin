export function match(query: string, text: string): number | null {
  const q = query.toLowerCase().replace(/\s+/g, '');
  if (!q) return 0;
  const t = text.toLowerCase();

  let from = 0;
  let first = -1;
  for (const ch of q) {
    const at = t.indexOf(ch, from);
    if (at < 0) return null;
    if (first < 0) first = at;
    from = at + 1;
  }

  if (t.startsWith(q)) return 4000 - t.length;
  const initials = t.split(/[^a-z0-9]+/).map((w) => w[0] ?? '').join('');
  if (initials.startsWith(q)) return 3000 - t.length;
  const whole = t.indexOf(q);
  if (whole >= 0) return (/[a-z0-9]/.test(t[whole - 1]) ? 1500 : 2000) - whole;
  return 1000 - (from - first);
}
