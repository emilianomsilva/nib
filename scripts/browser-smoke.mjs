#!/usr/bin/env node

import { spawn } from 'node:child_process';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const base = (process.argv[2] || 'http://127.0.0.1:8080').replace(/\/$/, '');
const debugPort = Number(process.env.TOTH_BROWSER_DEBUG_PORT || 9229);
const profile = await mkdtemp(join(tmpdir(), 'toth-browser-'));
const chrome = spawn(process.env.CHROME_BIN || 'google-chrome', [
  '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
  `--remote-debugging-port=${debugPort}`, `--user-data-dir=${profile}`, 'about:blank'
], { stdio: 'ignore' });

let socket;
let nextId = 1;
const pending = new Map();

function closeBrowser() {
  if (socket && socket.readyState === WebSocket.OPEN) socket.close();
  chrome.kill('SIGKILL');
  return rm(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
}

async function waitForDebugEndpoint() {
  for (let attempt = 0; attempt < 40; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${debugPort}/json/list`);
      const targets = await response.json();
      const page = targets.find((target) => target.type === 'page');
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      // Chrome is still starting.
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error('Chrome DevTools endpoint did not become ready');
}

function command(method, params = {}) {
  const id = nextId++;
  socket.send(JSON.stringify({ id, method, params }));
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
}

try {
  const wsUrl = await waitForDebugEndpoint();
  socket = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true });
    socket.addEventListener('error', reject, { once: true });
  });
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (!message.id || !pending.has(message.id)) return;
    const request = pending.get(message.id);
    pending.delete(message.id);
    if (message.error) request.reject(new Error(message.error.message));
    else request.resolve(message.result);
  });

  await command('Page.enable');
  await command('Runtime.enable');
  await command('Page.navigate', { url: base });
  await new Promise((resolve) => setTimeout(resolve, 750));

  const expression = `
    (async () => {
      const root = document.querySelector('#app');
      if (!root) throw new Error('Svelte application root is missing');
      const healthResponse = await fetch('/api/health');
      if (!healthResponse.ok) throw new Error('same-origin health request failed');
      const health = await healthResponse.json();
      const content = 'Browser Multipart Smoke Document\\nAuthor: Browser Smoke Suite\\nThe browser path is live.';
      const documentForm = new FormData();
      documentForm.append('file', new File([content], 'browser-smoke.txt', { type: 'text/plain' }));
      const ingestResponse = await fetch('/api/ingest', { method: 'POST', body: documentForm });
      if (!ingestResponse.ok) throw new Error('browser multipart ingest failed: HTTP ' + ingestResponse.status);
      const ingest = await ingestResponse.json();
      const chunksResponse = await fetch('/api/items/' + ingest.item_id + '/chunks');
      if (!chunksResponse.ok) throw new Error('browser chunk request failed');
      const chunks = await chunksResponse.json();
      if (!chunks.chunks || chunks.chunks.length === 0) throw new Error('browser ingest returned no chunks');
      const browseResponse = await fetch('/api/items/page?after=0&limit=20');
      if (!browseResponse.ok) throw new Error('browser bounded browse request failed');
      const browse = await browseResponse.json();
      if (!browse.items || !browse.items.some((item) => item.id === ingest.item_id)) throw new Error('browser browse did not include ingested item');
      const itemResponse = await fetch('/api/items/' + ingest.item_id);
      const item = await itemResponse.json();
      const metadataResponse = await fetch('/api/items/' + ingest.item_id + '/metadata');
      const metadata = await metadataResponse.json();
      const updateResponse = await fetch('/api/items/' + ingest.item_id + '/metadata', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json', 'If-Match': String(item.version) },
        body: JSON.stringify({ metadata, expected_version: item.version })
      });
      if (!updateResponse.ok) throw new Error('browser metadata update failed: HTTP ' + updateResponse.status);
      const conflictResponse = await fetch('/api/items/' + ingest.item_id + '/metadata', {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json', 'If-Match': String(item.version) },
        body: JSON.stringify({ metadata, expected_version: item.version })
      });
      if (conflictResponse.status !== 409) throw new Error('browser stale metadata update did not return conflict');
      const searchResponse = await fetch('/api/search', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ query: 'browser multipart', scope: 'both' })
      });
      if (!searchResponse.ok) throw new Error('browser search request failed');
      const search = await searchResponse.json();
      if (!search.matches || !search.matches.some((match) => match.item_id === ingest.item_id)) throw new Error('browser search did not find ingested text');
      const attachmentForm = new FormData();
      attachmentForm.append('file', new File(['browser attachment'], 'browser-attachment.txt', { type: 'text/plain' }));
      const attachmentResponse = await fetch('/api/items/' + ingest.item_id + '/attachments', { method: 'POST', body: attachmentForm });
      if (!attachmentResponse.ok) throw new Error('browser attachment upload failed: HTTP ' + attachmentResponse.status);
      const attachment = await attachmentResponse.json();
      const openedResponse = await fetch('/api/attachments/' + attachment.attachment.id + '/file');
      if (!openedResponse.ok || (await openedResponse.text()) !== 'browser attachment') throw new Error('browser attachment open failed');
      const jobsResponse = await fetch('/api/jobs');
      if (!jobsResponse.ok) throw new Error('browser job status request failed');
      const jobs = await jobsResponse.json();
      const job = jobs.find((candidate) => candidate.id === ingest.job_id);
      if (!job || job.status !== 'done') throw new Error('browser ingest job did not reach a visible done state');
      return { health: health.status, itemId: ingest.item_id, chunks: chunks.chunks.length, searchMatches: search.matches.length, conflict: conflictResponse.status, job: job.status, ui: root.tagName };
    })()
  `;
  const result = await command('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || 'browser smoke evaluation failed');
  console.log(`Browser smoke passed: ${JSON.stringify(result.result.value)}`);
} finally {
  await closeBrowser();
}
