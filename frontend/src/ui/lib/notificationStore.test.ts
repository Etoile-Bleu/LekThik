import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('./notificationsApi');

import { useNotificationStore } from './notificationStore';
import * as api from './notificationsApi';
import type { AppNotification } from './notificationsApi';

function mention(id: string, read = false): AppNotification {
  return {
    id,
    kind: 'mention',
    actor: { id: 'u1', username: 'alice' },
    card_id: 'c1',
    card_title: 'Ship it',
    board_id: 'b1',
    board_name: 'Roadmap',
    excerpt: 'Hey @wen',
    created_at: '2026-10-28T10:00:00Z',
    read,
  };
}

describe('notificationStore', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    useNotificationStore.getState().reset();
  });

  it('loads the inbox and the unread count', async () => {
    vi.mocked(api.fetchNotifications).mockResolvedValue({
      items: [mention('n1'), mention('n2', true)],
      unread: 1,
    });

    await useNotificationStore.getState().load();

    expect(useNotificationStore.getState().items).toHaveLength(2);
    expect(useNotificationStore.getState().unread).toBe(1);
  });

  it('keeps what it had when the inbox cannot be loaded', async () => {
    useNotificationStore.setState({ items: [mention('n1')], unread: 1 });
    vi.mocked(api.fetchNotifications).mockRejectedValue(new Error('offline'));

    await useNotificationStore.getState().load();

    expect(useNotificationStore.getState().unread).toBe(1);
  });

  it('marks one as read at once and tells the server', async () => {
    useNotificationStore.setState({ items: [mention('n1'), mention('n2')], unread: 2 });
    vi.mocked(api.markNotificationRead).mockResolvedValue();

    await useNotificationStore.getState().markRead('n1');

    expect(api.markNotificationRead).toHaveBeenCalledWith('n1');
    expect(useNotificationStore.getState().unread).toBe(1);
    expect(useNotificationStore.getState().items[0].read).toBe(true);
  });

  it('does not ask the server twice about a notification already read', async () => {
    useNotificationStore.setState({ items: [mention('n1', true)], unread: 0 });

    await useNotificationStore.getState().markRead('n1');

    expect(api.markNotificationRead).not.toHaveBeenCalled();
  });

  it('marks everything as read', async () => {
    useNotificationStore.setState({ items: [mention('n1'), mention('n2')], unread: 2 });
    vi.mocked(api.markAllNotificationsRead).mockResolvedValue();

    await useNotificationStore.getState().markAllRead();

    expect(useNotificationStore.getState().unread).toBe(0);
    expect(useNotificationStore.getState().items.every((item) => item.read)).toBe(true);
  });

  it('reloads the truth when the server refuses', async () => {
    useNotificationStore.setState({ items: [mention('n1')], unread: 1 });
    vi.mocked(api.markNotificationRead).mockRejectedValue(new Error('nope'));
    vi.mocked(api.fetchNotifications).mockResolvedValue({ items: [mention('n1')], unread: 1 });

    await useNotificationStore.getState().markRead('n1');

    expect(api.fetchNotifications).toHaveBeenCalled();
    expect(useNotificationStore.getState().unread).toBe(1);
  });
});
