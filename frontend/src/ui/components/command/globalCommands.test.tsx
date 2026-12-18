import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { AssignedCard } from '@lib/boardsApi';
import { DEFAULT_PREFERENCES } from '@lib/prefs';
import type { SearchHit } from '@lib/searchApi';

import { globalCommands } from './globalCommands';

const navigate = vi.fn();

function hit(overrides: Partial<SearchHit> = {}): SearchHit {
  return {
    card_id: 'c1',
    title: 'Fix the login page',
    snippet: 'the login redirect is broken',
    matched_in: 'title',
    list_name: 'To do',
    board_id: 'b1',
    board_name: 'Roadmap',
    workspace_id: 'w1',
    workspace_name: 'Team',
    ...overrides,
  };
}

function build(searchHits: SearchHit[], myCards: AssignedCard[] = []) {
  return globalCommands({
    workspaces: [],
    myCards,
    searchHits,
    searchText: 'login',
    prefs: DEFAULT_PREFERENCES,
    navigate,
    updatePrefs: vi.fn(),
    createWorkspace: vi.fn(),
    createBoard: vi.fn(),
  });
}

describe('globalCommands search results', () => {
  beforeEach(() => navigate.mockReset());

  it('lists each hit as a command under its own heading, found only when searching', () => {
    const found = build([hit()]).find((command) => command.id === 'found:c1');

    expect(found).toMatchObject({
      title: 'Fix the login page',
      group: 'Across workspaces',
      hint: 'Roadmap · Team',
      searchOnly: true,
      keywords: ['login'],
    });
  });

  it('shows where the words were found when the title does not hold them', () => {
    const found = build([hit({ matched_in: 'description' })]).find(
      (command) => command.id === 'found:c1'
    );

    expect(found?.hint).toBe('Roadmap: the login redirect is broken');
  });

  it('opens the card on its board', () => {
    void build([hit()])
      .find((command) => command.id === 'found:c1')
      ?.run?.();

    expect(navigate).toHaveBeenCalledWith('/b/b1?card=c1');
  });

  it('does not repeat a card that is already listed as assigned to me', () => {
    const mine = {
      id: 'c1',
      title: 'Fix the login page',
      due_date: null,
      list_id: 'l1',
      list_name: 'To do',
      board_id: 'b1',
      board_name: 'Roadmap',
      workspace_id: 'w1',
      workspace_name: 'Team',
    } satisfies AssignedCard;

    const ids = build([hit()], [mine]).map((command) => command.id);

    expect(ids).toContain('mine:c1');
    expect(ids).not.toContain('found:c1');
  });
});
