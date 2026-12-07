<script lang="ts">
  import Icon from '../components/primitives/Icon.svelte';
  import EmptyState from '../components/shared/EmptyState.svelte';
  import type { Annotation, Attachment, CanonicalMetadata, CitationEdge, ChunkPage, Collection, EnrichAllStats, EnrichmentPreviewResponse, EnrichmentProvidersResponse, EnrichmentReport, ItemSummary, Note, SchemaDescriptor, Tag } from '../api/types';
  import type { InspectorTab } from '../state/workspace.svelte';
  import MetadataEditor from '../features/metadata/MetadataEditor.svelte';
  import AttachmentsPanel from '../features/attachments/AttachmentsPanel.svelte';
  import NotesPanel from '../features/notes/NotesPanel.svelte';
  import AnnotationsPanel from '../features/annotations/AnnotationsPanel.svelte';
  import OrganizePanel from '../features/collections/OrganizePanel.svelte';
  import CitationsPanel from '../features/annotations/CitationsPanel.svelte';
  import EnrichmentPanel from '../features/enrichment/EnrichmentPanel.svelte';

  interface Props {
    item: ItemSummary | null;
    tab: InspectorTab;
    metadata: CanonicalMetadata | null;
    schema: SchemaDescriptor | null;
    attachments: Attachment[] | null;
    chunks: ChunkPage | null;
    notes: Note[] | null;
    annotations: Annotation[] | null;
    itemCollections: Collection[] | null;
    citations: CitationEdge[] | null;
    citationItems: Record<number, ItemSummary>;
    providers: EnrichmentProvidersResponse | null;
    enrichmentPreview: EnrichmentPreviewResponse | null;
    enrichmentHistory: EnrichmentReport[] | null;
    loadingTab: boolean;
    saving: boolean;
    error: string;
    metadataError: string;
    conflict: boolean;
    collections: Collection[];
    tags: Tag[];
    ontab: (tab: InspectorTab) => void;
    onloadtab: (tab: InspectorTab) => void;
    onreloadmetadata: () => void;
    onsavemetadata: (metadata: CanonicalMetadata) => void;
    ondeleteitem: () => void;
    oncopycitation: () => void;
    onupload: (file: File) => void;
    onopenattachment: (attachment: Attachment) => void;
    ondeleteattachment: (attachment: Attachment) => void;
    onmorechunks: () => void;
    oncreateNote: (content: string) => Promise<boolean> | void;
    onupdateNote: (note: Note, content: string) => Promise<boolean> | void;
    ondeleteNote: (note: Note) => void;
    oncreateAnnotation: (page: number | null, highlight: string | null, comment: string | null) => Promise<boolean> | void;
    ondeleteAnnotation: (annotation: Annotation) => void;
    onaddCollection: (id: number) => void;
    onremoveCollection: (id: number) => void;
    onaddTag: (id: number) => void;
    onremoveTag: (id: number) => void;
    onnewCollection: () => void;
    onnewTag: () => void;
    oncreateCitation: (otherId: number, direction: 'citing' | 'cited') => void;
    ondeleteCitation: (citation: CitationEdge) => void;
    onpreviewEnrichment: (provider: string) => void;
    onapplyEnrichment: (fields: string[], runId: number) => void;
    onhistory: () => void;
    onenrichall: () => Promise<EnrichAllStats | void> | void;
  }

  let {
    item, tab, metadata, schema, attachments, chunks, notes, annotations, itemCollections, citations, citationItems, providers, enrichmentPreview, enrichmentHistory, loadingTab, saving, error, metadataError, conflict, collections, tags, ontab, onloadtab, onreloadmetadata, onsavemetadata, ondeleteitem, oncopycitation, onupload, onopenattachment, ondeleteattachment, onmorechunks, oncreateNote, onupdateNote, ondeleteNote, oncreateAnnotation, ondeleteAnnotation, onaddCollection, onremoveCollection, onaddTag, onremoveTag, onnewCollection, onnewTag, oncreateCitation, ondeleteCitation, onpreviewEnrichment, onapplyEnrichment, onhistory, onenrichall
  }: Props = $props();

  const tabs: Array<{ id: InspectorTab; label: string; icon: 'edit' | 'file' | 'note' | 'folder' | 'spark' | 'alert' | 'link' }> = [
    { id: 'details', label: 'Details', icon: 'edit' },
    { id: 'files', label: 'Files', icon: 'file' },
    { id: 'notes', label: 'Notes', icon: 'note' },
    { id: 'organize', label: 'Organize', icon: 'folder' },
    { id: 'enrich', label: 'Enrich', icon: 'spark' },
    { id: 'annotations', label: 'Marks', icon: 'alert' },
    { id: 'citations', label: 'Citations', icon: 'link' }
  ];

  function selectTab(next: InspectorTab): void { ontab(next); onloadtab(next); }
</script>

<aside class="inspector-inner">
  {#if !item}
    <EmptyState title="No reference selected" message="Select a reference to inspect metadata, files, notes, and enrichment." />
  {:else}
    <header class="inspector-head"><div class="inspector-kicker"><span>Selected reference</span><div class="inspector-head-actions"><button class="btn icon ghost" type="button" aria-label="Copy citation" onclick={oncopycitation}><Icon name="copy" size={14} /></button><button class="btn icon ghost danger" type="button" aria-label="Move reference to Trash" title="Move to Trash" onclick={ondeleteitem}><Icon name="trash" size={14} /></button></div></div><h2 class="inspector-title">{item.title}</h2><p class="inspector-authors">{item.authors.join(', ') || 'Unknown author'}</p><div class="inspector-meta"><span class="status-badge">v{item.version}</span>{#if item.starred}<span class="tag">Starred</span>{/if}</div></header>
    <nav class="inspector-tabs" aria-label="Reference inspector tabs">{#each tabs as inspectorTab}<button class:active={tab === inspectorTab.id} class="inspector-tab" type="button" onclick={() => selectTab(inspectorTab.id)}><Icon name={inspectorTab.icon} size={13} /><span>{inspectorTab.label}</span></button>{/each}</nav>
    <div class="inspector-body">{#if tab === 'details'}<MetadataEditor item={item} metadata={metadata} schema={schema} loading={loadingTab} saving={saving} error={metadataError || error} {conflict} onsave={onsavemetadata} onreload={onreloadmetadata} />{:else if tab === 'files'}<AttachmentsPanel {attachments} {chunks} loading={loadingTab} uploading={saving} error={error} onupload={onupload} onopen={onopenattachment} ondelete={ondeleteattachment} onmorechunks={onmorechunks} />{:else if tab === 'notes'}<NotesPanel {notes} loading={loadingTab} saving={saving} error={error} oncreate={oncreateNote} onupdate={onupdateNote} ondelete={ondeleteNote} />{:else if tab === 'organize'}<OrganizePanel {item} {collections} {tags} {itemCollections} loading={loadingTab} error={error} onaddcollection={onaddCollection} onremovecollection={onremoveCollection} onaddtag={onaddTag} onremovetag={onremoveTag} onnewcollection={onnewCollection} onnewtag={onnewTag} />{:else if tab === 'enrich'}<EnrichmentPanel {item} {providers} preview={enrichmentPreview} history={enrichmentHistory} loading={loadingTab} applying={saving} error={error} onpreview={onpreviewEnrichment} onapply={onapplyEnrichment} onhistory={onhistory} onenrichall={onenrichall} />{:else if tab === 'annotations'}<AnnotationsPanel annotations={annotations} loading={loadingTab} saving={saving} error={error} oncreate={oncreateAnnotation} ondelete={ondeleteAnnotation} />{:else}<CitationsPanel {item} {citations} {citationItems} loading={loadingTab} saving={saving} error={error} oncreate={oncreateCitation} ondelete={ondeleteCitation} />{/if}</div>
  {/if}
</aside>

<style>
  .inspector-inner { height: 100%; display: grid; grid-template-rows: auto auto minmax(0, 1fr); }
  .inspector-head { min-width: 0; padding: 13px 14px 11px; border-bottom: 1px solid var(--rule); }
  .inspector-kicker { display: flex; align-items: center; justify-content: space-between; color: var(--ink-muted); font: 600 .65rem var(--font-sans); letter-spacing: .09em; text-transform: uppercase; }
  .inspector-head-actions { display: flex; gap: 2px; }
  .inspector-title { margin: 7px 0 0; font-size: 1.02rem; line-height: 1.28; }
  .inspector-authors { overflow: hidden; margin: 5px 0 0; color: var(--ink-soft); font-size: .8rem; text-overflow: ellipsis; white-space: nowrap; }
  .inspector-meta { display: flex; gap: 5px; margin-top: 8px; }
  .inspector-tabs { display: flex; overflow-x: auto; border-bottom: 1px solid var(--rule); padding: 0 5px; scrollbar-width: none; }
  .inspector-tab { min-width: max-content; height: 36px; display: inline-flex; align-items: center; gap: 4px; border: 0; border-bottom: 2px solid transparent; background: transparent; padding: 0 7px; color: var(--ink-muted); font: 600 .67rem var(--font-sans); }
  .inspector-tab:hover { color: var(--ink); }
  .inspector-tab.active { border-bottom-color: var(--accent); color: var(--accent); }
  .inspector-body { min-height: 0; overflow: auto; padding: 14px; scrollbar-width: thin; }
</style>
