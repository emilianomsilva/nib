<script lang="ts">
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import type { CanonicalMetadata, ItemSummary, SchemaDescriptor } from '../../api/types';
  import { formatDate, titleCase } from '../../lib/formatting';

  type StringField = 'source_type' | 'journal' | 'doi' | 'isbn' | 'arxiv_id' | 'pmid' | 'pmcid' | 'abstract_text' | 'volume' | 'issue' | 'pages' | 'publisher' | 'url' | 'oa_pdf_url' | 'issn' | 'date' | 'language' | 'conference_name' | 'series' | 'place' | 'journal_abbreviation' | 'short_title' | 'rights' | 'container_title' | 'book_title' | 'edition' | 'chapter_number' | 'institution' | 'report_number' | 'conference_date' | 'site_title' | 'access_date';
  type NumberField = 'year' | 'cited_by_count' | 'number_of_pages';

  interface Props {
    item: ItemSummary;
    metadata: CanonicalMetadata | null;
    schema: SchemaDescriptor | null;
    loading: boolean;
    saving: boolean;
    error: string;
    conflict: boolean;
    onsave: (metadata: CanonicalMetadata) => void;
    onreload: () => void;
  }
  let { item, metadata, schema, loading, saving, error, conflict, onsave, onreload }: Props = $props();
  let draft = $state<CanonicalMetadata | null>(null);
  let showAdvanced = $state(false);

  $effect(() => {
    if (metadata) {
      draft = {
        ...metadata,
        authors: [...metadata.authors],
        editors: [...metadata.editors],
        topics: [...metadata.topics],
        creators: metadata.creators.map((creator) => ({ ...creator })),
        identifiers: metadata.identifiers.map((identifier) => ({ ...identifier })),
        provenance: { ...metadata.provenance },
        type_specific: { ...metadata.type_specific }
      };
    }
  });

  const advancedFields: StringField[] = ['issn', 'date', 'language', 'conference_name', 'series', 'place', 'journal_abbreviation', 'short_title', 'rights', 'container_title', 'book_title', 'edition', 'chapter_number', 'institution', 'report_number', 'conference_date', 'site_title', 'access_date'];

  function setString(field: StringField, value: string): void {
    if (!draft) return;
    draft[field] = value.trim() || null;
  }

  function setNumber(field: NumberField, value: string): void {
    if (!draft) return;
    const parsed = Number(value);
    draft[field] = value.trim() && Number.isFinite(parsed) ? parsed : null;
  }

  function setList(field: 'authors' | 'editors' | 'topics', value: string): void {
    if (!draft) return;
    draft[field] = value.split(/\r?\n|,/).map((entry) => entry.trim()).filter(Boolean);
  }

  function setCreators(value: string): void {
    if (!draft) return;
    draft.creators = value.split(/\r?\n/).map((entry) => entry.trim()).filter(Boolean).map((entry) => {
      const separator = entry.indexOf(':');
      if (separator < 0) return { role: 'author', name: entry };
      return { role: entry.slice(0, separator).trim() || 'author', name: entry.slice(separator + 1).trim() };
    }).filter((creator) => creator.name);
  }

  function save(): void {
    if (draft) onsave(draft);
  }

  function handleEditorKeydown(event: KeyboardEvent): void {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
      event.preventDefault();
      save();
    }
  }

  function fieldsForType(): string[] {
    const selected = schema?.item_types.find((type) => type.name === (draft?.source_type ?? item.document_type));
    return selected?.fields ?? [];
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -- the form owns the save shortcut for this editor. -->
<form class="metadata-editor" onsubmit={(event) => { event.preventDefault(); save(); }} onkeydown={handleEditorKeydown}>
{#if loading}
  <div class="loading"><Spinner /> Loading canonical metadata…</div>
{:else if error && !draft}
  <div class="error-box">{error}</div><button class="btn" type="button" onclick={onreload}>Reload metadata</button>
{:else if draft}
  <div class="editor-head"><div><div class="panel-label">Canonical metadata v1</div><p class="soft">Version {item.version} · fields are saved with optimistic concurrency.</p></div><button class="btn" type="button" onclick={() => showAdvanced = !showAdvanced}>{showAdvanced ? 'Hide advanced' : 'Show advanced'}</button></div>
  {#if conflict}<div class="error-box conflict"><strong>This reference changed elsewhere.</strong> Reload it before saving so a newer scientific record is never overwritten.<button class="btn" type="button" onclick={onreload}>Reload current version</button></div>{/if}
  {#if error}<div class="error-box">{error}</div>{/if}
  <div class="field"><label for="metadata-title">Title</label><input id="metadata-title" value={draft.title} oninput={(event) => draft && (draft.title = (event.currentTarget as HTMLInputElement).value)} /></div>
  <div class="field"><label for="metadata-authors">Authors <span class="muted">one per line</span></label><textarea id="metadata-authors" rows="3" value={draft.authors.join('\n')} onchange={(event) => setList('authors', (event.currentTarget as HTMLTextAreaElement).value)}></textarea></div>
  <div class="field-row"><div class="field"><label for="metadata-type">Item type</label><select id="metadata-type" value={draft.source_type ?? item.document_type} onchange={(event) => setString('source_type' as StringField, (event.currentTarget as HTMLSelectElement).value)}>{#each (schema?.item_types.map((type) => type.name) ?? ['journal-article', 'book', 'book-chapter', 'conference-paper', 'thesis', 'preprint', 'dataset', 'standard', 'patent', 'webpage', 'report', 'other']) as type}<option value={type}>{titleCase(type)}</option>{/each}</select></div><div class="field"><label for="metadata-year">Year</label><input id="metadata-year" type="number" value={draft.year ?? ''} oninput={(event) => setNumber('year', (event.currentTarget as HTMLInputElement).value)} /></div></div>
  <div class="field-row"><div class="field"><label for="metadata-journal">Journal / publication</label><input id="metadata-journal" value={draft.journal ?? ''} oninput={(event) => setString('journal', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label for="metadata-publisher">Publisher</label><input id="metadata-publisher" value={draft.publisher ?? ''} oninput={(event) => setString('publisher', (event.currentTarget as HTMLInputElement).value)} /></div></div>
  <div class="field-row"><div class="field"><label for="metadata-volume">Volume</label><input id="metadata-volume" value={draft.volume ?? ''} oninput={(event) => setString('volume', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label for="metadata-issue">Issue</label><input id="metadata-issue" value={draft.issue ?? ''} oninput={(event) => setString('issue', (event.currentTarget as HTMLInputElement).value)} /></div></div>
  <div class="field-row"><div class="field"><label for="metadata-pages">Pages</label><input id="metadata-pages" value={draft.pages ?? ''} oninput={(event) => setString('pages', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label for="metadata-doi">DOI</label><input id="metadata-doi" value={draft.doi ?? ''} oninput={(event) => setString('doi', (event.currentTarget as HTMLInputElement).value)} /></div></div>
  <div class="field-row"><div class="field"><label for="metadata-isbn">ISBN</label><input id="metadata-isbn" value={draft.isbn ?? ''} oninput={(event) => setString('isbn', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label for="metadata-issn">ISSN</label><input id="metadata-issn" value={draft.issn ?? ''} oninput={(event) => setString('issn', (event.currentTarget as HTMLInputElement).value)} /></div></div>
  <div class="field-row"><div class="field"><label for="metadata-arxiv">arXiv ID</label><input id="metadata-arxiv" value={draft.arxiv_id ?? ''} oninput={(event) => setString('arxiv_id', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label for="metadata-pmid">PMID</label><input id="metadata-pmid" value={draft.pmid ?? ''} oninput={(event) => setString('pmid', (event.currentTarget as HTMLInputElement).value)} /></div></div>
  <div class="field-row"><div class="field"><label for="metadata-pmcid">PMCID</label><input id="metadata-pmcid" value={draft.pmcid ?? ''} oninput={(event) => setString('pmcid', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label for="metadata-url">URL</label><input id="metadata-url" value={draft.url ?? ''} oninput={(event) => setString('url', (event.currentTarget as HTMLInputElement).value)} /></div></div>
  <div class="field"><label for="metadata-abstract">Abstract</label><textarea id="metadata-abstract" rows="6" value={draft.abstract_text ?? ''} oninput={(event) => setString('abstract_text', (event.currentTarget as HTMLTextAreaElement).value)}></textarea></div>
  <div class="field"><label for="metadata-topics">Tags / topics <span class="muted">comma-separated</span></label><input id="metadata-topics" value={draft.topics.join(', ')} onchange={(event) => setList('topics', (event.currentTarget as HTMLInputElement).value)} /></div>

  {#if showAdvanced}
    <div class="advanced-block"><div class="panel-label">Extended schema fields</div><div class="field-row"><div class="field"><label for="metadata-editors">Editors</label><textarea id="metadata-editors" rows="2" value={draft.editors.join('\n')} onchange={(event) => setList('editors', (event.currentTarget as HTMLTextAreaElement).value)}></textarea></div><div class="field"><label for="metadata-creators">Explicit creators <span class="muted">role: name, one per line</span></label><textarea id="metadata-creators" rows="2" value={draft.creators.map((creator) => `${creator.role}: ${creator.name}`).join('\n')} onchange={(event) => setCreators((event.currentTarget as HTMLTextAreaElement).value)}></textarea></div></div><div class="field-row"><div class="field"><label for="metadata-oa-pdf-url">Open-access PDF URL</label><input id="metadata-oa-pdf-url" value={draft.oa_pdf_url ?? ''} oninput={(event) => setString('oa_pdf_url', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label for="metadata-cited-by-count">Cited-by count</label><input id="metadata-cited-by-count" type="number" min="0" value={draft.cited_by_count ?? ''} oninput={(event) => setNumber('cited_by_count', (event.currentTarget as HTMLInputElement).value)} /></div></div>{#each advancedFields as field}<div class="field"><label for={`metadata-${field}`}>{titleCase(field)}</label><input id={`metadata-${field}`} value={String(draft[field] ?? '')} oninput={(event) => setString(field, (event.currentTarget as HTMLInputElement).value)} />{#if draft.provenance[field]}<small class="provenance">Source: {draft.provenance[field].source} · {draft.provenance[field].field}</small>{/if}</div>{/each}<div class="field"><label for="metadata-pages-count">Number of pages</label><input id="metadata-pages-count" type="number" value={draft.number_of_pages ?? ''} oninput={(event) => setNumber('number_of_pages', (event.currentTarget as HTMLInputElement).value)} /></div><div class="field"><label><input type="checkbox" checked={draft.is_retracted ?? false} onchange={(event) => draft && (draft.is_retracted = (event.currentTarget as HTMLInputElement).checked)} /> Mark as retracted</label></div><p class="muted schema-note">Schema fields available for this item type: {fieldsForType().length || 'backend-defined'}.</p></div>
  {/if}

  <div class="editor-actions"><span class="muted">Last updated {formatDate(item.updated_at)}</span><button class="btn primary" type="button" disabled={saving || conflict} onclick={save}>{#if saving}<Spinner /> Saving…{:else}<Icon name="check" size={14} /> Save metadata{/if}</button></div>
{:else}
  <div class="notice-box">Canonical metadata is not available for this reference.</div>
{/if}
</form>

<style>
  .loading { display: flex; align-items: center; gap: 8px; padding: 20px 0; color: var(--ink-soft); font: .78rem var(--font-sans); }
  .editor-head { display: flex; align-items: start; justify-content: space-between; gap: 8px; margin-bottom: 12px; }
  .editor-head p { margin: 0; font: .72rem var(--font-sans); }
  .conflict { display: grid; gap: 7px; margin-bottom: 10px; }
  .advanced-block { margin-top: 15px; border-top: 1px solid var(--rule); padding-top: 14px; }
  .provenance { color: var(--accent); font: .63rem var(--font-mono); }
  .schema-note { font: .7rem var(--font-sans); }
  .editor-actions { display: flex; align-items: center; justify-content: space-between; gap: 8px; border-top: 1px solid var(--rule); padding-top: 12px; }
  .editor-actions .btn { flex-shrink: 0; }
  @media (max-width: 480px) { .editor-actions { align-items: stretch; flex-direction: column; } }
</style>
