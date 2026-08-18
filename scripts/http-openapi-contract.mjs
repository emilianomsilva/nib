#!/usr/bin/env node

import { readFile } from 'node:fs/promises';

const base = (process.argv[2] || process.env.TOTH_API_BASE || 'http://127.0.0.1:8095').replace(/\/$/, '');
const router = await readFile(new URL('../internal/httpapi/router.go', import.meta.url), 'utf8');
const sourceOperations = new Set();
const routePattern = /mux\.Handle(?:Func)?\(\s*"([A-Z]+)\s+([^" ]+)"/g;
for (const match of router.matchAll(routePattern)) sourceOperations.add(`${match[1]} ${match[2]}`);

const response = await fetch(`${base}/openapi.json`);
if (!response.ok) throw new Error(`OpenAPI request failed: HTTP ${response.status}`);
const spec = await response.json();
const documentedOperations = new Set();
const invalidResponses = [];
const invalidParameters = [];
const invalidErrorSchemas = [];
for (const [path, methods] of Object.entries(spec.paths || {})) {
  const pathParameters = Array.isArray(methods.parameters) ? methods.parameters : [];
  const pathParameterNames = new Set([...path.matchAll(/\{([^}]+)\}/g)].map((match) => match[1]));
  for (const [method, operation] of Object.entries(methods)) {
    if (!/^(get|post|put|delete|patch|options|head)$/.test(method)) continue;
    documentedOperations.add(`${method.toUpperCase()} ${path}`);
    const responseKeys = Object.keys(operation?.responses || {});
    if (!responseKeys.some((status) => status.startsWith('2'))) {
      invalidResponses.push(`${method.toUpperCase()} ${path}`);
    }
    for (const status of responseKeys) {
      if (!status.startsWith('4') && !status.startsWith('5')) continue;
      const schema = operation.responses[status]?.content?.['application/json']?.schema;
      if (schema?.$ref !== '#/components/schemas/ErrorResponse') {
        invalidErrorSchemas.push(`${method.toUpperCase()} ${path} ${status}`);
      }
    }
    const parameters = [
      ...pathParameters,
      ...(Array.isArray(operation.parameters) ? operation.parameters : [])
    ];
    const declaredPathParameters = new Set(
      parameters
        .filter((parameter) => parameter?.in === 'path' && parameter?.required === true)
        .map((parameter) => parameter.name)
    );
    for (const name of pathParameterNames) {
      if (!declaredPathParameters.has(name)) {
        invalidParameters.push(`${method.toUpperCase()} ${path} missing required path parameter ${name}`);
      }
    }
  }
}

const missing = [...sourceOperations].filter((operation) => !documentedOperations.has(operation));
const stale = [...documentedOperations].filter((operation) => !sourceOperations.has(operation));
if (missing.length || stale.length || invalidResponses.length || invalidParameters.length || invalidErrorSchemas.length) {
  if (missing.length) console.error(`Router operations missing from OpenAPI: ${missing.join(', ')}`);
  if (stale.length) console.error(`OpenAPI operations missing from router: ${stale.join(', ')}`);
  if (invalidResponses.length) console.error(`OpenAPI operations without declared HTTP responses: ${invalidResponses.join(', ')}`);
  if (invalidParameters.length) console.error(`OpenAPI operations with incomplete path parameters: ${invalidParameters.join(', ')}`);
  if (invalidErrorSchemas.length) console.error(`OpenAPI operations with non-contract error schemas: ${invalidErrorSchemas.join(', ')}`);
  process.exitCode = 1;
} else {
  console.log(`HTTP/OpenAPI contract passed: ${sourceOperations.size} router operations, responses, path parameters, and error schemas matched`);
}
