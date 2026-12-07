export interface NibIgnoreResult {
  files: File[];
  ignored: number;
  manifestError: string;
}

function wildcardMatch(text: string, pattern: string): boolean {
  const t = [...text];
  const p = [...pattern];
  let ti = 0;
  let pi = 0;
  let star: number | null = null;
  let starTi = 0;
  while (ti < t.length) {
    if (pi < p.length && (p[pi] === '?' || p[pi] === t[ti])) {
      ti += 1;
      pi += 1;
    } else if (pi < p.length && p[pi] === '*') {
      star = pi;
      starTi = ti;
      pi += 1;
    } else if (star !== null) {
      pi = star + 1;
      starTi += 1;
      ti = starTi;
    } else {
      return false;
    }
  }
  while (pi < p.length && p[pi] === '*') {
    pi += 1;
  }
  return pi === p.length;
}

function patternMatches(rel: string, pattern: string): boolean {
  const dirOnly = pattern.endsWith('/');
  const trimmed = pattern.replace(/\/+$/, '');
  if (trimmed.length === 0) return false;
  const anchored = trimmed.startsWith('/') || trimmed.includes('/');
  const core = trimmed.replace(/^\/+/, '');

  if (anchored) {
    if (dirOnly) {
      const segments = rel.split('/');
      for (let end = 1; end < segments.length; end += 1) {
        if (wildcardMatch(segments.slice(0, end).join('/'), core)) return true;
      }
      return false;
    }
    return wildcardMatch(rel, core);
  }

  if (dirOnly) {
    return rel.split('/').some((segment) => wildcardMatch(segment, core));
  }

  const base = rel.slice(rel.lastIndexOf('/') + 1);
  return wildcardMatch(rel, core) || wildcardMatch(base, core);
}

export function isIgnored(relPath: string, patterns: string[]): boolean {
  const normalized = relPath.replace(/^\/+/, '');
  let ignored = false;
  for (const raw of patterns) {
    const negate = raw.startsWith('!');
    const pattern = negate ? raw.slice(1) : raw;
    if (patternMatches(normalized, pattern)) {
      ignored = !negate;
    }
  }
  return ignored;
}

export function parseNibIgnore(content: string): string[] {
  const patterns: string[] = [];
  content.split(/\r?\n/).forEach((raw) => {
    const trimmed = raw.trim();
    if (trimmed.length === 0 || trimmed.startsWith('#') || trimmed.startsWith(';')) return;
    if (trimmed.startsWith('!')) {
      const body = trimmed.slice(1).trim();
      if (body.length > 0) patterns.push(`!${body}`);
      return;
    }
    if (trimmed.includes('..')) return;
    patterns.push(trimmed);
  });
  return patterns;
}

/**
 * Filter a browser folder upload (`webkitdirectory`) with a root
 * `.nib_ignore` manifest. The manifest itself is never returned.
 */
export async function filterFolderUpload(files: File[]): Promise<NibIgnoreResult> {
  const withPath = files.filter((file) => {
    const path = (file as File & { webkitRelativePath?: string }).webkitRelativePath;
    return path !== undefined && path !== '';
  });
  if (withPath.length === 0) {
    return { files, ignored: 0, manifestError: '' };
  }

  const first = withPath[0] as File & { webkitRelativePath?: string };
  const root = first.webkitRelativePath!.split('/')[0];
  const manifest = withPath.find((file) => {
    const rel = (file as File & { webkitRelativePath?: string }).webkitRelativePath;
    return rel === `${root}/.nib_ignore`;
  });

  if (!manifest) {
    return { files, ignored: 0, manifestError: '' };
  }

  let patterns: string[];
  try {
    patterns = parseNibIgnore(await manifest.text());
  } catch (error: unknown) {
    return { files, ignored: 0, manifestError: `Unreadable .nib_ignore: ${String(error)}` };
  }

  let ignored = 0;
  const kept: File[] = [];
  for (const file of withPath) {
    const rel = (file as File & { webkitRelativePath?: string }).webkitRelativePath;
    if (rel === `${root}/.nib_ignore`) continue;
    if (isIgnored(rel, patterns)) {
      ignored += 1;
      continue;
    }
    kept.push(file);
  }
  return { files: kept, ignored, manifestError: '' };
}
