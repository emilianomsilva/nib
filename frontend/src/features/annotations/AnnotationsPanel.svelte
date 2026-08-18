<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import type { Annotation } from '../../api/types';

  interface Props { annotations: Annotation[] | null; loading: boolean; saving: boolean; error: string; oncreate: (page: number | null, highlight: string | null, comment: string | null) => Promise<boolean> | void; ondelete: (annotation: Annotation) => void; }
  let { annotations, loading, saving, error, oncreate, ondelete }: Props = $props();
  let page = $state('');
  let highlight = $state('');
  let comment = $state('');

  async function save(): Promise<void> {
    if (!highlight.trim() && !comment.trim()) return;
    const parsedPage = page.trim() ? Number(page) : null;
    if (parsedPage !== null && (!Number.isInteger(parsedPage) || parsedPage < 1)) return;
    const result = await oncreate(parsedPage, highlight.trim() || null, comment.trim() || null);
    if (result !== false) { page = ''; highlight = ''; comment = ''; }
  }
</script>

<div class="panel-section"><div class="panel-label">Annotations</div>{#if error}<div class="error-box">{error}</div>{/if}{#if loading && !annotations}<div class="loading"><Spinner /> Loading annotations…</div>{:else if annotations?.length}{#each annotations as annotation (annotation.id)}<article class="annotation"><div class="annotation-head"><span>{annotation.page ? `Page ${annotation.page}` : 'Page not recorded'}</span><button class="btn icon ghost danger" type="button" aria-label="Delete annotation" onclick={() => ondelete(annotation)}><Icon name="trash" size={13} /></button></div>{#if annotation.highlight}<blockquote>{annotation.highlight}</blockquote>{/if}{#if annotation.comment}<p>{annotation.comment}</p>{/if}{#if annotation.bbox_json}<small class="backend-mark">Backend coordinate data available; visual authoring is not exposed.</small>{/if}</article>{/each}{:else}<p class="muted">No annotations for this reference.</p>{/if}</div>
<div class="panel-section"><div class="panel-label">Add annotation</div><div class="field"><label for="annotation-page">Page <span class="muted">optional</span></label><input id="annotation-page" type="number" min="1" bind:value={page} /></div><div class="field"><label for="annotation-highlight">Quoted text</label><textarea id="annotation-highlight" rows="3" bind:value={highlight}></textarea></div><div class="field"><label for="annotation-comment">Comment</label><textarea id="annotation-comment" rows="3" bind:value={comment}></textarea></div><button class="btn primary" type="button" disabled={saving || (!highlight.trim() && !comment.trim())} onclick={save}>{#if saving}<Spinner /> Saving…{:else}<Icon name="check" size={14} /> Save annotation{/if}</button></div>
<div class="notice-box annotation-note"><Icon name="info" size={14} /> The current backend stores text/page annotations. It does not expose drawing or bounding-box authoring, so the UI does not simulate it.</div>

<style>
  .panel-section + .panel-section { margin-top: 18px; }
  .annotation { border-bottom: 1px solid var(--rule-soft); padding: 8px 0; }
  .annotation-head { display: flex; align-items: center; justify-content: space-between; color: var(--accent); font: .68rem var(--font-sans); }
  blockquote { margin: 7px 0; border-left: 2px solid var(--accent-line); padding-left: 9px; color: var(--ink-soft); font-size: .78rem; }
  .annotation p { margin: 6px 0 0; white-space: pre-wrap; color: var(--ink-soft); font-size: .78rem; }
  .backend-mark { display: block; color: var(--ink-muted); font: .63rem var(--font-mono); }
  .loading { display: flex; align-items: center; gap: 8px; color: var(--ink-soft); font: .75rem var(--font-sans); }
  .annotation-note { display: flex; align-items: start; gap: 7px; margin-top: 18px; }
</style>
