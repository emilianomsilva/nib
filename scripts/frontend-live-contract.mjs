#!/usr/bin/env node

import { readdir, readFile } from 'node:fs/promises';
import { join, relative } from 'node:path';

const root = new URL('../frontend/src/api/resources/', import.meta.url);
const sourceRoot = new URL('../frontend/src/', import.meta.url);
const base = (process.argv[2] || process.env.TOTH_API_BASE || 'http://127.0.0.1:8095').replace(/\/$/, '');

function canonicalPath(path) {
  return path
    .replace(/\$\{query\(.*\)\}/g, '')
    .split('?')[0]
    .replace(/\$\{[^}]+\}/g, '{}')
    .replace(/\{[^}]+\}/g, '{}');
}

function discoverCalls(source) {
  const calls = [];
  const pattern = /api\.(?:request(?:<[^>]*>)?|url)\(\s*([`'\"])(.*?)\1([\s\S]*?)(?=api\.|$)/g;
  for (const match of source.matchAll(pattern)) {
    const method = /method\s*:\s*['"]([A-Z]+)['"]/.exec(match[3])?.[1] || 'GET';
    calls.push({ method, path: canonicalPath(match[2]) });
  }
  return calls;
}

async function collectSourceFiles(dir, relativeDir = '') {
  const files = [];
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    const relativePath = relativeDir ? `${relativeDir}/${entry.name}` : entry.name;
    const child = new URL(`${entry.name}${entry.isDirectory() ? '/' : ''}`, dir);
    if (entry.isDirectory()) files.push(...await collectSourceFiles(child, relativePath));
    else if (/\.(svelte|ts)$/.test(entry.name)) files.push({ url: child, path: relativePath });
  }
  return files;
}

const files = (await readdir(root)).filter((file) => file.endsWith('.ts'));
const calls = [];
const declaredMethods = new Map();
for (const file of files) {
  const source = await readFile(new URL(file, root), 'utf8');
  for (const call of discoverCalls(source)) calls.push({ ...call, file });
  const methods = new Set();
  for (const match of source.matchAll(/^\s{4}([A-Za-z_$][\w$]*)\s*\(/gm)) methods.add(match[1]);
  declaredMethods.set(file.replace(/\.ts$/, ''), methods);
}

const uiFiles = await collectSourceFiles(sourceRoot);
const uiUsage = new Set();
for (const file of uiFiles) {
  if (file.path.startsWith('api/resources/')) continue;
  const source = await readFile(file.url, 'utf8');
  for (const match of source.matchAll(/\bapi\.([A-Za-z_$][\w$]*)\.([A-Za-z_$][\w$]*)\b/g)) {
    uiUsage.add(`${match[1]}.${match[2]}`);
  }
}
const uncalledMethods = [];
for (const [resource, methods] of declaredMethods) {
  for (const method of methods) {
    if (!uiUsage.has(`${resource}.${method}`)) uncalledMethods.push(`${resource}.${method}`);
  }
}
if (uncalledMethods.length > 0) {
  console.error(`Frontend resource methods without a UI caller: ${uncalledMethods.join(', ')}`);
  process.exitCode = 1;
}

const response = await fetch(`${base}/openapi.json`);
if (!response.ok) throw new Error(`OpenAPI request failed: HTTP ${response.status}`);
const spec = await response.json();
const operations = new Set();
for (const [path, methods] of Object.entries(spec.paths || {})) {
  for (const method of Object.keys(methods)) {
    if (/^(get|post|put|delete|patch|options|head)$/.test(method)) {
      operations.add(`${method.toUpperCase()} ${canonicalPath(path)}`);
    }
  }
}

const missing = calls.filter((call) => !operations.has(`${call.method} ${call.path}`));
if (missing.length > 0) {
  for (const call of missing) console.error(`Missing live OpenAPI operation: ${call.method} ${call.path} (${call.file})`);
  process.exitCode = 1;
} else if (uncalledMethods.length === 0) {
  console.log(`Frontend live contract passed: ${calls.length} resource calls and ${declaredMethods.size} resource modules matched served OpenAPI; all methods have UI callers (${relative(process.cwd(), new URL(root).pathname)})`);
}
