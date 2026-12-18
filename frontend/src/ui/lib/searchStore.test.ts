import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('./searchApi', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./searchApi')>();
  return { ...actual, searchCards: vi.fn() };
});

import * as api from './searchApi';
import type { SearchHit } from './searchApi';
import { SEARCH_DELAY_MS, useSearchStore } from './searchStore';

function hit(id: string, title = 'Fix the login page'): SearchHit {
  return {
    card_id: id,
    title,
    snippet: title,
    matched_in: 'title',
    list_name: 'To do',
    board_id: 'b1',
    board_name: 'Roadmap',
    workspace_id: 'w1',
    workspace_name: 'Team',
  };
}

describe('searchStore', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.resetAllMocks();
    useSearchStore.getState().clear();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('waits for a pause in typing and asks once', async () => {
    vi.mocked(api.searchCards).mockResolvedValue([hit('c1')]);

    useSearchStore.getState().search('lo');
    useSearchStore.getState().search('log');
    useSearchStore.getState().search('login');
    await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);

    expect(api.searchCards).toHaveBeenCalledTimes(1);
    expect(api.searchCards).toHaveBeenCalledWith('login');
    expect(useSearchStore.getState().hits).toHaveLength(1);
    expect(useSearchStore.getState().query).toBe('login');
  });

  it('does not ask for fewer than two characters and empties the list', async () => {
    useSearchStore.setState({ hits: [hit('c1')] });

    useSearchStore.getState().search(' l ');
    await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);

    expect(api.searchCards).not.toHaveBeenCalled();
    expect(useSearchStore.getState().hits).toEqual([]);
  });

  it('does not ask again for the same words', async () => {
    vi.mocked(api.searchCards).mockResolvedValue([hit('c1')]);

    useSearchStore.getState().search('login  page');
    await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);
    useSearchStore.getState().search(' login page ');
    await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);

    expect(api.searchCards).toHaveBeenCalledTimes(1);
    expect(api.searchCards).toHaveBeenCalledWith('login page');
  });

  it('drops an answer that arrives after a newer question', async () => {
    let finishFirst: (hits: SearchHit[]) => void = () => undefined;
    vi.mocked(api.searchCards)
      .mockImplementationOnce(
        () =>
          new Promise<SearchHit[]>((resolve) => {
            finishFirst = resolve;
          })
      )
      .mockResolvedValueOnce([hit('new', 'Newer answer')]);

    useSearchStore.getState().search('first');
    await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);
    useSearchStore.getState().search('second');
    await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);
    finishFirst([hit('old', 'Stale answer')]);
    await vi.advanceTimersByTimeAsync(0);

    expect(useSearchStore.getState().hits.map((item) => item.card_id)).toEqual(['new']);
  });

  it('shows nothing when the server cannot answer', async () => {
    vi.mocked(api.searchCards).mockRejectedValue(new Error('offline'));
    useSearchStore.setState({ hits: [hit('c1')] });

    useSearchStore.getState().search('login');
    await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);

    expect(useSearchStore.getState().hits).toEqual([]);
  });

  it('forgets everything when the palette closes', async () => {
    vi.mocked(api.searchCards).mockResolvedValue([hit('c1')]);
    useSearchStore.getState().search('login');
    await vi.advanceTimersByTimeAsync(SEARCH_DELAY_MS);

    useSearchStore.getState().clear();

    expect(useSearchStore.getState().hits).toEqual([]);
  });
});
