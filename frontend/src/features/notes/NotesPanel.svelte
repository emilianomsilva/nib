<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import type { Note } from '../../api/types';
  import { formatDate } from '../../lib/formatting';

  interface Props {
    notes: Note[] | null;
    loading: boolean;
    saving: boolean;
    error: string;
    oncreate: (content: string) => Promise<boolean> | void;
    onupdate: (note: Note, content: string) => Promise<boolean> | void;
    ondelete: (note: Note) => void;
  }
  let { notes, loading, saving, error, oncreate, onupdate, ondelete }: Props = $props();
  let newContent = $state('');
  let editingId = $state<number | null>(null);
  let editingContent = $state('');

  function startEdit(note: Note): void { editingId = note.id; editingContent = note.content; }
  async function saveNew(): Promise<void> { const value = newContent.trim(); if (!value) return; const result = await oncreate(value); if (result !== false) newContent = ''; }
  async function saveEdit(note: Note): Promise<void> { const value = editingContent.trim(); if (!value) return; const result = await onupdate(note, value); if (result !== false) editingId = null; }
</script>

<div class="panel-section"><div class="panel-label">Research notes</div>{#if error}<div class="error-box">{error}</div>{/if}{#if loading && !notes}<div class="loading"><Spinner /> Loading notes…</div>{:else if notes?.length}{#each notes as note (note.id)}<article class="note-card">{#if editingId === note.id}<textarea rows="5" bind:value={editingContent} aria-label="Edit note"></textarea><div class="panel-actions"><button class="btn primary" type="button" onclick={() => saveEdit(note)}>Save note</button><button class="btn" type="button" onclick={() => editingId = null}>Cancel</button></div>{:else}<p>{note.content}</p><time datetime={note.updated_at}>{formatDate(note.updated_at)}</time><div class="panel-actions"><button class="btn icon ghost" type="button" aria-label="Edit note" onclick={() => startEdit(note)}><Icon name="edit" size={14} /></button><button class="btn icon ghost danger" type="button" aria-label="Delete note" onclick={() => ondelete(note)}><Icon name="trash" size={14} /></button></div>{/if}</article>{/each}{:else}<p class="muted">No notes for this reference yet.</p>{/if}</div>
<div class="panel-section"><div class="panel-label">New note</div><textarea rows="5" placeholder="Write a durable research note…" bind:value={newContent}></textarea><div class="panel-actions"><button class="btn primary" type="button" disabled={saving || !newContent.trim()} onclick={saveNew}>{#if saving}<Spinner /> Saving…{:else}<Icon name="plus" size={14} /> Add note{/if}</button></div></div>

<style>
  .panel-section + .panel-section { margin-top: 18px; }
  textarea { width: 100%; border: 1px solid var(--rule); border-radius: var(--radius-sm); background: var(--surface); padding: 8px; resize: vertical; font: .78rem/1.45 var(--font-sans); }
  .note-card { border-left: 2px solid var(--accent-line); padding: 8px 10px; margin-bottom: 9px; background: var(--bg-subtle); }
  .note-card p { margin: 0; white-space: pre-wrap; font-size: .8rem; }
  .note-card time { display: block; margin-top: 6px; color: var(--ink-muted); font: .62rem var(--font-sans); }
  .note-card .panel-actions { margin-top: 7px; }
  .loading { display: flex; align-items: center; gap: 8px; color: var(--ink-soft); font: .75rem var(--font-sans); }
</style>
