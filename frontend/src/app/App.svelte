<script lang="ts">
  import { onMount } from 'svelte';
  import AppShell from '../shell/AppShell.svelte';
  import Toolbar from '../shell/Toolbar.svelte';
  import Sidebar from '../shell/Sidebar.svelte';
  import InspectorPane from '../shell/InspectorPane.svelte';
  import StatusBar from '../shell/StatusBar.svelte';
  import LibraryView from '../features/library/LibraryView.svelte';
  import TrashView from '../features/library/TrashView.svelte';
  import SearchResults from '../features/search/SearchResults.svelte';
  import LibraryControls from '../features/library/LibraryControls.svelte';
  import ImportModal from '../features/import/ImportModal.svelte';
  import ImportTray from '../features/import/ImportTray.svelte';
  import SettingsPanel from '../features/settings/SettingsPanel.svelte';
  import CommandConsole from '../features/console/CommandConsole.svelte';
  import Icon from '../components/primitives/Icon.svelte';
  import Spinner from '../components/primitives/Spinner.svelte';
  import Modal from '../components/primitives/Modal.svelte';
  import { createNibApi, createDesktopNibApi, isAPIError, errorMessage, pickDesktopFiles, pickDesktopFolders } from '../api';
  import { DEFAULT_MAX_UPLOAD_BYTES } from '../api/client';
  import type { Annotation, Attachment, CanonicalMetadata, CitationEdge, ChunkPage, Collection, DuplicateReview, EnrichAllStats, EnrichmentPreviewResponse, EnrichmentProvidersResponse, EnrichmentReport, FilenameProposal, HealthResponse, IndexStatsResponse, ItemSummary, Job, LibrarySortField, Note, SavedSearch, SchemaDescriptor, SearchFilter, SearchMatchResult, SearchScope, Tag } from '../api/types';
  import { NIB_DOCUMENT_TYPES } from '../api/types';
  import { isDesktopRuntime, loadEnvironment } from './environment';
  import { createWorkspaceState, type InspectorTab } from '../state/workspace.svelte';
  import { createLibraryState } from '../state/library.svelte';
  import { createLibraryViewState } from '../state/libraryView.svelte';
  import { createImportQueue } from '../state/import.svelte';
  import { createIndexingState } from '../state/indexing.svelte';
  import { createDatabaseRevisionState } from '../state/databaseRevision.svelte';
  import { createSearchState } from '../state/search.svelte';
  import { createSelectionState } from '../state/selection.svelte';
  import { authorsLabel, downloadBlob, downloadText, titleCase } from '../lib/formatting';
  import { isShortcut, isTextInput } from '../lib/keyboard';
  import type { LibraryFilters } from '../features/library/query';

  const environment = loadEnvironment();
  const api = isDesktopRuntime() ? createDesktopNibApi() : createNibApi(environment.apiBase);
  const workspace = createWorkspaceState();
  const library = createLibraryState(api);
  const libraryView = createLibraryViewState();
  const importQueue = createImportQueue(api);
  const indexing = createIndexingState(api);
  const databaseRevision = createDatabaseRevisionState(api);
  const search = createSearchState(api);
  const selection = createSelectionState(api);



	type ModalKind = null | 'add' | 'import' | 'export' | 'settings' | 'collection' | 'tag' | 'jobs' | 'duplicates' | 'filenames' | 'status' | 'lookup' | 'save-search' | 'search-options' | 'saved-searches' | 'batch-collection' | 'batch-tag';
  type SettingsSection = 'appearance' | 'library' | 'maintenance' | 'help';
  type ImportFormat = 'bibtex' | 'ris' | 'csljson' | 'document';
  type ImportCollectionMode = 'none' | 'existing' | 'new';
  type NoticeKind = 'info' | 'success' | 'error';

  interface InspectorData {
    itemId: number | null;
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
    tabSerial: number;
  }

  interface DraftItem {
    title: string;
    authors: string;
    year: string;
    document_type: string;
    doi: string;
    journal: string;
    abstract_text: string;
    tags: string;
  }

  interface Notice { id: number; message: string; kind: NoticeKind; }

  const appData = $state({
    health: null as HealthResponse | null,
    backendError: '',
    collections: [] as Collection[],
    tags: [] as Tag[],
    savedSearches: [] as SavedSearch[],
    schema: null as SchemaDescriptor | null,
    jobs: [] as Job[],
    selectedIds: [] as number[],
    selectedCollectionId: null as number | null,
    selectedTagName: null as string | null,
    contextNotice: '',
    metrics: '',
		lookupResult: null as { metadata: CanonicalMetadata; warnings: string[]; providers_queried: string[] } | null,
		duplicates: [] as Array<{ primary_item: ItemSummary; duplicate_item: ItemSummary; match_reason: string }>,
		duplicateReviews: [] as DuplicateReview[],
		filenameProposals: [] as FilenameProposal[],
    readerAttachment: null as Attachment | null,
    readerChunks: [] as import('../api/types').Chunk[],
    readerLocator: null as string | null,
    readerReturnMode: 'library' as 'library' | 'search'
  });
  const inspector = $state<InspectorData>({ itemId: null, attachments: null, chunks: null, notes: null, annotations: null, itemCollections: null, citations: null, citationItems: {}, providers: null, enrichmentPreview: null, enrichmentHistory: null, loadingTab: false, saving: false, error: '', tabSerial: 0 });
  const notices = $state<Notice[]>([]);
  let modalKind = $state<ModalKind>(null);
  let settingsOrigin = $state(false);
  let searchTimer: number | undefined;
  let jobPollTimer: number | undefined;
  let jobPollRemaining = 0;
  let inspectorController: AbortController | undefined;
  let contextActionId = $state<number | null>(null);
  let modalError = $state('');
  let importFormat = $state<ImportFormat>('document');
  let importText = $state('');
  let importFiles = $state<File[]>([]);
  let importResult = $state<{ imported?: number; errors?: string[]; title?: string } | null>(null);
  let nativePaths = $state<string[]>([]);
  let copyNativePaths = $state(false);
  let importMinimized = $state(false);
  let importCollectionMode = $state<ImportCollectionMode>('none');
  let importCollectionId = $state<number | null>(null);
  let importNewCollectionName = $state('');
  let settingsTab = $state<SettingsSection>('appearance');
  let consoleOpen = $state(false);
  let exportFormat = $state<'bibtex' | 'zotero-bibtex' | 'ris' | 'csljson'>('bibtex');
  let exportScope = $state<'all' | 'selected' | 'search' | 'current'>('all');
  let newItem = $state<DraftItem>(blankItem());
  let collectionName = $state('');
  let collectionDescription = $state('');
  let collectionParentId = $state<number | null>(null);
  let tagName = $state('');
  let lookupDoi = $state('');
  let lookupTitle = $state('');
  let saveSearchName = $state('');
  let searchOptionsScope = $state<SearchScope>('both');
  let searchOptionsTag = $state('');
  let searchOptionsCollection = $state('');
  let searchOptionsStarred = $state(false);
  let trashItems = $state<ItemSummary[]>([]);
  let trashLoading = $state(false);
  let trashError = $state('');

  const currentItem = $derived(selection.state.selectedItem);
  const loading = $derived(library.state.loading || search.state.loading || selection.state.loading);
  const nativeIndexing = $derived(isIndexRunActive(indexing.state.run?.status));
  const nativeIndexResult = $derived.by(() => {
    const run = indexing.state.run;
    if (!run || isIndexRunActive(run.status)) return null;
    return {
      total_discovered: run.total_discovered,
      indexed_documents: run.indexed_documents,
      skipped_documents: run.skipped_documents,
      ignored_files: run.ignored_files,
      indexed_chunks: run.indexed_chunks,
      errors: run.errors
    } satisfies IndexStatsResponse;
  });
  const selectedCount = $derived(appData.selectedIds.length);
  const currentTitle = $derived(
    workspace.state.mode === 'search'
      ? 'Search results'
      : appData.selectedCollectionId
        ? appData.collections.find((collection) => collection.id === appData.selectedCollectionId)?.name ?? 'Collection'
        : appData.selectedTagName
          ? `#${appData.selectedTagName}`
          : 'All documents'
  );
  const currentMeta = $derived(
    workspace.state.mode === 'search'
      ? `${search.state.results.length} search match${search.state.results.length === 1 ? '' : 'es'}${search.state.hasMore ? ' (more matches available)' : ''}`
      : library.state.totalCount > 0
        ? `${library.state.totalCount} item${library.state.totalCount === 1 ? '' : 's'}${library.state.items.length < library.state.totalCount ? ` (${library.state.items.length} loaded)` : ''}`
        : `${library.state.items.length} item${library.state.items.length === 1 ? '' : 's'}`
  );
  const maxUploadBytes = $derived(appData.health?.max_upload_bytes ?? DEFAULT_MAX_UPLOAD_BYTES);
  const libraryFilters = $derived<LibraryFilters>({
    document_type: library.state.query.document_type,
    author: library.state.query.author,
    year_min: library.state.query.year_min,
    year_max: library.state.query.year_max,
    tag: library.state.query.tag,
    collection_id: library.state.query.collection_id,
    starred: library.state.query.starred
  });
  const documentTypes = $derived(appData.schema?.item_types.map((type) => type.name) ?? NIB_DOCUMENT_TYPES);
  let refreshedIndexRunId = 0;

  $effect(() => {
    const run = indexing.state.run;
    if (!run || isIndexRunActive(run.status) || run.id === refreshedIndexRunId) return;
    refreshedIndexRunId = run.id;
    if (run.status === 'completed') {
      notify(`${run.indexed_documents} document${run.indexed_documents === 1 ? '' : 's'} indexed in the background`, run.errors.length ? 'info' : 'success');
      void refreshAfterIndexRun();
    } else if (run.status === 'failed') {
      notify('Background indexing failed. Review the activity tray for details.', 'error');
    } else if (run.status === 'cancelled') {
      notify('Background indexing cancelled.', 'info');
    }
  });

  onMount(() => {
    workspace.applyTheme();
    void bootstrap();
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const onThemeChange = () => { if (workspace.state.theme === 'system') workspace.applyTheme(); };
    media.addEventListener('change', onThemeChange);
    const onKeydown = (event: KeyboardEvent) => handleGlobalKeydown(event);
    window.addEventListener('keydown', onKeydown);
    return () => {
      media.removeEventListener('change', onThemeChange);
      window.removeEventListener('keydown', onKeydown);
      if (searchTimer !== undefined) window.clearTimeout(searchTimer);
      if (jobPollTimer !== undefined) window.clearTimeout(jobPollTimer);
      inspectorController?.abort();
      indexing.dispose();
      databaseRevision.dispose();
    };
  });

  async function bootstrap(): Promise<void> {
    await Promise.allSettled([loadHealth(), library.loadPage(true)]);
    databaseRevision.start(refreshAfterConsole);
  }

  async function loadHealth(): Promise<void> {
    try {
      appData.health = await api.health.health();
      importQueue.setMaxUploadBytes(appData.health.max_upload_bytes);
      appData.backendError = '';
      void loadAuxiliary();
      if (library.state.error && !library.state.loading) {
        void library.loadPage(true);
      }
    } catch (error: unknown) {
      appData.backendError = errorMessage(error);
    }
  }

  async function loadAuxiliary(): Promise<void> {
    const [collections, tags, savedSearches, schema, jobs] = await Promise.allSettled([
      api.collections.list(), api.tags.list(), api.savedSearches.list(), api.health.schema(), api.jobs.list()
    ]);
    if (collections.status === 'fulfilled') appData.collections = collections.value;
    if (tags.status === 'fulfilled') appData.tags = tags.value;
    if (savedSearches.status === 'fulfilled') appData.savedSearches = savedSearches.value;
    if (schema.status === 'fulfilled') appData.schema = schema.value;
    if (jobs.status === 'fulfilled') {
      appData.jobs = jobs.value;
      if (hasActiveJobs()) startJobPolling();
    }
  }

  async function refreshAfterIndexRun(): Promise<void> {
    await library.loadPage(true);
    await loadAuxiliary();
    if (search.state.query.trim()) await search.execute(search.state.query, true);
  }

  function notify(message: string, kind: NoticeKind = 'info'): void {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    notices.push({ id, message, kind });
    window.setTimeout(() => { const index = notices.findIndex((notice) => notice.id === id); if (index >= 0) notices.splice(index, 1); }, kind === 'error' ? 6000 : 3500);
  }

  function closeModal(): void { modalKind = null; modalError = ''; settingsOrigin = false; }
  function openModal(kind: Exclude<ModalKind, null>): void { modalError = ''; modalKind = kind; }
  function openFromSettings(kind: Exclude<ModalKind, null>): void { settingsOrigin = true; modalError = ''; modalKind = kind; }
  function backToSettings(): void { settingsOrigin = false; modalError = ''; modalKind = 'settings'; }

  function openSettings(tab: SettingsSection = 'appearance'): void {
    settingsTab = tab;
    modalError = '';
    modalKind = 'settings';
  }

  function openImportDialog(format?: ImportFormat): void {
    importMinimized = false;
    modalError = '';
    if (format) importFormat = format;
    modalKind = 'import';
  }

  function openDocumentImportDialog(): void {
    if (!importQueue.state.running) resetImport();
    importFormat = 'document';
    openImportDialog();
  }

  function closeImportDialog(): void {
    if (importQueue.state.running) {
      importMinimized = true;
      modalKind = null;
      return;
    }
    importMinimized = false;
    closeModal();
  }

  function minimizeImport(): void {
    importMinimized = true;
    modalKind = null;
  }

  function restoreImport(): void {
    importMinimized = false;
    modalKind = 'import';
  }

  function handleSearch(value: string): void {
    search.cancel();
    search.state.query = value;
    if (searchTimer !== undefined) window.clearTimeout(searchTimer);
    searchTimer = window.setTimeout(() => {
      if (value.trim()) {
        workspace.setMode('search');
        void search.execute(value, true);
      } else {
        workspace.setMode('library');
        search.clear();
      }
    }, 220);
  }

  function changeSearchScope(scope: SearchScope): void { search.setScope(scope); if (search.state.query.trim()) void search.execute(search.state.query, true); }
  function loadMoreSearch(): void { if (search.state.hasMore && !search.state.loading) void search.execute(search.state.query, false); }

  async function selectItem(id: number, match?: SearchMatchResult): Promise<void> {
    workspace.state.inspectorOpen = true;
    workspace.persist();
    inspectorController?.abort();
    inspector.tabSerial += 1;
    inspector.itemId = id;
    inspector.attachments = null; inspector.chunks = null; inspector.notes = null; inspector.annotations = null; inspector.itemCollections = null; inspector.citations = null; inspector.citationItems = {}; inspector.enrichmentPreview = null; inspector.enrichmentHistory = null; inspector.error = '';
    appData.readerAttachment = null;
    appData.readerChunks = [];
    appData.readerLocator = match?.entity_kind === 'chunk' ? match.source_locator || null : null;
    if (match?.entity_kind === 'chunk') notify(`Text match${match.source_locator ? ` at ${match.source_locator}` : ''}. Files is ready for document context.`);
    await selection.select(id);
    if (selection.state.selectedId === id) {
      const tab = match?.entity_kind === 'chunk' ? 'files' : 'details';
      workspace.setTab(tab);
      await loadInspectorTab(tab, true);
    }
  }

  function loadMoreLibrary(): void { if (library.state.hasMore && !library.state.loading) void library.loadPage(false); }
  async function refreshLibrary(): Promise<void> { await library.loadPage(true); if (selection.state.selectedId) await selectItem(selection.state.selectedId); }
  async function refreshAfterConsole(): Promise<void> {
    await Promise.allSettled([refreshLibrary(), loadAuxiliary()]);
    if (search.state.query.trim()) await search.execute(search.state.query, true);
  }

  function applyLibraryFilters(filters: LibraryFilters): void {
    appData.selectedCollectionId = filters.collection_id ?? null;
    appData.selectedTagName = filters.tag ?? null;
    appData.contextNotice = '';
    library.setQuery({ ...filters });
    void library.loadPage(true);
  }

  function sortLibrary(field: LibrarySortField): void {
    const current = library.state.query.sort;
    const nextDirection = current === field ? library.state.query.direction === 'asc' ? 'desc' : 'asc' : 'asc';
    library.setQuery({ sort: field, direction: nextDirection });
    void library.loadPage(true);
  }

  async function loadInspectorTab(tab: InspectorTab, force = false): Promise<void> {
    const id = selection.state.selectedId;
    if (!id) return;
    const serial = ++inspector.tabSerial;
    inspector.error = '';
    if (!force && tab === 'files' && inspector.attachments && inspector.chunks) return;
    if (!force && tab === 'notes' && inspector.notes) return;
    if (!force && tab === 'organize' && inspector.itemCollections) return;
    if (!force && tab === 'annotations' && inspector.annotations) return;
    if (!force && tab === 'citations' && inspector.citations) return;
    if (!force && tab === 'enrich' && inspector.providers && inspector.enrichmentHistory) return;
    inspectorController?.abort();
    inspectorController = new AbortController();
    const signal = inspectorController.signal;
    inspector.loadingTab = true;
    try {
      if (tab === 'details') await selection.loadMetadata(true);
      if (tab === 'files') {
        const [attachments, chunks] = await Promise.all([api.attachments.list(id, signal), api.attachments.chunks(id, 0, 40, signal)]);
        if (serial === inspector.tabSerial) { inspector.attachments = attachments; inspector.chunks = chunks; }
      }
      if (tab === 'notes') {
        const notes = await api.notes.list(id, signal);
        if (notes[0]) notes[0] = await api.notes.get(notes[0].id, signal);
        if (serial === inspector.tabSerial) inspector.notes = notes;
      }
      if (tab === 'organize') { const itemCollections = await api.collections.itemCollections(id, signal); if (serial === inspector.tabSerial) inspector.itemCollections = itemCollections; }
      if (tab === 'annotations') { const annotations = await api.annotations.list(id, signal); if (serial === inspector.tabSerial) inspector.annotations = annotations; }
      if (tab === 'citations') {
        const citations = await api.citations.list(id, signal);
        const otherIds = [...new Set(citations.map((citation) => citation.citing_item_id === id ? citation.cited_item_id : citation.citing_item_id))].slice(0, 50);
        const citationItems: Record<number, ItemSummary> = {};
        await Promise.all(otherIds.map(async (otherId) => { try { citationItems[otherId] = await api.items.get(otherId, signal); } catch (error: unknown) { if (!isAbortError(error)) { /* a deleted linked item is still represented by its ID */ } } }));
        if (serial === inspector.tabSerial) { inspector.citations = citations; inspector.citationItems = citationItems; }
      }
      if (tab === 'enrich') {
        const [providers, history] = await Promise.all([api.enrichment.providers(signal), api.enrichment.history(id, 20, signal)]);
        if (serial === inspector.tabSerial) { inspector.providers = providers; inspector.enrichmentHistory = history; }
      }
    } catch (error: unknown) {
      if (!isAbortError(error) && serial === inspector.tabSerial) inspector.error = errorMessage(error);
    } finally {
      if (serial === inspector.tabSerial) inspector.loadingTab = false;
    }
  }

  function setTab(tab: InspectorTab): void { workspace.setTab(tab); void loadInspectorTab(tab); }

  function replaceCurrentItem(item: ItemSummary): void { library.replace(item); selection.setItem(item); }

  async function toggleStar(item: ItemSummary): Promise<void> {
    const updated = await runMutation(() => api.items.update(item.id, { starred: !item.starred }, item.version), 'Star state updated');
    if (updated) replaceCurrentItem(updated);
  }

  async function saveMetadata(metadata: CanonicalMetadata): Promise<void> {
    const item = selection.state.selectedItem;
    if (!item) return;
    inspector.saving = true; inspector.error = ''; selection.state.conflict = false;
    try {
      const result = await api.items.updateMetadata(item.id, metadata, item.version);
      replaceCurrentItem(result.item);
      selection.setMetadata(result.metadata);
      notify('Metadata saved', 'success');
    } catch (error: unknown) {
      if (isAPIError(error) && error.kind === 'conflict') {
        selection.state.conflict = true;
        inspector.error = 'This reference changed elsewhere. Reload before saving.';
      } else inspector.error = errorMessage(error);
      notify(inspector.error || errorMessage(error), 'error');
    } finally { inspector.saving = false; }
  }

  async function deleteCurrentItem(): Promise<void> {
    const item = selection.state.selectedItem;
    if (!item || !window.confirm(`Move “${item.title}” to Trash? You can restore it later.`)) return;
    inspector.saving = true;
    try {
      await api.items.moveToTrash(item.id);
      notify('Reference moved to Trash', 'success');
      inspectorController?.abort();
      inspector.tabSerial += 1;
      library.remove(item.id);
      await library.loadPage(true);
      if (search.state.query.trim()) await search.execute(search.state.query, true);
      appData.selectedIds = appData.selectedIds.filter((id) => id !== item.id);
      selection.clear();
      inspector.itemId = null;
    } catch (error: unknown) {
      inspector.error = errorMessage(error);
      notify(inspector.error, 'error');
    } finally {
      inspector.saving = false;
    }
  }

  async function runMutation<T>(work: () => Promise<T>, success?: string): Promise<T | undefined> {
    inspector.saving = true;
    try { const result = await work(); if (success) notify(success, 'success'); return result; }
    catch (error: unknown) { inspector.error = errorMessage(error); notify(inspector.error, 'error'); return undefined; }
    finally { inspector.saving = false; }
  }

  async function runCommand(work: () => Promise<unknown>, success?: string): Promise<boolean> {
    inspector.saving = true;
    try {
      await work();
      if (success) notify(success, 'success');
      return true;
    } catch (error: unknown) {
      inspector.error = errorMessage(error);
      notify(inspector.error, 'error');
      return false;
    } finally {
      inspector.saving = false;
    }
  }

  function toggleSelection(id: number, selected: boolean): void {
    appData.selectedIds = selected ? [...new Set([...appData.selectedIds, id])] : appData.selectedIds.filter((candidate) => candidate !== id);
  }
  function clearSelection(): void { appData.selectedIds = []; }

  async function runBatchStar(starred: boolean): Promise<void> {
    const ids = [...appData.selectedIds];
    inspector.saving = true;
    try {
      for (const id of ids) { const item = library.state.items.find((candidate) => candidate.id === id); if (item && item.starred !== starred) { const updated = await api.items.update(id, { starred }, item.version); library.replace(updated); if (selection.state.selectedId === id) selection.setItem(updated); } }
      notify(`${starred ? 'Starred' : 'Unstarred'} ${ids.length} reference${ids.length === 1 ? '' : 's'}`, 'success');
    } catch (error: unknown) { notify(errorMessage(error), 'error'); } finally { inspector.saving = false; }
  }

  async function runBatchDelete(): Promise<void> {
    const ids = [...appData.selectedIds];
    if (!ids.length || !window.confirm(`Move ${ids.length} selected reference${ids.length === 1 ? '' : 's'} to Trash? You can restore them later.`)) return;
    inspector.saving = true;
    try {
      for (const id of ids) { await api.items.moveToTrash(id); library.remove(id); }
      clearSelection();
      selection.clear();
      await library.loadPage(true);
      if (search.state.query.trim()) await search.execute(search.state.query, true);
      notify(`Moved ${ids.length} references to Trash`, 'success');
    }
    catch (error: unknown) { notify(errorMessage(error), 'error'); }
    finally { inspector.saving = false; }
  }

  async function loadTrash(): Promise<void> {
    trashLoading = true;
    trashError = '';
    try { trashItems = await api.items.listTrash(); }
    catch (error: unknown) { trashError = errorMessage(error); }
    finally { trashLoading = false; }
  }

  async function openTrash(): Promise<void> {
    workspace.setMode('trash');
    appData.selectedIds = [];
    selection.clear();
    inspector.itemId = null;
    await loadTrash();
  }

  async function restoreTrashedItem(item: ItemSummary): Promise<void> {
    try {
      await api.items.restore(item.id);
      trashItems = trashItems.filter((candidate) => candidate.id !== item.id);
      notify('Reference restored', 'success');
      await library.loadPage(true);
    } catch (error: unknown) { trashError = errorMessage(error); }
  }

  async function permanentlyDeleteTrashedItem(item: ItemSummary): Promise<void> {
    if (!window.confirm(`Permanently delete “${item.title}”? This cannot be undone.`)) return;
    try {
      await api.items.remove(item.id);
      trashItems = trashItems.filter((candidate) => candidate.id !== item.id);
      notify('Reference permanently deleted', 'success');
    } catch (error: unknown) { trashError = errorMessage(error); }
  }

  async function emptyTrash(): Promise<void> {
    const items = [...trashItems];
    if (!items.length || !window.confirm(`Permanently delete all ${items.length} reference${items.length === 1 ? '' : 's'} in Trash? This cannot be undone.`)) return;
    trashLoading = true;
    trashError = '';
    let deleted = 0;
    for (const item of items) {
      try {
        await api.items.remove(item.id);
        trashItems = trashItems.filter((candidate) => candidate.id !== item.id);
        deleted += 1;
      } catch (error: unknown) {
        trashError = errorMessage(error);
      }
    }
    trashLoading = false;
    if (!trashError) notify(`Permanently deleted ${deleted} references`, 'success');
    else notify(`Deleted ${deleted}; some references could not be removed from Trash`, 'error');
  }

  function openBatchCollection(): void { contextActionId = null; openModal('batch-collection'); }
  function openBatchTag(): void { contextActionId = null; openModal('batch-tag'); }
  async function assignCollection(): Promise<void> {
    const collectionId = contextActionId;
    if (!collectionId) return;
    const ids = [...appData.selectedIds];
    if (await runCommand(async () => { for (const id of ids) await api.collections.add(collectionId, id); }, 'Collection membership updated')) closeModal();
  }
  async function assignTag(): Promise<void> {
    const tagId = contextActionId;
    if (!tagId) return;
    const ids = [...appData.selectedIds];
    if (await runCommand(async () => { for (const id of ids) { await api.tags.addToItem(id, tagId); } }, 'Tag membership updated')) closeModal();
  }

  async function selectCollection(collection: Collection): Promise<void> {
    let selected = collection;
    try { selected = await api.collections.get(collection.id); }
    catch (error: unknown) { notify(errorMessage(error), 'error'); return; }
    appData.selectedCollectionId = selected.id; appData.selectedTagName = null;
    if (search.state.query.trim()) { search.setFilter({ ...search.state.filter, collection_id: selected.id, tag: undefined }); workspace.setMode('search'); void search.execute(search.state.query, true); }
    else { workspace.setMode('library'); applyLibraryFilters({ ...libraryFilters, collection_id: selected.id, tag: undefined }); }
  }
  function selectTag(tag: Tag): void {
    appData.selectedTagName = tag.name; appData.selectedCollectionId = null;
    if (search.state.query.trim()) { search.setFilter({ ...search.state.filter, tag: tag.name, collection_id: undefined }); workspace.setMode('search'); void search.execute(search.state.query, true); }
    else { workspace.setMode('library'); applyLibraryFilters({ ...libraryFilters, tag: tag.name, collection_id: undefined }); }
  }
  function showAllDocuments(): void {
    appData.selectedCollectionId = null;
    appData.selectedTagName = null;
    appData.contextNotice = '';
    search.setFilter({});
    if (search.state.query.trim()) { workspace.setMode('search'); void search.execute(search.state.query, true); }
    else { workspace.setMode('library'); library.clearQuery(); void library.loadPage(true); }
  }

  async function createReference(): Promise<void> {
    if (!newItem.title.trim()) { modalError = 'A title is required.'; return; }
    const item = await runMutation(() => api.items.create({ title: newItem.title.trim(), authors: splitList(newItem.authors), year: numberOrNull(newItem.year), document_type: newItem.document_type, doi: nullable(newItem.doi), journal: nullable(newItem.journal), abstract_text: nullable(newItem.abstract_text), tags: splitList(newItem.tags) }), 'Reference created');
    if (item) { closeModal(); newItem = blankItem(); await library.loadPage(true); await selectItem(item.id); }
  }

  async function saveCollection(): Promise<void> {
    if (!collectionName.trim()) { modalError = 'A collection name is required.'; return; }
    const collection = await runMutation(() => api.collections.create({ name: collectionName.trim(), description: nullable(collectionDescription), parent_id: collectionParentId }), 'Collection created');
    if (collection) { appData.collections = [...appData.collections, collection]; collectionName = ''; collectionDescription = ''; collectionParentId = null; closeModal(); if (contextActionId && currentItem) await loadInspectorTab('organize', true); }
  }
  async function saveTag(): Promise<void> {
    if (!tagName.trim()) { modalError = 'A tag name is required.'; return; }
    const tag = await runMutation(() => api.tags.create(tagName.trim()), 'Tag created');
    if (tag) {
      appData.tags = [...appData.tags, tag]; tagName = '';
      const itemId = contextActionId;
      closeModal();
      if (itemId) {
        try {
          await api.tags.addToItem(itemId, tag.id);
          const updated = await api.items.get(itemId);
          replaceCurrentItem(updated);
          await loadInspectorTab('organize', true);
        } catch (error: unknown) {
          inspector.error = errorMessage(error);
          notify(inspector.error, 'error');
        }
      }
    }
  }

  async function deleteCollection(collection: Collection): Promise<void> {
    if (!window.confirm(`Delete collection “${collection.name}” and its subcollections? References will remain in your library, but their collection memberships will be removed.`)) return;
    if (await runCommand(() => api.collections.remove(collection.id), 'Collection deleted')) {
      appData.collections = appData.collections.filter((candidate) => candidate.id !== collection.id);
      if (appData.selectedCollectionId === collection.id) showAllDocuments();
      if (currentItem) { inspector.itemCollections = null; await loadInspectorTab('organize', true); }
    }
  }

  async function deleteTag(tag: Tag): Promise<void> {
    if (!window.confirm(`Delete tag “${tag.name}”?`)) return;
    if (await runCommand(() => api.tags.remove(tag.id), 'Tag deleted')) {
      appData.tags = appData.tags.filter((candidate) => candidate.id !== tag.id);
      if (appData.selectedTagName === tag.name) showAllDocuments();
      if (currentItem) { const updated = await api.items.get(currentItem.id); replaceCurrentItem(updated); }
    }
  }

  async function importData(): Promise<void> {
    if (nativePaths.length) {
      if (importFiles.length || importText.trim()) {
        modalError = 'Index native paths separately from uploaded files or bibliography text.';
        return;
      }
      await startNativePathIndex();
      return;
    }
    if (!importFiles.length && !importText.trim()) { modalError = 'Choose files, a folder, or paste bibliography text.'; return; }
    modalError = '';
    try {
      if (importFiles.length > 0) {
        await startDocumentImport();
      } else if (importText.trim()) {
        const text = importText.trim();
        let fmt: 'bibtex' | 'ris' | 'csljson' = 'bibtex';
        if (text.startsWith('TY  -') || text.includes('\nTY  -')) fmt = 'ris';
        else if (text.startsWith('[') || text.startsWith('{')) fmt = 'csljson';
        const result = await api.importExport.importText(fmt, text);
        importResult = { imported: result.imported_count, errors: result.errors };
        notify(`Imported ${result.imported_count} record${result.imported_count === 1 ? '' : 's'}`, result.errors.length ? 'info' : 'success');
        await library.loadPage(true); await loadAuxiliary();
        if (search.state.query.trim()) await search.execute(search.state.query, true);
      }
    } catch (error: unknown) { modalError = errorMessage(error); notify(modalError, 'error'); }
  }

  async function startDocumentImport(): Promise<void> {
    if (!importFiles.length) { modalError = 'Choose at least one supported file or folder.'; return; }
    let collectionId: number | null = null;
    if (importCollectionMode === 'existing') {
      collectionId = importCollectionId;
      if (!collectionId) { modalError = 'Choose an existing collection or select None.'; return; }
    }
    if (importCollectionMode === 'new') {
      if (!importNewCollectionName.trim()) { modalError = 'Enter a name for the new collection.'; return; }
      const collection = await runMutation(() => api.collections.create({ name: importNewCollectionName.trim() }), 'Collection created');
      if (!collection) return;
      appData.collections = [...appData.collections, collection];
      collectionId = collection.id;
    }
    const files = [...importFiles];
    importFiles = [];
    const summary = await importQueue.start(files, collectionId);
    if (summary.completed || summary.duplicates) notify(`${summary.completed + summary.duplicates} item${summary.completed + summary.duplicates === 1 ? '' : 's'} processed${summary.duplicates ? ` · ${summary.duplicates} duplicate${summary.duplicates === 1 ? '' : 's'}` : ''}`, summary.errors ? 'info' : 'success');
    if (summary.errors) notify(`${summary.errors} import error${summary.errors === 1 ? '' : 's'} reported in the tray`, 'error');
    if (summary.cancelled) notify(`${summary.cancelled} import${summary.cancelled === 1 ? '' : 's'} cancelled`, 'info');
    await library.loadPage(true); await loadAuxiliary();
    if (search.state.query.trim()) await search.execute(search.state.query, true);
  }

  function addNativePaths(paths: string[]): void {
    if (!paths.length) return;
    importFiles = [];
    nativePaths = [...new Set([...nativePaths, ...paths])];
    modalError = '';
  }

  async function pickNativeFiles(): Promise<void> {
    if (!isDesktopRuntime() || nativeIndexing) return;
    try {
      addNativePaths(await pickDesktopFiles());
    } catch (error: unknown) {
      modalError = errorMessage(error);
      notify(modalError, 'error');
    }
  }

  async function pickNativeFolders(): Promise<void> {
    if (!isDesktopRuntime() || nativeIndexing) return;
    modalError = '';
    try {
      addNativePaths(await pickDesktopFolders());
    } catch (error: unknown) {
      modalError = errorMessage(error);
      notify(modalError, 'error');
    }
  }

  function clearNativePaths(): void {
    if (nativeIndexing) return;
    nativePaths = [];
  }

  async function startNativePathIndex(): Promise<void> {
    if (!nativePaths.length) {
      modalError = 'Choose at least one native file or folder to index.';
      return;
    }
    if (importCollectionMode !== 'none') {
      modalError = 'Collection assignment is available for uploaded files; select None before indexing native paths.';
      return;
    }
    const paths = [...nativePaths];
    modalError = '';
    try {
      await indexing.start(paths, { copy: copyNativePaths });
      nativePaths = [];
      notify(`Background indexing started for ${paths.length} selected path${paths.length === 1 ? '' : 's'}.`, 'info');
      importMinimized = true;
      modalKind = null;
    } catch (error: unknown) {
      modalError = errorMessage(error);
      notify(modalError, 'error');
    }
  }

  function isSupportedImportFile(file: File): boolean {
    return /\.(pdf|epub|txt|text|html?|docx|doc|md|markdown|tex|latex|bib|bibtex|ris|json|csljson)$/i.test(file.name);
  }

  function setImportFiles(files: FileList | File[]): void {
    const selected = Array.from(files);
    const folderFiles = selected.filter((file) => {
      const path = (file as File & { webkitRelativePath?: string }).webkitRelativePath;
      return path !== undefined && path !== '';
    });
    if (folderFiles.length > 0) {
      void applyIgnoreManifest(folderFiles, selected.length === folderFiles.length);
      return;
    }
    applySupported(selected);
  }

  async function applyIgnoreManifest(folderFiles: File[], allFolder: boolean): Promise<void> {
    try {
      const { filterFolderUpload } = await import('../lib/nibIgnore');
      const result = await filterFolderUpload(folderFiles);
      if (result.manifestError) {
        modalError = result.manifestError;
        importFiles = [];
        return;
      }
      if (result.ignored > 0) {
        notify(`${result.ignored} file${result.ignored === 1 ? '' : 's'} skipped via .nib_ignore`, 'info');
      }
      applySupported(result.files);
      if (allFolder && result.files.length === 0) {
        modalError = 'All files in the folder are excluded by .nib_ignore.';
      }
    } catch (error: unknown) {
      modalError = `Failed to read .nib_ignore: ${errorMessage(error)}`;
      importFiles = [];
    }
  }

  function applySupported(selected: File[]): void {
    const supported = selected.filter(isSupportedImportFile);
    if (selected.length > 0 && supported.length === 0) {
      modalError = `None of the selected ${selected.length} file(s) are supported. Supported formats: PDF, EPUB, DOCX, Markdown, Text, HTML, BibTeX, RIS, CSL-JSON.`;
      importFiles = [];
      return;
    }
    if (supported.length !== selected.length) {
      modalError = `${selected.length - supported.length} unsupported file${selected.length - supported.length === 1 ? '' : 's'} skipped.`;
    } else {
      modalError = '';
    }
    importFiles = supported;
    importResult = null;
  }

  function setImportFormat(format: ImportFormat): void {
    importFormat = format;
    importFiles = [];
    importResult = null;
    modalError = '';
  }

  async function exportData(): Promise<void> {
    let ids: number[] = [];
    if (exportScope === 'selected' && appData.selectedIds.length) {
      ids = appData.selectedIds;
    } else if (exportScope === 'search' && search.state.results.length) {
      ids = search.state.results.map((r) => r.item_id);
    } else if (exportScope === 'current' && currentItem) {
      ids = [currentItem.id];
    } else {
      // Entire library -> empty array signals backend to export all
      ids = [];
    }
    const result = await runMutation(() => api.importExport.export(exportFormat, ids), 'Export generated');
    if (result) {
      const extension = exportFormat === 'csljson' ? 'json' : exportFormat === 'ris' ? 'ris' : 'bib';
      const mime = exportFormat === 'csljson' ? 'application/json' : exportFormat === 'ris' ? 'text/plain' : 'application/x-bibtex';
      downloadText(`nib-export.${extension}`, result.content, mime);
      for (const warning of result.warnings ?? []) notify(warning);
      closeModal();
    }
  }

  async function exportBackupData(): Promise<void> {
    const archive = await runMutation(() => api.importExport.backup(), 'Backup generated');
    if (archive) {
      downloadBlob('nib-backup.nib', archive);
      closeModal();
    }
  }

  async function copyCitation(): Promise<void> {
    if (!currentItem) return;
    const style = window.prompt('Citation style (apa, mla, chicago):', 'apa')?.trim().toLowerCase() as 'apa' | 'mla' | 'chicago' | undefined;
    if (!style || !['apa', 'mla', 'chicago'].includes(style)) return;
    const result = await runMutation(() => api.importExport.cite(currentItem.id, style), 'Citation generated');
    if (!result) return;
    try {
      await navigator.clipboard.writeText(result.citation);
      notify('Citation copied', 'success');
    } catch (error: unknown) {
      inspector.error = errorMessage(error);
      notify(`Citation generated, but copying failed: ${inspector.error}`, 'error');
    }
  }

  async function uploadAttachment(file: File): Promise<void> {
    const id = selection.state.selectedId;
    if (!id) return;
    const maxBytes = appData.health?.max_upload_bytes ?? DEFAULT_MAX_UPLOAD_BYTES;
    if (file.size > maxBytes) {
      const maxMiB = Math.round(maxBytes / (1024 * 1024));
      notify(`File exceeds the ${maxMiB} MiB upload limit`, 'error');
      return;
    }
    const result = await runMutation(() => api.attachments.upload(id, file), 'Attachment uploaded and sent for extraction');
    if (result) { inspector.attachments = null; inspector.chunks = null; await loadInspectorTab('files', true); await loadJobsAndPoll(); }
  }
  async function openAttachmentById(attachmentId: number): Promise<void> {
    try {
      await api.attachments.open(attachmentId);
    } catch (error: unknown) {
      notify(errorMessage(error), 'error');
    }
  }

  async function openOriginalAttachment(itemId: number): Promise<void> {
    try {
      const attachments = await api.attachments.list(itemId);
      const original = attachments[0];
      if (!original) {
        notify('This reference has no attachment to open', 'error');
        return;
      }
      await api.attachments.open(original.id);
    } catch (error: unknown) {
      notify(errorMessage(error), 'error');
    }
  }

  async function openReferenceDocument(itemId: number): Promise<void> {
    await openOriginalAttachment(itemId);
  }

  async function openAttachment(attachment: Attachment): Promise<void> {
    try {
      await api.attachments.open(attachment.id);
    } catch (error: unknown) {
      notify(errorMessage(error), 'error');
    }
  }

  async function deleteAttachment(attachment: Attachment): Promise<void> {
    if (window.confirm('Delete this attachment?')) {
      const removed = await runCommand(() => api.attachments.remove(attachment.id), 'Attachment deleted');
      if (removed) {
        inspector.attachments = null;
        inspector.chunks = null;
        await loadInspectorTab('files', true);
      }
    }
  }

  async function loadMoreChunks(): Promise<void> {
    const id = selection.state.selectedId;
    const pageBefore = inspector.chunks;
    if (!id || !pageBefore?.has_more) return;
    inspectorController?.abort();
    inspectorController = new AbortController();
    const serial = inspector.tabSerial;
    try {
      const page = await api.attachments.chunks(id, pageBefore.next_after, 40, inspectorController.signal);
      if (serial === inspector.tabSerial && selection.state.selectedId === id) {
        inspector.chunks = { chunks: [...pageBefore.chunks, ...page.chunks], has_more: page.has_more, next_after: page.next_after };
      }
    } catch (error: unknown) {
      if (!isAbortError(error) && serial === inspector.tabSerial) inspector.error = errorMessage(error);
    }
  }

  async function createNote(content: string): Promise<boolean> { const id = selection.state.selectedId; if (!id) return false; const saved = await runCommand(() => api.notes.create(id, content), 'Note added'); if (saved) await loadInspectorTab('notes', true); return saved; }
  async function updateNote(note: Note, content: string): Promise<boolean> { const saved = await runCommand(() => api.notes.update(note.id, content), 'Note updated'); if (saved) await loadInspectorTab('notes', true); return saved; }
  async function deleteNote(note: Note): Promise<void> { if (window.confirm('Delete this note?')) { if (await runCommand(() => api.notes.remove(note.id), 'Note deleted')) await loadInspectorTab('notes', true); } }
  async function createAnnotation(page: number | null, highlight: string | null, comment: string | null): Promise<boolean> { const id = selection.state.selectedId; if (!id) return false; const saved = await runCommand(() => api.annotations.create({ item_id: id, page, highlight, comment }), 'Annotation saved'); if (saved) await loadInspectorTab('annotations', true); return saved; }
  async function deleteAnnotation(annotation: Annotation): Promise<void> { if (await runCommand(() => api.annotations.remove(annotation.id), 'Annotation deleted')) await loadInspectorTab('annotations', true); }
  async function addCollection(id: number): Promise<void> { const itemId = selection.state.selectedId; if (!itemId) return; if (await runCommand(() => api.collections.add(id, itemId), 'Added to collection')) { inspector.itemCollections = null; await loadInspectorTab('organize', true); } }
  async function removeCollection(id: number): Promise<void> { const itemId = selection.state.selectedId; if (!itemId) return; if (await runCommand(() => api.collections.removeItem(id, itemId), 'Removed from collection')) { inspector.itemCollections = null; await loadInspectorTab('organize', true); } }
  async function addTag(id: number): Promise<void> { const itemId = selection.state.selectedId; if (!itemId) return; if (await runCommand(() => api.tags.addToItem(itemId, id), 'Tag added')) { const updated = await api.items.get(itemId); replaceCurrentItem(updated); await loadInspectorTab('organize', true); } }
  async function removeTag(id: number): Promise<void> { const itemId = selection.state.selectedId; if (!itemId) return; if (await runCommand(() => api.tags.removeFromItem(itemId, id), 'Tag removed')) { const updated = await api.items.get(itemId); replaceCurrentItem(updated); await loadInspectorTab('organize', true); } }

  async function createCitationLink(otherId: number, direction: 'citing' | 'cited'): Promise<void> {
    const id = selection.state.selectedId;
    if (!id) return;
    const citingId = direction === 'citing' ? id : otherId;
    const citedId = direction === 'citing' ? otherId : id;
    if (await runCommand(() => api.citations.create(citingId, citedId), 'Citation link added')) await loadInspectorTab('citations', true);
  }

  async function deleteCitationLink(citation: CitationEdge): Promise<void> {
    if (await runCommand(() => api.citations.remove(citation.id), 'Citation link deleted')) await loadInspectorTab('citations', true);
  }

  async function previewEnrichment(provider: string): Promise<void> {
    const id = selection.state.selectedId;
    if (!id) return;
    inspector.enrichmentPreview = null;
    const result = await runMutation(() => api.enrichment.preview(id, provider), 'Enrichment preview ready');
    if (result) inspector.enrichmentPreview = result;
  }

  async function applyEnrichment(fields: string[], runId: number): Promise<void> {
    const id = selection.state.selectedId;
    const item = selection.state.selectedItem;
    if (!id || !item) return;
    inspector.saving = true;
    inspector.error = '';
    try {
      const result = await api.enrichment.apply(id, runId, fields, item.version);
      replaceCurrentItem(result.item);
      inspector.enrichmentPreview = null;
      notify(`Applied ${result.applied_fields.length} field(s)`, 'success');
      await loadInspectorTab('enrich', true);
      selection.state.metadata = null;
      await selection.loadMetadata(true);
    } catch (error: unknown) {
      if (isAPIError(error) && error.kind === 'conflict') selection.state.conflict = true;
      inspector.error = errorMessage(error);
      notify(inspector.error, 'error');
    } finally {
      inspector.saving = false;
    }
  }

  async function enrichAllLibrary() {
    inspector.error = '';
    try {
      const stats = await api.enrichment.enrichAll();
      notify(`Enrichment finished: ${stats.enriched_items} updated, ${stats.unchanged_items} unchanged, ${stats.failed_items} failed (of ${stats.total_items})`, stats.failed_items > 0 ? 'error' : 'success');
      await library.loadPage(true);
      return stats;
    } catch (error: unknown) {
      const message = errorMessage(error);
      inspector.error = message;
      notify(message, 'error');
      return undefined;
    }
  }

  function openNewCollection(parent?: Collection): void { contextActionId = selection.state.selectedId; collectionName = ''; collectionDescription = ''; collectionParentId = parent?.id ?? null; openModal('collection'); }
  function openNewTag(): void { contextActionId = selection.state.selectedId; tagName = ''; openModal('tag'); }

  async function saveSearch(): Promise<void> {
    if (!saveSearchName.trim() || !search.state.query.trim()) { modalError = 'Enter a name for the current search.'; return; }
    const saved = await runMutation(() => api.savedSearches.create(saveSearchName.trim(), { query: search.state.query.trim(), scope: search.state.scope, filter: search.state.filter, page: { limit: 80, offset: 0 } }), 'Search saved');
    if (saved) { appData.savedSearches = [...appData.savedSearches, saved]; saveSearchName = ''; closeModal(); }
  }
  async function deleteSavedSearch(id: number): Promise<void> {
    if (await runCommand(() => api.savedSearches.remove(id), 'Saved search deleted')) appData.savedSearches = appData.savedSearches.filter((saved) => saved.id !== id);
  }
  function runSavedSearch(saved: SavedSearch): void { search.setScope(saved.query.scope); search.setFilter(saved.query.filter); handleSearch(saved.query.query); workspace.setMode('search'); }
  function openSaveSearch(): void { saveSearchName = search.state.query.trim().slice(0, 80); openModal('save-search'); }

  function openSearchOptions(): void { searchOptionsScope = search.state.scope; searchOptionsTag = String(search.state.filter.tag ?? ''); searchOptionsCollection = String(search.state.filter.collection_id ?? ''); searchOptionsStarred = search.state.filter.starred === true; openModal('search-options'); }
  function applySearchOptions(): void {
    const filter: SearchFilter = {};
    if (searchOptionsTag.trim()) filter.tag = searchOptionsTag.trim();
    if (searchOptionsCollection) filter.collection_id = Number(searchOptionsCollection);
    if (searchOptionsStarred) filter.starred = true;
    search.setScope(searchOptionsScope); search.setFilter(filter); closeModal(); if (search.state.query.trim()) { workspace.setMode('search'); void search.execute(search.state.query, true); } else notify('Search options saved');
  }

  async function loadJobs(): Promise<void> { try { appData.jobs = await api.jobs.list(); } catch (error: unknown) { notify(errorMessage(error), 'error'); } }
  async function loadJobsAndPoll(): Promise<void> { await loadJobs(); if (hasActiveJobs()) startJobPolling(); }
  function hasActiveJobs(): boolean { return appData.jobs.some((job) => job.status === 'queued' || job.status === 'pending' || job.status === 'running'); }
  function startJobPolling(): void {
    jobPollRemaining = 20;
    if (jobPollTimer === undefined) void pollJobs();
  }
  async function pollJobs(): Promise<void> {
    if (jobPollRemaining <= 0) return;
    jobPollRemaining -= 1;
    await loadJobs();
    if (hasActiveJobs() && jobPollRemaining > 0) jobPollTimer = window.setTimeout(() => { jobPollTimer = undefined; void pollJobs(); }, 1500);
  }
  async function retryJob(job: Job): Promise<void> {
    const retried = await runMutation(() => api.jobs.retry(job.id), 'Job requeued');
    if (retried) {
      const current = await runMutation(() => api.jobs.get(job.id));
      if (current) appData.jobs = appData.jobs.map((candidate) => candidate.id === current.id ? current : candidate);
    }
    await loadJobsAndPoll();
  }
	async function loadDuplicates(): Promise<void> { try { appData.duplicates = await api.jobs.duplicates(); } catch (error: unknown) { modalError = errorMessage(error); } }
	async function loadDuplicateReviews(): Promise<void> {
		try {
			const result = await api.maintenance.previewDuplicateReviews();
			appData.duplicateReviews = result.reviews;
		} catch (error: unknown) { modalError = errorMessage(error); }
	}
	async function resolveDuplicateReview(review: DuplicateReview, decision: 'keep_left' | 'keep_right' | 'keep_both'): Promise<void> {
		if (!window.confirm(`Resolve review #${review.id} as ${decision.replaceAll('_', ' ')}?`)) return;
		const result = await runMutation(() => api.maintenance.resolveDuplicateReview(review.id, decision, true, review.left_version, review.right_version), 'Duplicate review resolved');
		if (result) { await library.loadPage(true); await loadDuplicateReviews(); }
	}
	async function loadFilenameProposals(): Promise<void> {
		try {
			const result = await api.maintenance.previewFilenameProposals();
			appData.filenameProposals = result.proposals;
		} catch (error: unknown) { modalError = errorMessage(error); }
	}
	async function applyFilenameProposals(): Promise<void> {
		const ids = appData.filenameProposals.filter((proposal) => proposal.id > 0 && proposal.status === 'ready').map((proposal) => proposal.id);
		if (!ids.length || !window.confirm(`Apply ${ids.length} filename proposal${ids.length === 1 ? '' : 's'}? Nib will not overwrite existing files.`)) return;
		const result = await runMutation(() => api.maintenance.applyFilenameProposals(ids, true), 'Filename proposals applied');
		if (result) await loadFilenameProposals();
	}
  async function rebuild(): Promise<void> {
    const result = await runMutation(() => api.search.rebuild(), 'FTS shadow tables rebuilt');
    if (result && search.state.query.trim()) await search.execute(search.state.query, true);
  }
  async function purgeDatabase(): Promise<void> {
    if (nativeIndexing) {
      notify('Wait for background indexing to finish before purging the database.', 'error');
      return;
    }
    const report = await runMutation(() => api.maintenance.purge(true));
    if (!report) return;

    clearSelection();
    selection.clear();
    inspector.itemId = null;
    appData.selectedCollectionId = null;
    appData.selectedTagName = null;
    search.clear();
    workspace.setMode('library');
    closeModal();
    await Promise.allSettled([library.loadPage(true), loadAuxiliary()]);
    const detail = report.cleanup_errors.length
      ? `Database purged with ${report.cleanup_errors.length} cleanup warning${report.cleanup_errors.length === 1 ? '' : 's'}.`
      : `Database purged: ${report.library_items} reference${report.library_items === 1 ? '' : 's'} removed.`;
    notify(detail, report.cleanup_errors.length ? 'info' : 'success');
  }
  async function lookup(): Promise<void> { if (!lookupDoi.trim() && !lookupTitle.trim()) { modalError = 'Provide a DOI or title.'; return; } const result = await runMutation(() => api.enrichment.lookup(lookupDoi.trim(), lookupTitle.trim()), 'Metadata lookup completed'); if (result) appData.lookupResult = result; }
  async function createFromLookup(): Promise<void> { const metadata = appData.lookupResult?.metadata; if (!metadata?.title) return; const item = await runMutation(() => api.items.create({ title: metadata.title, authors: metadata.authors, year: metadata.year, document_type: metadata.source_type ?? 'other', doi: metadata.doi, isbn: metadata.isbn, journal: metadata.journal, abstract_text: metadata.abstract_text, publisher: metadata.publisher, url: metadata.url, tags: metadata.topics }), 'Reference created from lookup'); if (item) { closeModal(); appData.lookupResult = null; await library.loadPage(true); await selectItem(item.id); } }
  async function openStatus(): Promise<void> { openModal('status'); try { const [health, schema, metrics] = await Promise.all([api.health.health(), api.health.schema(), api.health.metrics()]); appData.health = health; appData.schema = schema; appData.metrics = metrics.split('\n').filter((line) => line && !line.startsWith('#')).slice(0, 14).join('\n'); } catch (error: unknown) { modalError = errorMessage(error); } }

  function handleGlobalKeydown(event: KeyboardEvent): void {
    if (isTextInput(event.target)) return;
    const target = event.target instanceof HTMLElement ? event.target : null;
    if (target?.closest('dialog, [role="dialog"]')) return;
    if (isShortcut(event, 'search')) { event.preventDefault(); document.querySelector<HTMLInputElement>('.header-search input')?.focus(); return; }
    if (isShortcut(event, 'sidebar')) { event.preventDefault(); workspace.toggleSidebar(); return; }
    if (isShortcut(event, 'inspector')) { event.preventDefault(); workspace.toggleInspector(); return; }
    if (isShortcut(event, 'console')) { event.preventDefault(); consoleOpen = !consoleOpen; return; }
    if (isShortcut(event, 'help')) { event.preventDefault(); openSettings('help'); return; }
    if (isShortcut(event, 'new')) { event.preventDefault(); newItem = blankItem(); openModal('add'); return; }
    if (isShortcut(event, 'save') && workspace.state.inspectorTab === 'details' && selection.state.metadata) { event.preventDefault(); void saveMetadata(selection.state.metadata); return; }
    if (isShortcut(event, 'delete') && selection.state.selectedId) { event.preventDefault(); void deleteCurrentItem(); return; }
    if (isShortcut(event, 'escape')) { if (consoleOpen) consoleOpen = false; else if (modalKind && modalKind !== 'import') closeModal(); else if (modalKind === 'import') closeImportDialog(); }
  }

  let consoleResizing = $state(false);
  function startConsoleResize(event: PointerEvent): void { event.preventDefault(); consoleResizing = true; }
  function stopConsoleResize(): void { consoleResizing = false; }
  function resizeConsole(event: PointerEvent): void {
    if (!consoleResizing) return;
    const statusHeight = document.querySelector('.statusbar')?.getBoundingClientRect().height ?? 0;
    workspace.setConsoleHeight(window.innerHeight - event.clientY - statusHeight);
  }
  function resizeConsoleKey(event: KeyboardEvent): void {
    if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
    event.preventDefault();
    workspace.setConsoleHeight(workspace.state.consoleHeight + (event.key === 'ArrowUp' ? 16 : -16));
  }

  function resetNewItem(): void { newItem = blankItem(); modalError = ''; }
  function resetImport(): void {
    importFormat = 'document';
    importText = '';
    importFiles = [];
    importResult = null;
    nativePaths = [];
    indexing.clear();
    copyNativePaths = false;
    importCollectionMode = 'none';
    importCollectionId = null;
    importNewCollectionName = '';
    modalError = '';
  }

  function blankItem(): DraftItem {
    return { title: '', authors: '', year: '', document_type: 'article', doi: '', journal: '', abstract_text: '', tags: '' };
  }

  function splitList(value: string): string[] { return value.split(/\r?\n|,/).map((entry) => entry.trim()).filter(Boolean); }
  function nullable(value: string): string | null { const normalized = value.trim(); return normalized || null; }
  function numberOrNull(value: string | number | null | undefined): number | null {
    const normalized = typeof value === 'number' ? String(value) : (value ?? '').trim();
    const parsed = Number(normalized);
    return normalized && Number.isFinite(parsed) ? parsed : null;
  }

  function isAbortError(error: unknown): boolean {
    return error instanceof DOMException && error.name === 'AbortError';
  }

  function isIndexRunActive(status: string | undefined): boolean {
    return status === 'queued' || status === 'running' || status === 'cancelling';
  }
</script>

<AppShell sidebarOpen={workspace.state.sidebarOpen} inspectorOpen={workspace.state.inspectorOpen} sidebarWidth={workspace.state.sidebarWidth} inspectorWidth={workspace.state.inspectorWidth} onsidebarresize={workspace.setSidebarWidth} oninspectorresize={workspace.setInspectorWidth}>
  <Toolbar query={search.state.query} {loading} onsearch={handleSearch} onadd={() => { resetNewItem(); openModal('add'); }} onimport={() => { if (!importQueue.state.running) resetImport(); openImportDialog(); }} onsettings={() => openSettings()} ontogglesidebar={workspace.toggleSidebar} ontoggleinspector={workspace.toggleInspector} />

  <aside class="sidebar"><Sidebar mode={workspace.state.mode} collections={appData.collections} tags={appData.tags} savedSearches={appData.savedSearches} selectedCollectionId={appData.selectedCollectionId} selectedTagName={appData.selectedTagName} onmode={(mode) => { workspace.setMode(mode); if (mode === 'library') showAllDocuments(); }} ontrash={() => void openTrash()} oncollection={selectCollection} ontag={selectTag} onsavedsearch={runSavedSearch} onnewcollection={openNewCollection} onremovecollection={deleteCollection} onnewtag={openNewTag} onremovetag={deleteTag} onsavedsearches={() => openModal('saved-searches')} /></aside>

  <main class="main" class:console-open={consoleOpen} class:console-resizing={consoleResizing} style={`--console-h:${workspace.state.consoleHeight}px`}>
    <div class="library-toolbar">
      <div class="context-title"><strong>{currentTitle}</strong><span>{currentMeta}</span></div>
      {#if selectedCount}
        <div class="batch-toolbar">
          <span class="batch-count">{selectedCount} selected</span>
          <button class="btn" type="button" onclick={() => void runBatchStar(true)}>Star</button>
          <button class="btn" type="button" onclick={() => void runBatchStar(false)}>Unstar</button>
          <button class="btn" type="button" onclick={openBatchCollection}>Collection</button>
          <button class="btn" type="button" onclick={openBatchTag}>Tag</button>
          <button class="btn" type="button" onclick={() => openModal('export')}>Export</button>
          <button class="btn danger" type="button" onclick={() => void runBatchDelete()}>Delete</button>
          <button class="btn ghost" type="button" onclick={clearSelection}>Clear</button>
        </div>
      {/if}
      {#if workspace.state.mode === 'search'}
        <button class="btn ghost" type="button" onclick={openSearchOptions}>
          <Icon name="settings" size={14} /><span class="desktop-only">Search options</span>
        </button>
      {:else if workspace.state.mode === 'library'}
        <LibraryControls
          columns={libraryView.state.visibleColumns}
          widths={libraryView.state.widths}
          filters={libraryFilters}
          collections={appData.collections}
          tags={appData.tags}
          documentTypes={documentTypes}
          oncolumn={libraryView.setColumnVisible}
          onwidth={libraryView.setColumnWidth}
          onfilters={applyLibraryFilters}
          onresetcolumns={libraryView.reset}
        />
      {:else}
        <span class="muted">Trash · {trashItems.length} references</span>
      {/if}
      <button class="btn ghost" type="button" aria-label={workspace.state.mode === 'trash' ? 'Refresh Trash' : 'Refresh library'} onclick={() => workspace.state.mode === 'trash' ? void loadTrash() : void refreshLibrary()}>
        <Icon name="refresh" size={14} />
      </button>
      <button class="btn ghost desktop-only" type="button" onclick={() => openModal('export')}>
        <Icon name="download" size={14} /> Export
      </button>
      <div class="view-toggle" aria-label="Library view">
        <button class:active={workspace.state.view === 'table'} type="button" aria-label="Table view" onclick={() => workspace.setView('table')}>
          <Icon name="columns" size={14} />
        </button>
        <button class:active={workspace.state.view === 'cards'} type="button" aria-label="Card view" onclick={() => workspace.setView('cards')}>
          <Icon name="grid" size={14} />
        </button>
      </div>
    </div>
    {#if appData.contextNotice}
      <div class="context-notice">
        <Icon name="info" size={14} />
        <span>{appData.contextNotice}</span>
        <button class="btn ghost" type="button" onclick={() => appData.contextNotice = ''}>Dismiss</button>
      </div>
    {/if}

    {#if workspace.state.mode === 'search'}
      <SearchResults
        query={search.state.executedQuery || search.state.query}
        scope={search.state.scope}
        results={search.state.results}
        loading={search.state.loading}
        error={search.state.error}
        hasMore={search.state.hasMore}
        candidateLimited={search.state.candidateLimited}
        onscope={changeSearchScope}
        onloadmore={loadMoreSearch}
        onselect={selectItem}
        onretry={() => void search.execute(search.state.query, true)}
        onsave={openSaveSearch}
      />
    {:else if workspace.state.mode === 'trash'}
      <TrashView items={trashItems} loading={trashLoading} error={trashError} onrefresh={() => void loadTrash()} onrestore={(item) => void restoreTrashedItem(item)} ondelete={(item) => void permanentlyDeleteTrashedItem(item)} onempty={() => void emptyTrash()} />
    {:else}
      <LibraryView
        items={library.state.items}
        columns={libraryView.state.visibleColumns}
        widths={libraryView.state.widths}
        selectedId={selection.state.selectedId}
        selectedIds={appData.selectedIds}
        loading={library.state.loading}
        error={library.state.error}
        hasMore={library.state.hasMore}
        view={workspace.state.view}
        rowDensity={workspace.state.rowDensity}
        sort={library.state.query.sort ?? 'id'}
        direction={library.state.query.direction ?? 'asc'}
        onselect={selectItem}
        onopen={(id) => void openReferenceDocument(id)}
        ontoggle={toggleSelection}
        onstar={toggleStar}
        onloadmore={loadMoreLibrary}
        onretry={() => void library.loadPage(true)}
        onadd={() => { resetNewItem(); openModal('add'); }}
        onsort={sortLibrary}
        onwidth={libraryView.setColumnWidth}
      />
    {/if}

    {#if consoleOpen}
      <button class="console-resizer" type="button" aria-label="Resize browser terminal" onpointerdown={startConsoleResize} onkeydown={resizeConsoleKey}></button>
      <CommandConsole open={consoleOpen} {api} onclose={() => consoleOpen = false} onselect={selectItem} onsettings={() => openSettings()} onimport={openImportDialog} onimportdocuments={openDocumentImportDialog} onjobs={() => { void loadJobsAndPoll(); openModal('jobs'); }} onstatus={openStatus} onrefresh={() => { void refreshAfterConsole(); }} />
    {/if}
  </main>

  <div class="inspector">
    <InspectorPane
      item={currentItem}
      tab={workspace.state.inspectorTab}
      metadata={selection.state.metadata}
      schema={appData.schema}
      attachments={inspector.attachments}
      chunks={inspector.chunks}
      notes={inspector.notes}
      annotations={inspector.annotations}
      itemCollections={inspector.itemCollections}
      citations={inspector.citations}
      citationItems={inspector.citationItems}
      providers={inspector.providers}
      enrichmentPreview={inspector.enrichmentPreview}
      enrichmentHistory={inspector.enrichmentHistory}
      loadingTab={inspector.loadingTab || selection.state.metadataLoading}
      saving={inspector.saving}
      error={inspector.error}
      metadataError={selection.state.metadataError}
      conflict={selection.state.conflict}
      collections={appData.collections}
      tags={appData.tags}
      ontab={setTab}
      onloadtab={loadInspectorTab}
      onreloadmetadata={() => { selection.state.metadata = null; void loadInspectorTab('details', true); }}
      onsavemetadata={saveMetadata}
      ondeleteitem={() => void deleteCurrentItem()}
      oncopycitation={() => void copyCitation()}
      onupload={uploadAttachment}
      onopenattachment={openAttachment}
      ondeleteattachment={deleteAttachment}
      onmorechunks={loadMoreChunks}
      oncreateNote={createNote}
      onupdateNote={updateNote}
      ondeleteNote={deleteNote}
      oncreateAnnotation={createAnnotation}
      ondeleteAnnotation={deleteAnnotation}
      onaddCollection={addCollection}
      onremoveCollection={removeCollection}
      onaddTag={addTag}
      onremoveTag={removeTag}
      onnewCollection={openNewCollection}
      onnewTag={openNewTag}
      oncreateCitation={createCitationLink}
      ondeleteCitation={deleteCitationLink}
      onpreviewEnrichment={previewEnrichment}
      onapplyEnrichment={applyEnrichment}
      onhistory={() => void loadInspectorTab('enrich', true)}
      onenrichall={enrichAllLibrary}
    />
  </div>

  <StatusBar health={appData.health} backendError={appData.backendError} itemCount={library.state.items.length} selectedCount={selectedCount} jobs={appData.jobs} onjobs={() => { void loadJobsAndPoll(); openModal('jobs'); }} />
</AppShell>

<ImportTray state={importQueue.state} indexing={indexing.state.run} onrestore={restoreImport} oncancel={importQueue.cancel} onclear={importQueue.clear} oncancelindexing={() => void indexing.cancel()} onclearindexing={indexing.clear} />

{#if modalKind === 'add'}
  <Modal title="Add reference" open={true} onclose={closeModal}>
    <!-- svelte-ignore a11y_autofocus -->
    <div class="field"><label for="new-title">Title</label><input id="new-title" autofocus bind:value={newItem.title} /></div><div class="field"><label for="new-authors">Authors <span class="muted">one per line</span></label><textarea id="new-authors" rows="4" bind:value={newItem.authors}></textarea></div><div class="field-row"><div class="field"><label for="new-year">Year</label><input id="new-year" type="number" bind:value={newItem.year} /></div><div class="field"><label for="new-type">Item type</label><select id="new-type" bind:value={newItem.document_type}>{#each documentTypes as type}<option value={type}>{titleCase(type)}</option>{/each}</select></div></div><div class="field-row"><div class="field"><label for="new-doi">DOI</label><input id="new-doi" bind:value={newItem.doi} /></div><div class="field"><label for="new-journal">Journal / venue</label><input id="new-journal" bind:value={newItem.journal} /></div></div><div class="field"><label for="new-abstract">Abstract</label><textarea id="new-abstract" rows="4" bind:value={newItem.abstract_text}></textarea></div><div class="field"><label for="new-tags">Tags <span class="muted">comma-separated</span></label><input id="new-tags" bind:value={newItem.tags} /></div>{#if modalError}<div class="error-box">{modalError}</div>{/if}
    {#snippet footer()}<button class="btn" type="button" onclick={closeModal}>Cancel</button><button class="btn primary" type="button" disabled={inspector.saving} onclick={() => void createReference()}>{#if inspector.saving}<Spinner /> Creating…{:else}Create reference{/if}</button>{/snippet}
  </Modal>
{/if}

<svelte:window onpointermove={resizeConsole} onpointerup={stopConsoleResize} />

{#if modalKind === 'import' && !importMinimized}
  <ImportModal format={importFormat} text={importText} files={importFiles} result={importResult} queue={importQueue.state} maxUploadBytes={maxUploadBytes} collections={appData.collections} collectionMode={importCollectionMode} collectionId={importCollectionId} newCollectionName={importNewCollectionName} desktop={isDesktopRuntime()} nativePaths={nativePaths} nativeIndexing={nativeIndexing} nativeIndexResult={nativeIndexResult} copyNativePaths={copyNativePaths} {modalError} onformat={setImportFormat} ontext={(value) => importText = value} onfiles={setImportFiles} oncollectionmode={(mode) => importCollectionMode = mode} oncollectionid={(id) => importCollectionId = id} onnewcollectionname={(value) => importNewCollectionName = value} onpickfiles={() => void pickNativeFiles()} onpickfolders={() => void pickNativeFolders()} onclearnative={clearNativePaths} onstoragecopy={(copy) => copyNativePaths = copy} onstart={() => void importData()} oncancel={importQueue.cancel} onminimize={minimizeImport} onclose={closeImportDialog} />
{/if}

{#if modalKind === 'export'}
  <Modal title="Export references" open={true} onclose={closeModal}>
    <div class="field">
      <label for="export-scope">Export scope</label>
      <select id="export-scope" bind:value={exportScope}>
        <option value="all">Entire library ({library.state.totalCount || library.state.items.length} references)</option>
        {#if appData.selectedIds.length}
          <option value="selected">Selected references ({appData.selectedIds.length})</option>
        {/if}
        {#if workspace.state.mode === 'search' && search.state.results.length}
          <option value="search">Current search results ({search.state.results.length})</option>
        {/if}
        {#if currentItem}
          <option value="current">Current selected item ("{currentItem.title.slice(0, 30)}...")</option>
        {/if}
      </select>
    </div>
    <div class="field">
      <label for="export-format">Format</label>
      <select id="export-format" bind:value={exportFormat}>
        <option value="bibtex">BibTeX (.bib)</option>
        <option value="zotero-bibtex">Zotero BibTeX (.bib, linked files)</option>
        <option value="ris">RIS (.ris)</option>
        <option value="csljson">CSL-JSON (.json)</option>
      </select>
    </div>
    {#if exportFormat === 'zotero-bibtex'}<p class="field-help">Existing Nib files are exported as absolute linked paths; enable linked files when importing this BibTeX file in Zotero.</p>{/if}
    {#if modalError}<div class="error-box">{modalError}</div>{/if}
    <p class="field-help">Need a restorable copy? The archive includes the complete SQLite library, chunks, FTS data, and managed files. External paths are recorded but not copied.</p>
    {#snippet footer()}<button class="btn" type="button" onclick={closeModal}>Cancel</button><button class="btn" type="button" disabled={inspector.saving} onclick={() => void exportBackupData()}><Icon name="file" size={14} /> Full archive</button><button class="btn primary" type="button" disabled={inspector.saving} onclick={() => void exportData()}>{#if inspector.saving}<Spinner /> Generating…{:else}<Icon name="download" size={14} /> Export{/if}</button>{/snippet}
  </Modal>
{/if}

{#if modalKind === 'collection' || modalKind === 'batch-collection'}
  <Modal title={modalKind === 'batch-collection' ? 'Add selected to collection' : 'New collection'} open={true} onclose={closeModal}>
    <!-- svelte-ignore a11y_autofocus -->
    {#if modalKind === 'collection'}<div class="field"><label for="collection-name">Name</label><input id="collection-name" autofocus bind:value={collectionName} /></div><div class="field"><label for="collection-description">Description</label><textarea id="collection-description" rows="3" bind:value={collectionDescription}></textarea></div><div class="field"><label for="collection-parent">Parent collection</label><select id="collection-parent" bind:value={collectionParentId}><option value={null}>Top-level collection</option>{#each appData.collections as collection (collection.id)}<option value={collection.id}>{collection.name}</option>{/each}</select></div>{:else}<div class="field"><label for="batch-collection-choice">Collection</label><select id="batch-collection-choice" bind:value={contextActionId}><option value={null}>Choose a collection…</option>{#each appData.collections as collection (collection.id)}<option value={collection.id}>{collection.name}</option>{/each}</select></div>{/if}{#if modalError}<div class="error-box">{modalError}</div>{/if}
    {#snippet footer()}<button class="btn" type="button" onclick={closeModal}>Cancel</button><button class="btn primary" type="button" disabled={inspector.saving || (modalKind === 'batch-collection' && !contextActionId)} onclick={() => void (modalKind === 'batch-collection' ? assignCollection() : saveCollection())}>{#if inspector.saving}<Spinner /> Saving…{:else}{modalKind === 'batch-collection' ? 'Add to collection' : 'Create collection'}{/if}</button>{/snippet}
  </Modal>
{/if}

{#if modalKind === 'tag' || modalKind === 'batch-tag'}
  <Modal title={modalKind === 'batch-tag' ? 'Add selected to tag' : 'New tag'} open={true} onclose={closeModal}>
    <!-- svelte-ignore a11y_autofocus -->
    {#if modalKind === 'tag'}<div class="field"><label for="tag-name">Name</label><input id="tag-name" autofocus bind:value={tagName} /></div>{:else}<div class="field"><label for="batch-tag-choice">Tag</label><select id="batch-tag-choice" bind:value={contextActionId}><option value={null}>Choose a tag…</option>{#each appData.tags as tag (tag.id)}<option value={tag.id}>{tag.name}</option>{/each}</select></div>{/if}{#if modalError}<div class="error-box">{modalError}</div>{/if}
    {#snippet footer()}<button class="btn" type="button" onclick={closeModal}>Cancel</button><button class="btn primary" type="button" disabled={inspector.saving || (modalKind === 'batch-tag' && !contextActionId)} onclick={() => void (modalKind === 'batch-tag' ? assignTag() : saveTag())}>{#if inspector.saving}<Spinner /> Saving…{:else}{modalKind === 'batch-tag' ? 'Add tag' : 'Create tag'}{/if}</button>{/snippet}
  </Modal>
{/if}

{#if modalKind === 'save-search'}
  <!-- svelte-ignore a11y_autofocus -->
  <Modal title="Save search" open={true} onclose={closeModal}><p class="soft">The query, scope, and filters will be stored in Nib's backend saved-search table.</p><div class="field"><label for="saved-search-name">Name</label><input id="saved-search-name" autofocus bind:value={saveSearchName} /></div>{#if modalError}<div class="error-box">{modalError}</div>{/if}{#snippet footer()}<button class="btn" type="button" onclick={closeModal}>Cancel</button><button class="btn primary" type="button" onclick={() => void saveSearch()}>Save search</button>{/snippet}</Modal>
{/if}

{#if modalKind === 'search-options'}
  <Modal title="Search options" open={true} onclose={closeModal}><div class="field"><label for="options-scope">Scope</label><select id="options-scope" bind:value={searchOptionsScope}><option value="both">Metadata + full text</option><option value="items">Bibliographic metadata</option><option value="chunks">Full text chunks</option></select></div><div class="field"><label for="options-collection">Collection filter</label><select id="options-collection" bind:value={searchOptionsCollection}><option value="">All collections</option>{#each appData.collections as collection (collection.id)}<option value={collection.id}>{collection.name}</option>{/each}</select></div><div class="field"><label for="options-tag">Tag filter</label><select id="options-tag" bind:value={searchOptionsTag}><option value="">All tags</option>{#each appData.tags as tag (tag.id)}<option value={tag.name}>{tag.name}</option>{/each}</select></div><label class="check-row"><input type="checkbox" bind:checked={searchOptionsStarred} /> Starred only</label><p class="notice-box">Search ranking, candidate windows, snippets, and match fields are returned by the backend.</p>{#snippet footer()}<button class="btn" type="button" onclick={closeModal}>Cancel</button><button class="btn primary" type="button" onclick={applySearchOptions}>Apply options</button>{/snippet}</Modal>
{/if}

{#if modalKind === 'settings'}
  <SettingsPanel
    theme={workspace.state.theme}
    palette={workspace.palette}
    fontFamily={workspace.state.fontFamily}
    fontSize={workspace.state.fontSize}
    view={workspace.state.view}
    rowDensity={workspace.state.rowDensity}
    columns={libraryView.state.visibleColumns}
    widths={libraryView.state.widths}
    initialTab={settingsTab}
    ontheme={workspace.setTheme}
    onpalette={workspace.setPalette}
    onfontfamily={workspace.setFontFamily}
    onfontsize={workspace.setFontSize}
    onview={workspace.setView}
    ondensity={workspace.setRowDensity}
    oncolumn={libraryView.setColumnVisible}
    onwidth={libraryView.setColumnWidth}
    onresetcolumns={libraryView.reset}
    onlookup={() => { openFromSettings('lookup'); }}
    onduplicates={() => { void loadDuplicateReviews(); openFromSettings('duplicates'); }}
    onfilenames={() => { void loadFilenameProposals(); openFromSettings('filenames'); }}
    onjobs={() => { void loadJobsAndPoll(); openFromSettings('jobs'); }}
    onrebuild={() => void rebuild()}
    onpurge={() => void purgeDatabase()}
    onstatus={() => void openStatus()}
    onconsole={() => { closeModal(); settingsOrigin = false; consoleOpen = true; }}
    onclose={closeModal}
  />
{/if}

{#if modalKind === 'jobs'}
  <Modal title="Background jobs" wide={true} open={true} onclose={closeModal}><div class="job-list">{#if appData.jobs.length}{#each appData.jobs as job (job.id)}<article class="job-row"><div><strong>#{job.id} · {job.kind}</strong><span>{job.status} · attempts {job.attempts}{job.item_id ? ` · item ${job.item_id}` : ''}</span>{#if job.error}<p>{job.error}</p>{/if}</div>{#if job.status === 'failed'}<button class="btn" type="button" onclick={() => void retryJob(job)}>Retry</button>{/if}</article>{/each}{:else}<p class="muted">No jobs reported by the backend.</p>{/if}</div>{#snippet footer()}<button class="btn" type="button" onclick={() => void loadJobsAndPoll()}>Refresh</button>{#if settingsOrigin}<button class="btn" type="button" onclick={backToSettings}>Back to settings</button>{/if}<button class="btn" type="button" onclick={closeModal}>Close</button>{/snippet}</Modal>
{/if}

{#if modalKind === 'duplicates'}
  <Modal title="Duplicate review" wide={true} open={true} onclose={closeModal}>{#if modalError}<div class="error-box">{modalError}</div>{/if}{#if appData.duplicateReviews.length}{#each appData.duplicateReviews as review}<article class="job-row duplicate-review"><div class="duplicate-columns"><div><strong>{review.left.title}</strong><span>Left item #{review.left.id} · version {review.left_version}</span>{#each review.left_files as file}<small class="mono">{file.name}</small>{/each}</div><div><strong>{review.right.title}</strong><span>Right item #{review.right.id} · version {review.right_version}</span>{#each review.right_files as file}<small class="mono">{file.name}</small>{/each}</div></div><p>{review.match_reason}</p><div class="panel-actions"><button class="btn" type="button" onclick={() => void resolveDuplicateReview(review, 'keep_left')}>Keep left</button><button class="btn" type="button" onclick={() => void resolveDuplicateReview(review, 'keep_right')}>Keep right</button><button class="btn" type="button" onclick={() => void resolveDuplicateReview(review, 'keep_both')}>Keep both</button></div></article>{/each}{:else}<p class="muted">No duplicate review candidates were returned.</p>{/if}{#snippet footer()}<button class="btn" type="button" onclick={() => void loadDuplicateReviews()}>Refresh reviews</button>{#if settingsOrigin}<button class="btn" type="button" onclick={backToSettings}>Back to settings</button>{/if}<button class="btn" type="button" onclick={closeModal}>Close</button>{/snippet}</Modal>
{/if}
{#if modalKind === 'filenames'}
  <Modal title="Filename review" wide={true} open={true} onclose={closeModal}>{#if modalError}<div class="error-box">{modalError}</div>{/if}<p class="muted">Only tracked external originals appear here. Previewed paths are checked again before applying, and existing files are never overwritten.</p>{#if appData.filenameProposals.length}{#each appData.filenameProposals as proposal}<article class="job-row"><div><strong>{proposal.current_name}</strong><span class="mono">{proposal.current_path}</span><span class="mono">{proposal.proposed_path || 'No safe proposal'}</span></div><span class={`status-chip ${proposal.status}`}>{proposal.status}</span></article>{/each}{:else}<p class="muted">No tracked external files need review.</p>{/if}{#snippet footer()}<button class="btn primary" type="button" onclick={() => void applyFilenameProposals()}>Apply ready proposals</button><button class="btn" type="button" onclick={() => void loadFilenameProposals()}>Refresh preview</button>{#if settingsOrigin}<button class="btn" type="button" onclick={backToSettings}>Back to settings</button>{/if}<button class="btn" type="button" onclick={closeModal}>Close</button>{/snippet}</Modal>
{/if}

  {#if modalKind === 'status'}
  <Modal title="System status" wide={true} open={true} onclose={closeModal}>{#if modalError}<div class="error-box">{modalError}</div>{:else}<dl class="meta-grid"><dt>API status</dt><dd><span class="status-badge">{appData.health?.status ?? 'unknown'}</span></dd><dt>Search index</dt><dd>{appData.health?.search_index_status ?? 'unknown'}</dd><dt>Version</dt><dd>{appData.health?.version || '—'}</dd><dt>ETL</dt><dd>{appData.health?.etl_reachable ? 'reachable' : 'offline'}</dd><dt>Enrichment</dt><dd>{appData.health?.enrichment_available ? 'available' : 'unavailable'}</dd><dt>Max upload</dt><dd>{appData.health?.max_upload_bytes ? `${Math.round(appData.health.max_upload_bytes / 1024 / 1024)} MiB per file` : '—'}</dd><dt>Database</dt><dd class="mono">{appData.health?.database_info.path || '—'}</dd><dt>Schema</dt><dd>{appData.schema?.version ?? '—'}</dd></dl><div class="panel-section"><div class="panel-label">Live request metrics</div><pre class="metric-output">{appData.metrics || 'No metrics reported.'}</pre></div>{/if}{#snippet footer()}{#if settingsOrigin}<button class="btn" type="button" onclick={backToSettings}>Back to settings</button>{/if}<button class="btn" type="button" onclick={closeModal}>Close</button>{/snippet}</Modal>
{/if}

{#if modalKind === 'lookup'}
  <!-- svelte-ignore a11y_autofocus -->
  <Modal title="Enrich metadata lookup" wide={true} open={true} onclose={closeModal}><p class="soft">Lookup is routed through Nib's provider policy and does not mutate the library until you create a reference.</p><div class="field-row"><div class="field"><label for="lookup-doi">DOI</label><input id="lookup-doi" autofocus bind:value={lookupDoi} /></div><div class="field"><label for="lookup-title">Title</label><input id="lookup-title" bind:value={lookupTitle} /></div></div>{#if modalError}<div class="error-box">{modalError}</div>{/if}{#if appData.lookupResult}<div class="lookup-result"><div class="panel-label">Backend result · {appData.lookupResult.providers_queried.join(', ') || 'provider unavailable'}</div><dl class="meta-grid"><dt>Title</dt><dd>{appData.lookupResult.metadata.title}</dd><dt>Authors</dt><dd>{authorsLabel(appData.lookupResult.metadata.authors, 6)}</dd><dt>Year</dt><dd>{appData.lookupResult.metadata.year ?? '—'}</dd><dt>DOI</dt><dd>{appData.lookupResult.metadata.doi ?? '—'}</dd><dt>Journal</dt><dd>{appData.lookupResult.metadata.journal ?? '—'}</dd><dt>Abstract</dt><dd>{appData.lookupResult.metadata.abstract_text ?? '—'}</dd></dl></div>{/if}{#snippet footer()}{#if settingsOrigin}<button class="btn" type="button" onclick={backToSettings}>Back to settings</button>{/if}<button class="btn" type="button" onclick={closeModal}>Close</button><button class="btn" type="button" disabled={inspector.saving} onclick={() => void lookup()}>Look up</button><button class="btn primary" type="button" disabled={!appData.lookupResult?.metadata.title || inspector.saving} onclick={() => void createFromLookup()}>Create reference</button>{/snippet}</Modal>
{/if}

{#if modalKind === 'saved-searches'}
  <Modal title="Saved searches" wide={true} open={true} onclose={closeModal}><p class="soft">Saved searches are backend records. The current API supports create, execute, and delete; rename/update is documented as a backend gap.</p>{#if appData.savedSearches.length}{#each appData.savedSearches as saved (saved.id)}<div class="saved-row"><div><strong>{saved.name}</strong><span>{saved.query.query} · {saved.query.scope}</span></div><div class="panel-actions"><button class="btn" type="button" onclick={() => { closeModal(); runSavedSearch(saved); }}>Run</button><button class="btn danger" type="button" onclick={() => void deleteSavedSearch(saved.id)}>Delete</button></div></div>{/each}{:else}<p class="muted">No saved searches.</p>{/if}{#snippet footer()}{#if settingsOrigin}<button class="btn" type="button" onclick={backToSettings}>Back to settings</button>{/if}<button class="btn" type="button" onclick={closeModal}>Close</button>{/snippet}</Modal>
{/if}

<div class="toast-region" aria-live="polite">{#each notices as notice (notice.id)}<div class:error={notice.kind === 'error'} class:success={notice.kind === 'success'} class="toast">{notice.message}</div>{/each}</div>

<style>
  .library-toolbar { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 0 12px; border-bottom: 1px solid var(--rule); background: var(--surface); }
  .context-title { min-width: 0; display: flex; align-items: baseline; gap: 8px; margin-right: auto; }
  .context-title strong { overflow: hidden; font-size: .92rem; text-overflow: ellipsis; white-space: nowrap; }
  .context-title span { color: var(--ink-muted); font-size: .74rem; white-space: nowrap; }
  .batch-toolbar { min-width: 0; max-width: 61%; display: flex; align-items: center; gap: 4px; overflow-x: auto; scrollbar-width: thin; }
  .batch-toolbar .btn { min-height: 27px; padding-inline: 7px; font-size: .67rem; }
  .batch-count { color: var(--accent); font: 600 .68rem var(--font-mono); white-space: nowrap; }
  .view-toggle { display: inline-flex; overflow: hidden; border: 1px solid var(--rule); border-radius: var(--radius-sm); }
  .view-toggle button { width: 30px; height: 28px; display: grid; place-items: center; border: 0; border-right: 1px solid var(--rule); background: var(--surface); color: var(--ink-muted); }
  .view-toggle button:last-child { border-right: 0; }
  .view-toggle button.active { background: var(--accent-soft); color: var(--accent); }
  .context-notice { display: flex; align-items: center; gap: 8px; padding: 7px 12px; border-bottom: 1px solid var(--rule); background: var(--warning-soft); color: var(--warning); font: .72rem var(--font-sans); }
  .context-notice span { flex: 1; }
  .meta-grid { display: grid; grid-template-columns: 90px minmax(0, 1fr); gap: 7px 10px; }
  .meta-grid dt { color: var(--ink-muted); font: .7rem var(--font-sans); }
  .meta-grid dd { min-width: 0; margin: 0; overflow-wrap: anywhere; font-size: .8rem; }
  .job-list, .lookup-result { min-width: 0; }
  .job-row, .saved-row { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 0; border-bottom: 1px solid var(--rule-soft); }
  .job-row > div, .saved-row > div:first-child { min-width: 0; }
  .job-row strong, .saved-row strong { display: block; font-size: .8rem; }
  .job-row span, .saved-row span { display: block; margin-top: 3px; color: var(--ink-muted); font: .66rem var(--font-sans); }
	.job-row p { margin: 5px 0 0; color: var(--danger); font-size: .73rem; }
	.duplicate-review { display: block; }
	.duplicate-columns { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; }
	.duplicate-columns > div { min-width: 0; border: 1px solid var(--rule-soft); border-radius: var(--radius-sm); padding: 8px; }
	.duplicate-columns small { display: block; overflow-wrap: anywhere; }
	.status-chip { flex-shrink: 0; border: 1px solid var(--rule); border-radius: 999px; padding: 3px 7px; color: var(--ink-muted); font: 600 .62rem var(--font-mono); text-transform: uppercase; }
	.status-chip.ready { border-color: var(--success); color: var(--success); }
	.status-chip.collision, .status-chip.modified, .status-chip.missing, .status-chip.unsafe { border-color: var(--danger); color: var(--danger); }
  .saved-row .panel-actions { margin: 0; flex-shrink: 0; }
  .metric-output { max-height: 300px; overflow: auto; margin: 0; border: 1px solid var(--rule); background: var(--bg-subtle); padding: 10px; white-space: pre-wrap; font: .68rem/1.5 var(--font-mono); }
  .check-row { display: flex; align-items: center; gap: 7px; margin: 8px 0 12px; color: var(--ink-soft); font: .78rem var(--font-sans); }
  .toast-region { position: fixed; right: 14px; bottom: 42px; z-index: 200; display: grid; gap: 7px; width: min(380px, calc(100vw - 28px)); pointer-events: none; }
  .toast { pointer-events: auto; border: 1px solid var(--rule); border-left: 3px solid var(--accent); border-radius: var(--radius-sm); background: var(--surface-raised); box-shadow: var(--shadow-float); padding: 9px 11px; font: .76rem var(--font-sans); animation: toast-in .18s var(--ease); }
  .toast.error { border-left-color: var(--danger); }
  .toast.success { border-left-color: var(--success); }
  @keyframes toast-in { from { opacity: 0; transform: translateY(5px); } }
  @media (max-width: 900px) { .batch-toolbar { max-width: 48%; } }
	@media (max-width: 660px) { .library-toolbar { overflow-x: auto; } .context-title { min-width: max-content; } .batch-toolbar { max-width: none; } }
	@media (max-width: 660px) { .duplicate-columns { grid-template-columns: 1fr; } }
</style>

<svelte:head><title>Nib — Reference Library</title></svelte:head>
