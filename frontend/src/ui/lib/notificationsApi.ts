import { request } from './api';
import type { Person } from './timeline';

export interface AppNotification {
  id: string;
  kind: 'mention';
  actor: Person | null;
  card_id: string;
  card_title: string;
  board_id: string;
  board_name: string;
  excerpt: string;
  created_at: string;
  read: boolean;
}

export interface Inbox {
  items: AppNotification[];
  unread: number;
}

export async function fetchNotifications(): Promise<Inbox> {
  const response = await request('/api/notifications', { method: 'GET' });
  return (await response.json()) as Inbox;
}

export async function markNotificationRead(id: string): Promise<void> {
  await request(`/api/notifications/${id}/read`, { method: 'POST' });
}

export async function markAllNotificationsRead(): Promise<void> {
  await request('/api/notifications/read', { method: 'POST' });
}
