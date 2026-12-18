import { request } from './api';

export type SearchMatch = 'title' | 'description' | 'comment';

export interface SearchHit {
  card_id: string;
  title: string;
  snippet: string;
  matched_in: SearchMatch;
  list_name: string;
  board_id: string;
  board_name: string;
  workspace_id: string;
  workspace_name: string;
}

export const SEARCH_MIN_CHARS = 2;
export const SEARCH_MAX_CHARS = 100;

export async function searchCards(text: string): Promise<SearchHit[]> {
  const response = await request(`/api/search?q=${encodeURIComponent(text)}`, { method: 'GET' });
  return (await response.json()) as SearchHit[];
}
