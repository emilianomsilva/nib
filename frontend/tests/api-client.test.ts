import { describe, expect, it, vi } from 'vitest';
import { ApiClient } from '../src/api/client';
import { createItemsResource } from '../src/api/resources/items';
import { classifyError } from '../src/api/errors';
import { itemFixture } from './fixtures';

describe('typed API boundary', () => {
  it('classifies proxy and API upload-limit responses consistently', () => {
    expect(classifyError(413, '')).toBe('payload-too-large');
    expect(classifyError(413, 'PAYLOAD_TOO_LARGE')).toBe('payload-too-large');
  });

  it('serializes JSON and sends the optimistic version in both request locations', async () => {
    const fetchMock = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      expect(init?.method).toBe('PUT');
      expect(new Headers(init?.headers).get('If-Match')).toBe('4');
      expect(JSON.parse(String(init?.body))).toMatchObject({ title: 'Updated', expected_version: 4 });
      return new Response(JSON.stringify(itemFixture({ title: 'Updated' })), { status: 200, headers: { 'content-type': 'application/json' } });
    });
    vi.stubGlobal('fetch', fetchMock);

    const item = await createItemsResource(new ApiClient('/api')).update(7, { title: 'Updated' }, 4);

    expect(item.title).toBe('Updated');
    expect(fetchMock).toHaveBeenCalledOnce();
  });

  it('turns backend conflicts into typed errors', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify({ code: 'VERSION_CONFLICT', message: 'Item changed' }), {
      status: 409,
      headers: { 'content-type': 'application/json' }
    })));

    await expect(new ApiClient('/api').request('/items/7')).rejects.toMatchObject({
      status: 409,
      kind: 'conflict',
      code: 'VERSION_CONFLICT'
    });
  });

  it('supports a caller cancellation signal without converting it to a timeout', async () => {
    const fetchMock = vi.fn((_input: RequestInfo | URL, init?: RequestInit) => new Promise<Response>((_resolve, reject) => {
      init?.signal?.addEventListener('abort', () => reject(new DOMException('Aborted', 'AbortError')), { once: true });
    }));
    vi.stubGlobal('fetch', fetchMock);

    const controller = new AbortController();
    const request = new ApiClient('/api').request('/search', { signal: controller.signal });
    controller.abort();

    await expect(request).rejects.toMatchObject({ name: 'AbortError' });
  });

  it('supports streamed blob responses without parsing them into application state', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response(new Blob(['pdf bytes'], { type: 'application/pdf' }), {
      status: 200,
      headers: { 'content-type': 'application/pdf' }
    })));

    const blob = await new ApiClient('/api').requestBlob('/attachments/9/file');

    expect(blob).toBeDefined();
    expect(blob.size).toBe(13);
    expect(blob.type).toBe('application/pdf');
  });
});
