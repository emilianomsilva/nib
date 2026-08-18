<script lang="ts">
  import { tick } from 'svelte';
  import type { TothApi } from '../../api';
  import type { ItemInput, SearchFilter, SearchMatchResult, SearchScope } from '../../api/types';
  import Icon from '../../components/primitives/Icon.svelte';
  import Spinner from '../../components/primitives/Spinner.svelte';
  import { errorMessage } from '../../api/errors';
  import { downloadText } from '../../lib/formatting';
  import { hasOption, optionNumber, optionString, parseCommand, type ParsedCommand } from './command';
  import { COMMAND_NAMES, formatHelp, suggestCommands } from './help';

  interface Props {
    open: boolean;
    api: TothApi;
    onclose: () => void;
    onselect: (id: number, match?: SearchMatchResult) => void;
    onsettings: () => void;
    onimport: (format?: 'bibtex' | 'ris' | 'csljson') => void;
    onimportdocuments: () => void;
    onjobs: () => void;
    onstatus: () => void;
    onrefresh: () => void;
  }

  let { open, api, onclose, onselect, onsettings, onimport, onimportdocuments, onjobs, onstatus, onrefresh }: Props = $props();
  let input = $state<HTMLInputElement | undefined>();
  let command = $state('');
  let loading = $state(false);
  let error = $state('');
  let output = $state<string[]>(['Toth browser terminal. Enter :help or a search query.']);
  let results = $state<SearchMatchResult[]>([]);
  let history = $state<string[]>([]);
  let historyIndex = $state(-1);

  $effect(() => {
    if (open) void tick().then(() => input?.focus());
  });

  function jsonLines(value: unknown): string[] {
    return [JSON.stringify(value, null, 2)];
  }

  function stringOption(parsed: ParsedCommand, name: string, fallback = ''): string {
    return optionString(parsed, name) ?? fallback;
  }

  function positiveID(parsed: ParsedCommand, option = 'id'): number {
    const raw = optionString(parsed, option) ?? parsed.args[0] ?? '';
    const id = Number(raw);
    return Number.isInteger(id) && id > 0 ? id : 0;
  }

  function integerOption(parsed: ParsedCommand, name: string, fallback: number): number {
    const value = Math.trunc(optionNumber(parsed, name, fallback));
    return value >= 0 ? value : fallback;
  }

  function showCommandResult(value: unknown, json: boolean, label: string): void {
    output = json ? jsonLines(value) : [`${label}>`, ...jsonLines(value)];
  }

  async function runSearch(query: string, parsed?: ParsedCommand): Promise<void> {
    if (!query.trim()) {
      output = ['Search query is required.'];
      return;
    }
    loading = true;
    try {
      const filter: SearchFilter = {};
      const tag = parsed ? optionString(parsed, 'tag') : undefined;
      const documentType = parsed ? optionString(parsed, 'type') : undefined;
      const collectionID = parsed ? integerOption(parsed, 'collection', 0) : 0;
      if (tag) filter.tag = tag;
      if (documentType) filter.document_type = documentType;
      if (collectionID > 0) filter.collection_id = collectionID;
      if (parsed && hasOption(parsed, 'starred')) filter.starred = true;
      const scope = (parsed ? stringOption(parsed, 'scope', 'both') : 'both') as SearchScope;
      const limit = parsed ? Math.min(100, Math.max(1, integerOption(parsed, 'limit', 40))) : 40;
      const response = await api.search.query({ query: query.trim(), scope, filter, page: { limit, offset: 0 } });
      results = response.matches;
      output = [`search> ${query.trim()}`, `${response.total} match${response.total === 1 ? '' : 'es'}${response.candidate_limited ? ' (candidate window limited)' : ''}`];
      if (!response.matches.length) output = [...output, 'No matching items.'];
    } catch (requestError: unknown) {
      error = errorMessage(requestError);
    } finally {
      loading = false;
    }
  }

  async function listItems(parsed: ParsedCommand): Promise<void> {
    loading = true;
    try {
      const limit = Math.min(100, Math.max(1, integerOption(parsed, 'limit', 50)));
      const requestedOffset = integerOption(parsed, 'offset', 0);
      let cursor: string | undefined;
      let page = await api.items.listPage({ limit, cursor });
      let remaining = requestedOffset;
      while (remaining >= page.items.length && page.has_more && page.items.length > 0) {
        remaining -= page.items.length;
        cursor = page.next_cursor;
        page = await api.items.listPage({ limit, cursor });
      }
      if (remaining > 0) page = { ...page, items: page.items.slice(remaining) };
      showCommandResult(page, hasOption(parsed, 'json'), 'list');
    } catch (requestError: unknown) {
      error = errorMessage(requestError);
    } finally {
      loading = false;
    }
  }

  async function updateItem(parsed: ParsedCommand): Promise<void> {
    const id = positiveID(parsed);
    if (!id) {
      output = ['Usage: update <id> [--title value] [--type value] [--year value] [--doi value] [--journal value] [--abstract value]'];
      return;
    }
    loading = true;
    try {
      const current = await api.items.get(id);
      const updates: Partial<ItemInput> = { title: current.title };
      const title = optionString(parsed, 'title');
      const type = optionString(parsed, 'type');
      const year = optionNumber(parsed, 'year', Number.NaN);
      const doi = optionString(parsed, 'doi');
      const journal = optionString(parsed, 'journal');
      const abstractText = optionString(parsed, 'abstract');
      if (title !== undefined) updates.title = title;
      if (type !== undefined) updates.document_type = type;
      if (Number.isFinite(year)) updates.year = year;
      if (doi !== undefined) updates.doi = doi || null;
      if (journal !== undefined) updates.journal = journal || null;
      if (abstractText !== undefined) updates.abstract_text = abstractText || null;
      if (hasOption(parsed, 'starred')) updates.starred = optionString(parsed, 'starred') !== 'false';
      const updated = await api.items.update(id, updates, current.version);
      showCommandResult(updated, hasOption(parsed, 'json'), 'update');
      onrefresh();
    } catch (requestError: unknown) {
      error = errorMessage(requestError);
    } finally {
      loading = false;
    }
  }

  async function runCommand(parsed: ParsedCommand): Promise<void> {
    const json = hasOption(parsed, 'json');
    error = '';
    results = [];
    if (hasOption(parsed, 'help') && parsed.name !== 'help') {
      output = formatHelp(parsed.name);
      return;
    }
    switch (parsed.name) {
      case '':
      case 'help':
        output = formatHelp(parsed.args[0]);
        return;
      case 'settings':
        onclose(); onsettings(); return;
      case 'import':
        if (parsed.args.length) { output = ['Host file paths are unavailable in the browser; use the picker opened by import.']; return; }
        onclose(); onimport(optionString(parsed, 'format') as 'bibtex' | 'ris' | 'csljson' | undefined); return;
      case 'index':
        if (parsed.args.length) { output = ['Host folder paths are unavailable in the browser; use the folder picker opened by index.']; return; }
        if (hasOption(parsed, 'rebuild')) {
          loading = true;
          try { const response = await api.search.reindex(); showCommandResult(response, json, 'reindex'); onrefresh(); }
          catch (requestError: unknown) { error = errorMessage(requestError); }
          finally { loading = false; }
        } else {
          onclose(); onimportdocuments();
        }
        return;
      case 'reindex':
        loading = true;
        try { const response = await api.search.reindex(); showCommandResult(response, json, 'reindex'); onrefresh(); }
        catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      case 'rebuild':
        loading = true;
        try { const response = await api.search.rebuild(); showCommandResult(response, json, 'rebuild'); onrefresh(); }
        catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      case 'status':
        loading = true;
        try { showCommandResult(await api.health.health(), json, 'status'); }
        catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      case 'jobs':
        onclose(); onjobs(); return;
      case 'search':
      case 'query':
        await runSearch(parsed.args.join(' '), parsed); return;
      case 'list':
        await listItems(parsed); return;
      case 'show': {
        const id = positiveID(parsed);
        if (!id) { output = ['Usage: show <id>']; return; }
        loading = true;
        try { showCommandResult(await api.items.get(id), json, 'show'); }
        catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      }
      case 'metadata': {
        const id = positiveID(parsed);
        if (!id) { output = ['Usage: metadata <id>']; return; }
        loading = true;
        try { showCommandResult(await api.items.metadata(id), json, 'metadata'); }
        catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      }
      case 'update':
        await updateItem(parsed); return;
      case 'delete': {
        const id = positiveID(parsed);
        if (!id) { output = ['Usage: delete <id> --yes']; return; }
        if (!hasOption(parsed, 'yes') || !window.confirm(`Delete item #${id}? This cannot be undone.`)) return;
        loading = true;
        try { await api.items.remove(id); output = [`Deleted item #${id}.`]; onrefresh(); }
        catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      }
      case 'export': {
        loading = true;
        try {
          const format = stringOption(parsed, 'format', 'bibtex') as 'bibtex' | 'ris' | 'csljson';
          const id = positiveID(parsed);
          const response = await api.importExport.export(format, id ? [id] : []);
          const extension = format === 'csljson' ? 'json' : format === 'bibtex' ? 'bib' : 'ris';
          const filename = (optionString(parsed, 'out') || `toth-export.${extension}`).replace(/[\\/]/g, '_');
          downloadText(filename, response.content, format === 'csljson' ? 'application/json' : 'text/plain;charset=utf-8');
          output = [`Export generated and downloaded as ${filename}.`];
        } catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      }
      case 'cite': {
        const id = positiveID(parsed);
        if (!id) { output = ['Usage: cite <id> [--style apa|mla|chicago]']; return; }
        loading = true;
        try { const response = await api.importExport.cite(id, stringOption(parsed, 'style', 'apa') as 'apa' | 'mla' | 'chicago'); output = json ? jsonLines(response) : [response.citation]; }
        catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      }
      case 'enrich':
      case 're-enrich': {
        const id = positiveID(parsed);
        if (!id) { output = ['Usage: enrich <id> [--provider name] [--apply field1,field2]']; return; }
        loading = true;
        try {
          const preview = await api.enrichment.preview(id, stringOption(parsed, 'provider', 'auto'));
          const fields = optionString(parsed, 'apply')?.split(',').map((field) => field.trim()).filter(Boolean) ?? [];
          if (!fields.length) showCommandResult(preview, json, 'enrich preview');
          else if (!preview.report?.run_id) output = ['Enrichment preview did not produce an applyable run.'];
          else {
            const applied = await api.enrichment.apply(id, preview.report.run_id, fields, preview.item.version);
            showCommandResult(applied, json, 'enrich apply');
            onrefresh();
          }
        } catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      }
      case 'collection':
        await runCollection(parsed); return;
      case 'tag':
        await runTag(parsed); return;
      case 'note':
        await runNote(parsed); return;
      case 'job':
        await runJob(parsed); return;
      case 'blob-gc': {
        const apply = hasOption(parsed, 'apply');
        if (apply && !window.confirm('Remove validated unreferenced blobs?')) return;
        loading = true;
        try { showCommandResult(await api.maintenance.blobGC(apply), json, apply ? 'blob-gc applied' : 'blob-gc dry-run'); }
        catch (requestError: unknown) { error = errorMessage(requestError); }
        finally { loading = false; }
        return;
      }
      case 'dedup':
        await runDedup(parsed); return;
      case 'rename':
        await runRename(parsed); return;
      default:
        output = formatHelp(parsed.name);
        if (!suggestCommands(parsed.name).length) output = [...output, 'Tip: unprefixed text is treated as a search query.'];
    }
  }

  function showHelp(): void {
    error = '';
    results = [];
    output = formatHelp();
    input?.focus();
  }

  async function runCollection(parsed: ParsedCommand): Promise<void> {
    const subcommand = parsed.args.shift()?.toLowerCase() || 'list';
    loading = true;
    try {
      if (subcommand === 'list') showCommandResult(await api.collections.list(), hasOption(parsed, 'json'), 'collection list');
      else if (subcommand === 'create') { const name = optionString(parsed, 'name') || parsed.args.join(' '); const result = await api.collections.create({ name, description: optionString(parsed, 'description') }); showCommandResult(result, hasOption(parsed, 'json'), 'collection create'); onrefresh(); }
      else if (subcommand === 'delete') { const id = positiveID(parsed); if (!id || !window.confirm(`Delete collection #${id}?`)) return; await api.collections.remove(id); output = [`Deleted collection #${id}.`]; onrefresh(); }
      else if (subcommand === 'add-item' || subcommand === 'remove-item') { const collectionID = optionNumber(parsed, 'collection', Number(parsed.args[0])); const itemID = optionNumber(parsed, 'item', Number(parsed.args[1])); if (!collectionID || !itemID) { output = ['Usage: collection add-item --collection <id> --item <id>']; return; } if (subcommand === 'add-item') await api.collections.add(collectionID, itemID); else await api.collections.removeItem(collectionID, itemID); output = [`Collection membership ${subcommand === 'add-item' ? 'added' : 'removed'}.`]; onrefresh(); }
      else output = [`Unknown collection subcommand: ${subcommand}`];
    } catch (requestError: unknown) { error = errorMessage(requestError); }
    finally { loading = false; }
  }

  async function runTag(parsed: ParsedCommand): Promise<void> {
    const subcommand = parsed.args.shift()?.toLowerCase() || 'list';
    loading = true;
    try {
      if (subcommand === 'list') showCommandResult(await api.tags.list(), hasOption(parsed, 'json'), 'tag list');
      else if (subcommand === 'create') { const name = optionString(parsed, 'name') || parsed.args.join(' '); showCommandResult(await api.tags.create(name), hasOption(parsed, 'json'), 'tag create'); onrefresh(); }
      else if (subcommand === 'delete') { const id = positiveID(parsed); if (!id || !window.confirm(`Delete tag #${id}?`)) return; await api.tags.remove(id); output = [`Deleted tag #${id}.`]; onrefresh(); }
      else if (subcommand === 'add-item' || subcommand === 'remove-item') { const itemID = optionNumber(parsed, 'item', Number(parsed.args[0])); const tagID = optionNumber(parsed, 'tag', Number(parsed.args[1])); if (!itemID || !tagID) { output = ['Usage: tag add-item --item <id> --tag <id>']; return; } if (subcommand === 'add-item') await api.tags.addToItem(itemID, tagID); else await api.tags.removeFromItem(itemID, tagID); output = [`Tag membership ${subcommand === 'add-item' ? 'added' : 'removed'}.`]; onrefresh(); }
      else output = [`Unknown tag subcommand: ${subcommand}`];
    } catch (requestError: unknown) { error = errorMessage(requestError); }
    finally { loading = false; }
  }

  async function runNote(parsed: ParsedCommand): Promise<void> {
    const subcommand = parsed.args.shift()?.toLowerCase() || 'list';
    const positionalID = Number(parsed.args[0]);
    const id = optionNumber(parsed, 'id', positionalID);
    const hasItemOption = hasOption(parsed, 'item') || hasOption(parsed, 'item-id');
    const itemID = optionNumber(parsed, 'item', optionNumber(parsed, 'item-id', positionalID));
    if (!hasItemOption && (subcommand === 'list' || subcommand === 'create')) parsed.args.shift();
    loading = true;
    try {
      if (subcommand === 'list') {
        if (!itemID) { output = ['Usage: note list <item-id>']; return; }
        showCommandResult(await api.notes.list(itemID), hasOption(parsed, 'json'), 'note list');
      } else if (subcommand === 'create') {
        if (!itemID) { output = ['Usage: note create <item-id> "content"']; return; }
        const content = optionString(parsed, 'content') || parsed.args.join(' ');
        showCommandResult(await api.notes.create(itemID, content), hasOption(parsed, 'json'), 'note create'); onrefresh();
      } else if (subcommand === 'get') {
        if (!id) { output = ['Usage: note get <note-id>']; return; }
        showCommandResult(await api.notes.get(id), hasOption(parsed, 'json'), 'note get');
      } else if (subcommand === 'update') {
        const content = optionString(parsed, 'content') || parsed.args.slice(1).join(' ');
        if (!id || !content) { output = ['Usage: note update <note-id> --content "new content"']; return; }
        showCommandResult(await api.notes.update(id, content), hasOption(parsed, 'json'), 'note update'); onrefresh();
      } else if (subcommand === 'delete') {
        if (!id || !window.confirm(`Delete note #${id}?`)) return;
        await api.notes.remove(id); output = [`Deleted note #${id}.`]; onrefresh();
      } else output = [`Unsupported note subcommand: ${subcommand}`];
    } catch (requestError: unknown) { error = errorMessage(requestError); }
    finally { loading = false; }
  }

  async function runJob(parsed: ParsedCommand): Promise<void> {
    const subcommand = parsed.args.shift()?.toLowerCase() || 'list';
    loading = true;
    try {
      if (subcommand === 'list') showCommandResult(await api.jobs.list(), hasOption(parsed, 'json'), 'job list');
      else { const id = positiveID(parsed); if (!id) { output = ['Usage: job get|retry <id>']; return; } if (subcommand === 'get') showCommandResult(await api.jobs.get(id), hasOption(parsed, 'json'), 'job get'); else if (subcommand === 'retry') { showCommandResult(await api.jobs.retry(id), hasOption(parsed, 'json'), 'job retry'); onrefresh(); } else output = [`Unknown job subcommand: ${subcommand}`]; }
    } catch (requestError: unknown) { error = errorMessage(requestError); }
    finally { loading = false; }
  }

  async function runDedup(parsed: ParsedCommand): Promise<void> {
    const subcommand = parsed.args.shift()?.toLowerCase() || 'review';
    loading = true;
    try {
      if (subcommand === 'find' || subcommand === 'review') showCommandResult(await api.maintenance.previewDuplicateReviews(), hasOption(parsed, 'json'), 'dedup review');
      else if (subcommand === 'auto') { showCommandResult(await api.maintenance.previewDuplicateReviews(), hasOption(parsed, 'json'), 'dedup review'); output = [...output, 'Automatic merging is disabled in the browser console; resolve each review explicitly.']; }
      else if (subcommand === 'resolve') {
        const reviewID = optionNumber(parsed, 'review', optionNumber(parsed, 'id', Number(parsed.args[0])));
        const decision = (optionString(parsed, 'decision') || optionString(parsed, 'keep')) as 'keep_left' | 'keep_right' | 'keep_both';
        if (!reviewID || !['keep_left', 'keep_right', 'keep_both'].includes(decision) || !window.confirm(`Resolve review #${reviewID} as ${decision.replaceAll('_', ' ')}?`)) return;
        const review = await api.maintenance.getDuplicateReview(reviewID);
        showCommandResult(await api.maintenance.resolveDuplicateReview(reviewID, decision, true, review.left_version, review.right_version), hasOption(parsed, 'json'), 'dedup resolve'); onrefresh();
      }
      else if (subcommand === 'merge') { const primary = optionNumber(parsed, 'primary', Number(parsed.args[0])); const duplicate = optionNumber(parsed, 'duplicate', Number(parsed.args[1])); if (!primary || !duplicate || !window.confirm(`Merge item #${duplicate} into #${primary}?`)) return; showCommandResult(await api.jobs.merge(primary, duplicate), hasOption(parsed, 'json'), 'dedup merge'); onrefresh(); }
      else output = [`Unknown dedup subcommand: ${subcommand}`];
    } catch (requestError: unknown) { error = errorMessage(requestError); }
    finally { loading = false; }
  }

  async function runRename(parsed: ParsedCommand): Promise<void> {
    const subcommand = parsed.args.shift()?.toLowerCase() || 'preview';
    loading = true;
    try {
      if (subcommand === 'preview') showCommandResult(await api.maintenance.previewFilenameProposals(), hasOption(parsed, 'json'), 'rename preview');
      else if (subcommand === 'apply') {
        const rawIDs = optionString(parsed, 'proposal-id') || parsed.args[0] || '';
        const ids = rawIDs.split(',').map((value) => Number(value.trim())).filter((value) => Number.isInteger(value) && value > 0);
        if (!ids.length || !window.confirm(`Apply ${ids.length} filename proposal${ids.length === 1 ? '' : 's'}?`)) return;
        showCommandResult(await api.maintenance.applyFilenameProposals(ids, true), hasOption(parsed, 'json'), 'rename apply');
        onrefresh();
      } else output = [`Unknown rename subcommand: ${subcommand}`];
    } catch (requestError: unknown) { error = errorMessage(requestError); }
    finally { loading = false; }
  }

  async function submit(): Promise<void> {
    const value = command.trim();
    if (!value || loading) return;
    history = [value, ...history.filter((entry) => entry !== value)].slice(0, 30);
    historyIndex = -1;
    command = '';
    error = '';
    results = [];
    try {
      const parsed = parseCommand(value);
      const forced = value.startsWith(':') || /^\s*toth(?:\s|$)/i.test(value);
      const processOnly = ['data-dir', 'etl-addr', 'log-format'].find((name) => hasOption(parsed, name));
      if (processOnly) {
        output = [`--${processOnly} changes the host process and is unavailable in the browser terminal.`];
        return;
      }
      if (forced || COMMAND_NAMES.has(parsed.name)) await runCommand(parsed);
      else await runSearch(value);
    } catch (requestError: unknown) {
      error = errorMessage(requestError);
    }
  }

  function keydown(event: KeyboardEvent): void {
    if (event.key === 'Escape') { event.preventDefault(); onclose(); return; }
    if (event.key === 'ArrowUp' && history.length) { event.preventDefault(); historyIndex = Math.min(historyIndex + 1, history.length - 1); command = history[historyIndex] ?? ''; }
    if (event.key === 'ArrowDown' && historyIndex >= 0) { event.preventDefault(); historyIndex -= 1; command = historyIndex >= 0 ? history[historyIndex] ?? '' : ''; }
  }
</script>

{#if open}
  <section class="console-drawer" aria-label="Toth browser terminal">
    <header class="console-head"><div><span class="console-kicker">Toth / typed API</span><strong>Browser terminal</strong></div><div class="console-head-actions"><button class="btn ghost console-help" type="button" onclick={showHelp}>Help</button><button class="btn icon ghost" type="button" aria-label="Close terminal" onclick={onclose}><Icon name="close" size={15} /></button></div></header>
    <div class="console-output" aria-live="polite">{#each output as line}<div class="console-line">{line}</div>{/each}{#if error}<div class="console-error">{error}</div>{/if}{#if loading}<div class="console-line"><Spinner /> Working...</div>{/if}{#each results as match (match.item_id + ':' + match.entity_kind + ':' + match.source_locator)}<button class="console-result" type="button" onclick={() => onselect(match.item_id, match)}><span class="result-kind">{match.entity_kind}</span><span class="result-title">{match.title}</span><span class="result-field">{match.matched_field} · {match.score.toFixed(3)}</span></button>{/each}</div>
    <form class="console-form" onsubmit={(event) => { event.preventDefault(); void submit(); }}><span class="prompt" aria-hidden="true">&gt;</span><label class="sr-only" for="console-input">Toth browser terminal command</label><input id="console-input" bind:this={input} bind:value={command} autocomplete="off" spellcheck="false" placeholder="search text or :help command" onkeydown={keydown} /><button class="btn primary" type="submit" disabled={loading}>Run</button></form>
    <p class="console-note">Typed browser APIs only. File actions use pickers and downloads; no host shell is available.</p>
  </section>
{/if}

<style>
  .console-drawer { min-height: 0; display: grid; grid-template-rows: auto minmax(0, 1fr) auto auto; overflow: hidden; border-top: 1px solid #46526d; background: #182033; color: #e8edf8; font-family: var(--font-mono); }
  .console-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; border-bottom: 1px solid #3b4760; padding: 8px 11px; }
  .console-head strong, .console-kicker { display: block; }
  .console-head-actions { display: flex; align-items: center; gap: 3px; }
  .console-head strong { margin-top: 2px; color: #f5f7fc; font: 600 .76rem var(--font-sans); }
  .console-kicker { color: #9eafd5; font: .61rem var(--font-mono); letter-spacing: .08em; text-transform: uppercase; }
  .console-head .btn { color: #bfcbe4; }
  .console-head .console-help { padding: 3px 7px; font: .65rem var(--font-mono); }
  .console-output { min-height: 0; overflow: auto; padding: 9px 12px; }
  .console-line { min-height: 1.35em; color: #cbd5ea; font-size: .7rem; white-space: pre-wrap; }
  .console-error { margin-top: 4px; color: #ffaba8; font-size: .7rem; white-space: pre-wrap; }
  .console-result { width: 100%; display: grid; grid-template-columns: 58px minmax(0, 1fr) auto; gap: 8px; align-items: baseline; border: 0; border-top: 1px solid #303c54; background: transparent; padding: 7px 0; color: #e8edf8; text-align: left; }
  .console-result:hover { background: #26334f; }
  .result-kind, .result-field { color: #9eafd5; font-size: .61rem; }
  .result-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font: .72rem var(--font-sans); }
  .console-form { display: flex; align-items: center; gap: 8px; border-top: 1px solid #3b4760; padding: 8px 10px; }
  .prompt { color: #8cc5ff; font-size: 1.1rem; }
  .console-form input { min-width: 0; flex: 1; border: 0; outline: 0; background: transparent; color: #f2f5fb; font: .75rem var(--font-mono); }
  .console-form input::placeholder { color: #7c8aa7; }
  .console-form .btn { border-color: #5c76ac; background: #344c85; color: white; }
  .console-note { margin: 0; border-top: 1px solid #303c54; padding: 5px 11px; color: #8e9dbb; font-size: .6rem; }
  @media (max-width: 660px) { .console-result { grid-template-columns: 48px minmax(0, 1fr); } .result-field { grid-column: 2; } }
</style>
