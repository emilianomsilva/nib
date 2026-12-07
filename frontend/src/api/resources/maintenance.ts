import type { ApiTransport } from '../ipc';
import type { BlobRecoveryReport, DuplicateResolutionResult, DuplicateReview, DuplicateReviewListResponse, FileOperationStatus, FilenameProposalApplyResult, FilenameProposalPreview, PurgeReport } from '../types';

export function createMaintenanceResource(api: ApiTransport) {
  return {
    blobGC(apply = false, signal?: AbortSignal) {
      return api.request<BlobRecoveryReport>('/maintenance/blob-gc', {
        method: 'POST',
        body: { apply },
        signal,
        timeoutMs: 10 * 60_000
      });
    },
    purge(confirm = false, signal?: AbortSignal) {
      return api.request<PurgeReport>('/maintenance/purge', {
        method: 'POST',
        body: { confirm },
        signal,
        timeoutMs: 10 * 60_000
      });
    },
    previewFilenameProposals(itemIds: number[] = [], signal?: AbortSignal) {
      return api.request<FilenameProposalPreview>('/maintenance/filename-proposals', {
        method: 'POST',
        body: { item_ids: itemIds, limit: 100 },
        signal,
        timeoutMs: 10 * 60_000
      });
    },
    applyFilenameProposals(proposalIds: number[], confirm: boolean, signal?: AbortSignal) {
      return api.request<FilenameProposalApplyResult>('/maintenance/filename-proposals/apply', {
        method: 'POST',
        body: { proposal_ids: proposalIds, confirm },
        signal,
        timeoutMs: 10 * 60_000
      });
    },
    previewDuplicateReviews(limit = 100, signal?: AbortSignal) {
      return api.request<DuplicateReviewListResponse>('/dedup/reviews/preview', {
        method: 'POST',
        body: { limit },
        signal,
        timeoutMs: 10 * 60_000
      });
    },
    listDuplicateReviews(status = 'pending', limit = 100, signal?: AbortSignal) {
      return api.request<DuplicateReviewListResponse>(`/dedup/reviews?status=${encodeURIComponent(status)}&limit=${limit}`, { signal });
    },
    getDuplicateReview(id: number, signal?: AbortSignal) {
      return api.request<DuplicateReview>(`/dedup/reviews/${id}`, { signal });
    },
    resolveDuplicateReview(id: number, decision: 'keep_left' | 'keep_right' | 'keep_both', confirm: boolean, leftVersion: number, rightVersion: number, signal?: AbortSignal) {
      return api.request<DuplicateResolutionResult>(`/dedup/reviews/${id}/resolve`, {
        method: 'POST',
        body: { decision, confirm, expected_left_version: leftVersion, expected_right_version: rightVersion },
        signal,
        timeoutMs: 10 * 60_000
      });
    },
    fileOperation(operationId: string, signal?: AbortSignal) {
      return api.request<FileOperationStatus>(`/maintenance/file-operations/${encodeURIComponent(operationId)}`, { signal });
    }
  };
}
