import { create } from 'zustand';

import * as api from './searchApi';
import type { SearchHit } from './searchApi';

export const SEARCH_DELAY_MS = 250;

interface SearchState {
  query: string;
  hits: SearchHit[];
  search: (text: string) => void;
  clear: () => void;
}

let timer: number | undefined;
let serial = 0;
let lastAsked = '';

function normalise(text: string): string {
  return text.trim().replace(/\s+/g, ' ');
}

export const useSearchStore = create<SearchState>((set) => ({
  query: '',
  hits: [],

  search: (raw) => {
    const text = normalise(raw);
    if (text === lastAsked) return;
    lastAsked = text;
    window.clearTimeout(timer);
    serial += 1;

    if (text.length < api.SEARCH_MIN_CHARS || text.length > api.SEARCH_MAX_CHARS) {
      set({ query: '', hits: [] });
      return;
    }

    const mine = serial;
    timer = window.setTimeout(async () => {
      try {
        const hits = await api.searchCards(text);
        if (mine === serial) set({ query: text, hits });
      } catch {
        if (mine === serial) set({ query: '', hits: [] });
      }
    }, SEARCH_DELAY_MS);
  },

  clear: () => {
    window.clearTimeout(timer);
    serial += 1;
    lastAsked = '';
    set({ query: '', hits: [] });
  },
}));
