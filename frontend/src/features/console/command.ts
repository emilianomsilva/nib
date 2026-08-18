export interface ParsedCommand {
  name: string;
  args: string[];
  options: Record<string, string | boolean>;
}

export function tokenizeCommand(input: string): string[] {
  const tokens: string[] = [];
  let token = '';
  let quote: '"' | "'" | null = null;
  let escaped = false;

  for (const character of input.trim()) {
    if (escaped) {
      token += character;
      escaped = false;
      continue;
    }
    if (character === '\\') {
      escaped = true;
      continue;
    }
    if (quote) {
      if (character === quote) quote = null;
      else token += character;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
      continue;
    }
    if (/\s/.test(character)) {
      if (token) {
        tokens.push(token);
        token = '';
      }
      continue;
    }
    token += character;
  }

  if (escaped) token += '\\';
  if (quote) throw new Error('unterminated quoted argument');
  if (token) tokens.push(token);
  return tokens;
}

export function parseCommand(input: string): ParsedCommand {
  const tokens = tokenizeCommand(input.replace(/^\s*:/, ''));
  if (tokens[0]?.toLowerCase() === 'toth') tokens.shift();
  const name = (tokens.shift() ?? '').toLowerCase();
  const args: string[] = [];
  const options: Record<string, string | boolean> = {};

  for (let index = 0; index < tokens.length; index += 1) {
    const token = tokens[index];
    if (token === undefined) continue;
    if (!token.startsWith('-') || token === '-') {
      args.push(token);
      continue;
    }
    const normalized = token.replace(/^-+/, '');
    const equals = normalized.indexOf('=');
    if (equals >= 0) {
      options[normalized.slice(0, equals)] = normalized.slice(equals + 1);
      continue;
    }
    const next = tokens[index + 1];
    if (next && !next.startsWith('-')) {
      options[normalized] = next;
      index += 1;
    } else {
      options[normalized] = true;
    }
  }

  return { name, args, options };
}

export function optionString(command: ParsedCommand, name: string): string | undefined {
  const value = command.options[name];
  return typeof value === 'string' ? value : undefined;
}

export function optionNumber(command: ParsedCommand, name: string, fallback = 0): number {
  const value = Number(optionString(command, name));
  return Number.isFinite(value) ? value : fallback;
}

export function hasOption(command: ParsedCommand, name: string): boolean {
  return command.options[name] === true || typeof command.options[name] === 'string';
}
