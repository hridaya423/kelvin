import { REPO } from './dom';
import type { OS_ICONS } from './os-icons';

export type Os = keyof typeof OS_ICONS;

export interface Release {
  stars: number | null;
}

const API = 'https://api.github.com/repos/hridaya423/kelvin';
const KEY = 'kelvin:repo';
const HOUR = 3_600_000;

export function detectOs(): Os | null {
  const nav = navigator as Navigator & { userAgentData?: { platform?: string } };
  const ua = `${nav.userAgentData?.platform ?? ''} ${navigator.userAgent}`.toLowerCase();
  if (/android|iphone|ipad|ipod|cros/.test(ua)) return null;
  if (ua.includes('win')) return 'windows';
  // Forced by Apple: iPadOS Safari sends the user agent of a Mac.
  if (ua.includes('mac')) return navigator.maxTouchPoints > 1 ? null : 'macos';
  if (ua.includes('linux') || ua.includes('x11')) return 'linux';
  return null;
}

export const downloadUrl = (file: string): string =>
  `${REPO}/releases/download/v${import.meta.env.VITE_KELVIN_VERSION}/${file}`;

async function load(): Promise<Release | null> {
  try {
    const hit = JSON.parse(sessionStorage.getItem(KEY) ?? 'null') as { at: number; data: Release | null } | null;
    if (hit && Date.now() - hit.at < HOUR) return hit.data;
  } catch {}

  const res = await fetch(API, { signal: AbortSignal.timeout(4000), headers: { accept: 'application/vnd.github+json' } });
  if (!res.ok && res.status !== 404) return null;
  const data: Release | null = res.ok
    ? { stars: ((await res.json()) as { stargazers_count?: number }).stargazers_count ?? null }
    : null;
  try {
    sessionStorage.setItem(KEY, JSON.stringify({ at: Date.now(), data }));
  } catch {}
  return data;
}

let shared: Promise<Release | null> | undefined;

export function release(): Promise<Release | null> {
  shared ??= load().catch(() => null);
  return shared;
}
