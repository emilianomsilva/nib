export type CommandSafety = 'safe' | 'write' | 'picker' | 'confirm';

export interface CommandHelpEntry {
  readonly name: string;
  readonly aliases?: readonly string[];
  readonly category: string;
  readonly summary: string;
  readonly usage: string;
  readonly examples?: readonly string[];
  readonly subcommands?: readonly string[];
  readonly safety?: CommandSafety;
}

export const COMMAND_HELP: readonly CommandHelpEntry[] = [
  {
    name: 'help',
    category: 'Getting started',
    summary: 'Show the browser-safe command list or detailed command help.',
    usage: ':help [command]',
    examples: [':help search', ':help dedup']
  },
  {
    name: 'search',
    aliases: ['query'],
    category: 'Read',
    summary: 'Search references, chunks, and metadata.',
    usage: 'search <text> [--scope items|chunks|both] [--tag name] [--type type] [--collection id] [--limit n]',
    examples: ['search distributed systems', 'query "machine learning" --scope chunks']
  },
  {
    name: 'list',
    category: 'Read',
    summary: 'List references using cursor-backed pagination.',
    usage: 'list [--limit n] [--offset n] [--json]',
    examples: ['list --limit 20']
  },
  {
    name: 'show',
    category: 'Read',
    summary: 'Show one reference by numeric ID.',
    usage: 'show <id> [--json]',
    examples: ['show 42']
  },
  {
    name: 'metadata',
    category: 'Read',
    summary: 'Show canonical metadata and provenance for one reference.',
    usage: 'metadata <id> [--json]',
    examples: ['metadata 42']
  },
  {
    name: 'status',
    category: 'Read',
    summary: 'Check backend health and schema status.',
    usage: 'status [--json]'
  },
  {
    name: 'settings',
    category: 'Navigation',
    summary: 'Open application settings.',
    usage: 'settings'
  },
  {
    name: 'jobs',
    category: 'Navigation',
    summary: 'Open the background jobs view.',
    usage: 'jobs'
  },
  {
    name: 'import',
    category: 'Input/output',
    summary: 'Open the browser file picker for bibliography import.',
    usage: 'import [--format bibtex|ris|csljson]',
    examples: ['import --format bibtex'],
    safety: 'picker'
  },
  {
    name: 'index',
    category: 'Input/output',
    summary: 'Open the browser folder picker for document indexing.',
    usage: 'index [--rebuild]',
    examples: ['index', 'index --rebuild'],
    safety: 'picker'
  },
  {
    name: 'reindex',
    category: 'Maintenance',
    summary: 'Refresh the FTS5 search index.',
    usage: 'reindex [--json]'
  },
  {
    name: 'rebuild',
    category: 'Maintenance',
    summary: 'Rebuild derived search state from stored references.',
    usage: 'rebuild [--json]'
  },
  {
    name: 'update',
    category: 'Write',
    summary: 'Update selected metadata fields on one reference.',
    usage: 'update <id> [--title value] [--type value] [--year value] [--doi value] [--journal value] [--abstract value] [--starred]',
    examples: ['update 42 --title "A revised title"'],
    safety: 'write'
  },
  {
    name: 'delete',
    category: 'Write',
    summary: 'Delete one reference after an explicit confirmation.',
    usage: 'delete <id> --yes',
    examples: ['delete 42 --yes'],
    safety: 'confirm'
  },
  {
    name: 'export',
    category: 'Input/output',
    summary: 'Download selected references in a citation format.',
    usage: 'export [--format bibtex|ris|csljson] [--id id] [--out filename]',
    examples: ['export --format bibtex', 'export --id 42 --out reference.bib'],
    safety: 'picker'
  },
  {
    name: 'cite',
    category: 'Input/output',
    summary: 'Render one reference as an APA, MLA, or Chicago citation.',
    usage: 'cite <id> [--style apa|mla|chicago]',
    examples: ['cite 42 --style chicago']
  },
  {
    name: 'enrich',
    aliases: ['re-enrich'],
    category: 'Write',
    summary: 'Preview provider enrichment, or apply selected fields.',
    usage: 'enrich <id> [--provider name] [--apply field1,field2]',
    examples: ['enrich 42', 'enrich 42 --provider crossref --apply title,doi'],
    safety: 'write'
  },
  {
    name: 'collection',
    category: 'Organize',
    summary: 'List and manage reference collections.',
    usage: 'collection <subcommand> [options]',
    subcommands: ['list', 'create --name name', 'delete <id>', 'add-item --collection id --item id', 'remove-item --collection id --item id'],
    safety: 'write'
  },
  {
    name: 'tag',
    category: 'Organize',
    summary: 'List and manage tags and tag membership.',
    usage: 'tag <subcommand> [options]',
    subcommands: ['list', 'create <name>', 'delete <id>', 'add-item --item id --tag id', 'remove-item --item id --tag id'],
    safety: 'write'
  },
  {
    name: 'note',
    category: 'Organize',
    summary: 'List, create, update, and delete item notes.',
    usage: 'note <subcommand> [options]',
    subcommands: ['list <item-id>', 'create <item-id> "content"', 'get <note-id>', 'update <note-id> --content "content"', 'delete <note-id>'],
    safety: 'write'
  },
  {
    name: 'job',
    category: 'Maintenance',
    summary: 'Inspect or retry background jobs.',
    usage: 'job <subcommand> [id]',
    subcommands: ['list', 'get <id>', 'retry <id>']
  },
  {
    name: 'blob-gc',
    category: 'Maintenance',
    summary: 'Preview or remove validated unreferenced blobs.',
    usage: 'blob-gc [--apply]',
    examples: ['blob-gc', 'blob-gc --apply'],
    safety: 'confirm'
  },
  {
    name: 'purge',
    category: 'Maintenance',
    summary: 'Empty the library and managed blobs while preserving external files and cache.',
    usage: 'purge --yes',
    examples: ['purge --yes'],
    safety: 'confirm'
  },
  {
    name: 'dedup',
    category: 'Maintenance',
    summary: 'Review duplicate references and resolve each pair explicitly.',
    usage: 'dedup <subcommand> [options]',
    subcommands: ['review', 'show <review-id>', 'resolve <review-id> --decision keep_left|keep_right|keep_both'],
    safety: 'confirm'
  },
  {
    name: 'rename',
    category: 'Maintenance',
    summary: 'Preview and apply tracked external filename proposals.',
    usage: 'rename <preview|apply> [--proposal-id id[,id]]',
    subcommands: ['preview', 'apply --proposal-id id[,id]'],
    safety: 'confirm'
  }
];

const entriesByName = new Map<string, CommandHelpEntry>();
for (const entry of COMMAND_HELP) {
  entriesByName.set(entry.name, entry);
  for (const alias of entry.aliases ?? []) entriesByName.set(alias, entry);
}

export const COMMAND_NAMES = new Set(entriesByName.keys());

function safetyText(safety: CommandSafety | undefined): string | undefined {
  if (safety === 'picker') return 'Browser behavior: opens a picker or downloads a file; host paths are not accepted.';
  if (safety === 'confirm') return 'Safety: writes or removes data and always requires explicit confirmation.';
  if (safety === 'write') return 'Safety: changes stored data; destructive variants require explicit confirmation.';
  return undefined;
}

function distance(left: string, right: string): number {
  const row = Array.from({ length: right.length + 1 }, (_, index) => index);
  for (let leftIndex = 1; leftIndex <= left.length; leftIndex += 1) {
    let diagonal = row[0] ?? 0;
    row[0] = leftIndex;
    for (let rightIndex = 1; rightIndex <= right.length; rightIndex += 1) {
      const previous = row[rightIndex] ?? 0;
      row[rightIndex] = Math.min(
        (row[rightIndex - 1] ?? 0) + 1,
        previous + 1,
        diagonal + (left[leftIndex - 1] === right[rightIndex - 1] ? 0 : 1)
      );
      diagonal = previous;
    }
  }
  return row[right.length] ?? left.length;
}

export function suggestCommands(name: string): string[] {
  const value = name.toLowerCase();
  const names = [...entriesByName.keys()];
  const direct = names.filter((candidate) => candidate.startsWith(value) || candidate.includes(value));
  if (direct.length) return direct.slice(0, 3);
  return names
    .map((candidate) => ({ candidate, score: distance(value, candidate) }))
    .filter(({ score }) => score <= Math.max(2, Math.ceil(value.length / 3)))
    .sort((left, right) => left.score - right.score || left.candidate.localeCompare(right.candidate))
    .slice(0, 3)
    .map(({ candidate }) => candidate);
}

export function formatHelp(name?: string): string[] {
  const requested = name?.trim().toLowerCase();
  if (!requested) {
    const categories = [...new Set(COMMAND_HELP.map((entry) => entry.category))];
    return [
      'Browser-safe Toth commands:',
      ...categories.flatMap((category) => [
        `${category}:`,
        ...COMMAND_HELP.filter((entry) => entry.category === category).map((entry) => {
          const aliases = entry.aliases?.length ? ` (${entry.aliases.join(', ')})` : '';
          return `  ${entry.name}${aliases} — ${entry.summary}`;
        }),
        ''
      ]),
      'Use :help <command> for syntax, examples, and safety notes.',
      'Common option: --json prints structured response data.',
      'No shell, host paths, embeddings, RAG, LLM, or MCP transport is exposed.'
    ];
  }

  const entry = entriesByName.get(requested);
  if (!entry) {
    const suggestions = suggestCommands(requested);
    return [
      `Unknown command: ${requested}`,
      ...(suggestions.length ? [`Did you mean: ${suggestions.join(', ')}?`] : []),
      'Use :help for the browser-safe command list.'
    ];
  }

  const aliases = entry.aliases?.length ? ` (alias${entry.aliases.length > 1 ? 'es' : ''}: ${entry.aliases.join(', ')})` : '';
  const lines = [`${entry.name}${aliases} — ${entry.summary}`, `Usage: ${entry.usage}`];
  if (entry.subcommands?.length) lines.push(`Subcommands: ${entry.subcommands.join('; ')}`);
  if (entry.examples?.length) lines.push(`Examples: ${entry.examples.join('; ')}`);
  const safety = safetyText(entry.safety);
  if (safety) lines.push(safety);
  return lines;
}
