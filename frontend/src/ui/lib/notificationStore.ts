import { create } from 'zustand';

import * as api from './notificationsApi';
import type { AppNotification } from './notificationsApi';
import { notifyError } from './toastStore';

interface NotificationState {
  items: AppNotification[];
  unread: number;
  load: () => Promise<void>;
  markRead: (id: string) => Promise<void>;
  markAllRead: () => Promise<void>;
  reset: () => void;
}

export const useNotificationStore = create<NotificationState>((set, get) => ({
  items: [],
  unread: 0,

  load: async () => {
    try {
      const inbox = await api.fetchNotifications();
      set({ items: inbox.items, unread: inbox.unread });
    } catch {
      // The bell is a convenience; the rest of the app stays usable without it.
    }
  },

  markRead: async (id) => {
    const target = get().items.find((item) => item.id === id);
    if (!target || target.read) return;
    set((state) => ({
      items: state.items.map((item) => (item.id === id ? { ...item, read: true } : item)),
      unread: Math.max(0, state.unread - 1),
    }));
    try {
      await api.markNotificationRead(id);
    } catch (error) {
      notifyError(error);
      await get().load();
    }
  },

  markAllRead: async () => {
    if (get().unread === 0) return;
    set((state) => ({
      items: state.items.map((item) => ({ ...item, read: true })),
      unread: 0,
    }));
    try {
      await api.markAllNotificationsRead();
    } catch (error) {
      notifyError(error);
      await get().load();
    }
  },

  reset: () => set({ items: [], unread: 0 }),
}));
