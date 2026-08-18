import { ApiClient } from './client';
import { createAnnotationsResource } from './resources/annotations';
import { createAttachmentsResource } from './resources/attachments';
import { createCitationsResource } from './resources/citations';
import { createCollectionsResource } from './resources/collections';
import { createEnrichmentResource } from './resources/enrichment';
import { createHealthResource } from './resources/health';
import { createImportExportResource } from './resources/importExport';
import { createItemsResource } from './resources/items';
import { createJobsResource } from './resources/jobs';
import { createMaintenanceResource } from './resources/maintenance';
import { createNotesResource } from './resources/notes';
import { createSavedSearchesResource } from './resources/savedSearches';
import { createSearchResource } from './resources/search';
import { createTagsResource } from './resources/tags';

export function createTothApi(baseUrl: string) {
  const client = new ApiClient(baseUrl);
  return {
    client,
    health: createHealthResource(client),
    items: createItemsResource(client),
    search: createSearchResource(client),
    collections: createCollectionsResource(client),
    tags: createTagsResource(client),
    savedSearches: createSavedSearchesResource(client),
    attachments: createAttachmentsResource(client),
    notes: createNotesResource(client),
    annotations: createAnnotationsResource(client),
    citations: createCitationsResource(client),
    enrichment: createEnrichmentResource(client),
    importExport: createImportExportResource(client),
    jobs: createJobsResource(client),
    maintenance: createMaintenanceResource(client)
  };
}

export type TothApi = ReturnType<typeof createTothApi>;

export * from './client';
export * from './errors';
export * from './types';
