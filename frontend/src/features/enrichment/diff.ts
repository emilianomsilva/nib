import type { EnrichmentFieldChange } from '../../api/types';

/** Fields that the backend report says can be applied without overriding a lock. */
export function selectableEnrichmentFields(fields: EnrichmentFieldChange[]): string[] {
  return fields
    .filter((field) => field.action !== 'unchanged' && !field.locked && field.candidate !== undefined)
    .map((field) => field.field);
}

export function isSelectableEnrichmentField(field: EnrichmentFieldChange): boolean {
  return selectableEnrichmentFields([field]).length === 1;
}
