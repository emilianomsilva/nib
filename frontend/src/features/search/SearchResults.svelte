<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import EmptyState from '../../components/shared/EmptyState.svelte';
  import type { SearchMatchResult, SearchScope } from '../../api/types';
  import { displayValue } from '../../lib/formatting';

  interface Props {
    query: string;
    scope: SearchScope;
    results: SearchMatchResult[];
    loading: boolean;
    error: string;
    hasMore: boolean;
    candidateLimited: boolean;
    onscope: (scope: SearchScope) => void;
    onloadmore: () => void;
    onselect: (id: number, match?: SearchMatchResult) => void;
    onretry: () => void;
    onsave: () => void;
  }
  let { query, scope, results, loading, error, hasMore, candidateLimited, onscope, onloadmore, onselect, onretry, onsave }: Props = $props();

  interface SnippetPart { text: string; highlighted: boolean; }

  function snippetParts(snippet: NonNullable<SearchMatchResult['snippet']>): SnippetPart[] {
    const parts: SnippetPart[] = [];
    let cursor = 0;
    const encoder = new TextEncoder();
    const byteIndex = (text: string, target: number): number => {
      if (target <= 0) return 0;
      let bytes = 0;
      let index = 0;
      for (const character of text) {
        if (bytes >= target) break;
        bytes += encoder.encode(character).length;
        index += character.length;
      }
      return index;
    };
    for (const span of snippet.spans) {
      const start = Math.max(cursor, Math.min(snippet.text.length, byteIndex(snippet.text, span.start)));
      const end = Math.max(start, Math.min(snippet.text.length, byteIndex(snippet.text, span.end)));
      if (start > cursor) parts.push({ text: snippet.text.slice(cursor, start), highlighted: false });
      if (end > start) parts.push({ text: snippet.text.slice(start, end), highlighted: true });
      cursor = end;
    }
    if (cursor < snippet.text.length) parts.push({ text: snippet.text.slice(cursor), highlighted: false });
    return parts.length ? parts : [{ text: snippet.text, highlighted: false }];
  }

  function resultKey(result: SearchMatchResult): string {
    return `${result.item_id}-${result.chunk_id ?? 'item'}-${result.entity_kind}-${result.matched_field}-${result.source_locator}-${result.snippet?.text ?? ''}`;
  }

  function scoreSummary(result: SearchMatchResult): string {
    const score = result.score_components;
    return `BM25 ${score.bm25.toFixed(2)} · title ${score.title.toFixed(2)} · author ${score.authors.toFixed(2)} · text ${score.fulltext.toFixed(2)}`;
  }
</script>

<section class="search-view" aria-label="Search results">
  <div class="search-toolbar">
    <div><strong>{query ? `Search: ${query}` : 'Search'}</strong><span class="muted">{results.length} bounded result{results.length === 1 ? '' : 's'}{candidateLimited ? ' · candidate window' : ''}</span></div>
    <div class="search-actions"><label class="scope-label">Scope <select value={scope} onchange={(event) => onscope((event.currentTarget as HTMLSelectElement).value as SearchScope)}><option value="both">Metadata + full text</option><option value="items">Bibliographic metadata</option><option value="chunks">Full text chunks</option></select></label><button class="btn" type="button" onclick={onsave} disabled={!query.trim()}><Icon name="bookmark" size={14} /> Save</button></div>
  </div>

  {#if error}
    <div class="search-error"><div class="error-box">{error}</div><button class="btn" type="button" onclick={onretry}>Try again</button></div>
  {:else if loading && !results.length}
    <div class="loading-state"><Spinner /> Asking the backend search index…</div>
  {:else if !loading && !results.length}
    <EmptyState title="No matches" message="Search is ranked by Toth's heuristic backend. Try a title, creator, identifier, or distinctive phrase." />
  {:else}
    <div class="results-list">
      {#each results as result (resultKey(result))}
        <button class="result-row" type="button" onclick={() => onselect(result.item_id, result)}>
          <div class="result-leading"><span class:chunk={result.entity_kind === 'chunk'} class="result-kind">{result.entity_kind === 'chunk' ? 'TEXT' : 'ITEM'}</span><span class="score">{result.score.toFixed(2)}</span></div>
          <div class="result-main"><h2>{result.title}</h2><div class="result-meta">{result.matched_field || 'metadata'}{#if result.section} · {result.section}{/if}{#if result.page_start} · p. {result.page_start}{result.page_end && result.page_end !== result.page_start ? `–${result.page_end}` : ''}{/if}</div>{#if result.snippet}{@const parts = snippetParts(result.snippet)}<p>{#each parts as part}<span class:highlighted={part.highlighted}>{part.text}</span>{/each}</p>{/if}<span class="score-components">{scoreSummary(result)}</span></div>
          <div class="result-side"><span class="matched-label">{result.entity_kind === 'chunk' ? 'Full text match' : 'Bibliographic match'}</span><span class="muted mono">{displayValue(result.source_locator || '')}</span><Icon name="chevron" size={15} /></div>
        </button>
      {/each}
      {#if hasMore}<button class="btn load-more" type="button" onclick={onloadmore} disabled={loading}>{#if loading}<Spinner /> Loading more{:else}Load more matches{/if}</button>{/if}
    </div>
  {/if}
</section>

<style>
  .search-view { height: 100%; overflow: auto; }
  .search-toolbar { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 52px; padding: 9px 13px; border-bottom: 1px solid var(--rule); background: var(--surface); }
  .search-toolbar > div:first-child { min-width: 0; display: flex; align-items: baseline; gap: 8px; }
  .search-toolbar strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: .9rem; }
  .search-toolbar span { color: var(--ink-muted); font-size: .73rem; }
  .search-actions { display: flex; align-items: center; gap: 8px; }
  .scope-label { display: flex; align-items: center; gap: 5px; color: var(--ink-muted); font: .68rem var(--font-sans); }
  .scope-label select { border: 1px solid var(--rule); border-radius: var(--radius-sm); background: var(--surface); padding: 5px 6px; font-size: .7rem; }
  .results-list { padding: 0 12px 20px; }
  .result-row { width: 100%; display: grid; grid-template-columns: 58px minmax(0, 1fr) 140px; gap: 12px; align-items: start; border: 0; border-bottom: 1px solid var(--rule-soft); background: transparent; padding: 13px 4px; color: inherit; cursor: pointer; text-align: left; }
  .result-row:hover { background: var(--surface-hover); }
  .result-leading { display: grid; gap: 6px; justify-items: start; }
  .result-kind { border: 1px solid var(--accent-line); border-radius: 3px; padding: 2px 4px; color: var(--accent); font: 600 .58rem var(--font-mono); }
  .result-kind.chunk { border-color: var(--warning); color: var(--warning); }
  .score { color: var(--ink-muted); font: .66rem var(--font-mono); }
  .result-main { min-width: 0; }
  .result-main h2 { margin: 0; font-size: .91rem; line-height: 1.3; }
  .result-meta { margin-top: 4px; color: var(--ink-muted); font: .69rem var(--font-sans); }
  .result-main p { display: -webkit-box; display: box; box-orient: vertical; line-clamp: 3; -webkit-box-orient: vertical; -webkit-line-clamp: 3; overflow: hidden; margin: 7px 0 0; color: var(--ink-soft); font-size: .78rem; line-height: 1.45; }
  .result-main p :global(.highlighted) { background: var(--warning-soft); color: var(--ink); }
  .score-components { display: block; margin-top: 6px; color: var(--ink-muted); font: .62rem var(--font-mono); }
  .result-side { display: flex; align-items: flex-end; flex-direction: column; gap: 5px; color: var(--ink-muted); font-size: .66rem; text-align: right; }
  .matched-label { color: var(--accent); font: 600 .63rem var(--font-sans); }
  .search-error { display: flex; gap: 10px; padding: 16px; }
  .search-error .error-box { flex: 1; }
  .loading-state { display: flex; justify-content: center; align-items: center; gap: 8px; padding: 50px; color: var(--ink-soft); font: .8rem var(--font-sans); }
  .load-more { display: flex; gap: 7px; margin: 13px auto; }
  @media (max-width: 660px) { .search-toolbar { align-items: start; flex-direction: column; } .search-actions { width: 100%; justify-content: space-between; } .result-row { grid-template-columns: 48px minmax(0, 1fr); } .result-side { grid-column: 2; align-items: start; flex-direction: row; text-align: left; } }
</style>
